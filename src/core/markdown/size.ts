export interface ImageSize {
  width: number;
  /** Null keeps the image's own proportions. */
  height: number | null;
}

/** Reads `200` or `200x120`, the text after the pipe of an image. */
export function parseImageSize(text: string): ImageSize | null {
  const found = /^\s*([1-9]\d*)(?:x([1-9]\d*))?\s*$/.exec(text);
  return found ? { width: Number(found[1]), height: found[2] ? Number(found[2]) : null } : null;
}

/** Splits `alt|200` (the alt text of `![alt|200](address)`) into the text and the size. */
export function splitImageAlt(alt: string): { alt: string; size: ImageSize | null } {
  const at = alt.lastIndexOf("|");
  const size = at < 0 ? parseImageSize(alt) : parseImageSize(alt.slice(at + 1));
  if (!size) return { alt, size: null };
  return { alt: at < 0 ? "" : alt.slice(0, at).replace(/\\$/, ""), size };
}

export const isImageTarget = (target: string) => /\.(png|jpe?g|gif|bmp|svg|webp|avif)$/i.test(target);
