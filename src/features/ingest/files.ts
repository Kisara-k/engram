// The files a source can come from.
export const EXTENSIONS = ["txt", "md", "markdown", "srt", "vtt", "html", "htm", "epub", "pdf"];

export const fileName = (path: string) => path.replace(/^.*[\\/]/, "");
