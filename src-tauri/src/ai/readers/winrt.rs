//! Windows' own PDF renderer and text recognition. Every call runs on a thread of its own, so it
//! does not matter which thread asks.

use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Foundation::Rect;
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapPixelFormat, BitmapTransform,
    ColorManagementMode, ExifOrientationMode,
};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};
use windows::core::Result;

/// A page or a part of one to make a picture of.
pub struct Shot {
    /// From 0.
    pub page: u32,
    /// Left, top, width and height as parts of the page, from its top left; `None` for all of it.
    pub region: Option<[f32; 4]>,
    /// A photograph-like page is kept as JPEG, a drawing as PNG.
    pub jpeg: bool,
}

/// The widest picture made.
const WIDTH: f32 = 1800.0;
const THREADS: usize = 4;

fn stream_of(bytes: &[u8]) -> Result<InMemoryRandomAccessStream> {
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream.GetOutputStreamAt(0)?)?;
    writer.WriteBytes(bytes)?;
    writer.StoreAsync()?.join()?;
    writer.DetachStream()?;
    stream.Seek(0)?;
    Ok(stream)
}

fn bytes_of(stream: &InMemoryRandomAccessStream) -> Result<Vec<u8>> {
    let size = stream.Size()? as u32;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    reader.LoadAsync(size)?.join()?;
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

fn shoot(document: &PdfDocument, shot: &Shot) -> Result<Vec<u8>> {
    let page = document.GetPage(shot.page)?;
    let size = page.Size()?;
    let [x, y, w, h] = shot.region.unwrap_or([0.0, 0.0, 1.0, 1.0]);
    let (width, height) = (w * size.Width, h * size.Height);
    let options = PdfPageRenderOptions::new()?;
    if shot.region.is_some() {
        options.SetSourceRect(Rect {
            X: x * size.Width,
            Y: y * size.Height,
            Width: width,
            Height: height,
        })?;
    }
    // Twice the size on screen is sharp without being large.
    let wide = (width * 2.0).clamp(1.0, WIDTH);
    options.SetDestinationWidth(wide as u32)?;
    options.SetDestinationHeight((wide * height / width).clamp(1.0, 4.0 * WIDTH) as u32)?;
    if shot.jpeg {
        options.SetBitmapEncoderId(BitmapEncoder::JpegEncoderId()?)?;
    }
    let stream = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&stream, &options)?
        .join()?;
    bytes_of(&stream)
}

/// The pictures asked for, in order; `None` for one that could not be made.
pub fn render(pdf: &[u8], shots: &[Shot]) -> Vec<Option<Vec<u8>>> {
    if shots.is_empty() {
        return Vec::new();
    }
    let share = shots.len().div_ceil(THREADS);
    std::thread::scope(|scope| {
        let workers: Vec<_> = shots
            .chunks(share)
            .map(|chunk| {
                let worker = scope.spawn(move || {
                    let document =
                        stream_of(pdf).and_then(|s| PdfDocument::LoadFromStreamAsync(&s)?.join());
                    chunk
                        .iter()
                        .map(|shot| shoot(document.as_ref().ok()?, shot).ok())
                        .collect::<Vec<_>>()
                });
                (chunk.len(), worker)
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|(count, worker)| {
                worker
                    .join()
                    .unwrap_or_else(|_| (0..count).map(|_| None).collect())
            })
            .collect()
    })
}

fn recognise(picture: &[u8]) -> Result<String> {
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    let decoder = BitmapDecoder::CreateAsync(&stream_of(picture)?)?.join()?;
    let (width, height) = (decoder.PixelWidth()?, decoder.PixelHeight()?);
    let limit = OcrEngine::MaxImageDimension()?;
    let scale = f64::from(limit) / f64::from(width.max(height).max(1));
    let transform = BitmapTransform::new()?;
    if scale < 1.0 {
        transform.SetScaledWidth((f64::from(width) * scale) as u32)?;
        transform.SetScaledHeight((f64::from(height) * scale) as u32)?;
    }
    let bitmap = decoder
        .GetSoftwareBitmapTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            &transform,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .join()?;
    let mut lines = Vec::new();
    for line in engine.RecognizeAsync(&bitmap)?.join()?.Lines()? {
        lines.push(line.Text()?.to_string());
    }
    Ok(lines.join("\n"))
}

/// The words in a picture; `None` when Windows cannot read it or has no language for it.
pub fn ocr(picture: &[u8]) -> Option<String> {
    std::thread::scope(|scope| scope.spawn(|| recognise(picture).ok()).join().ok()?)
}
