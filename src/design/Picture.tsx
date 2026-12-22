// An image of note text. One from the second brain loads at once; one from the web only after a
// click, so that opening a note fetches nothing.
import { convertFileSrc } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { api } from "../core/api";
import { type ImageSize, md } from "../core/markdown";

const decode = (text: string) => {
  try {
    return decodeURIComponent(text);
  } catch {
    return text;
  }
};

export function Picture(props: { src: string; from: string; alt: string; size: ImageSize | null }) {
  const { src, from, alt, size } = props;
  const web = /^https?:/i.test(src);
  const [asked, setAsked] = useState(false);
  const [address, setAddress] = useState<string | null>(web || src.startsWith("data:") ? src : null);
  const [broken, setBroken] = useState(false);

  useEffect(() => {
    if (web || src.startsWith("data:")) return void setAddress(src);
    let alive = true;
    const target = decode(src);
    api
      .resolve(target, from)
      .catch(() => null)
      .then((path) => alive && setAddress(convertFileSrc(path ?? target, "vault")));
    return () => {
      alive = false;
    };
  }, [src, from, web]);

  if (broken) return <span className={md.embedNotice}>The picture {alt || src} could not be shown.</span>;
  if (web && !asked) {
    const host = URL.canParse(src) ? new URL(src).host : "the web";
    return (
      <button type="button" className="soft-button small" onClick={() => setAsked(true)}>
        Show image from {host}
      </button>
    );
  }
  if (!address) return null;
  return (
    <img
      className={md.image}
      src={address}
      alt={alt}
      width={size?.width}
      height={size?.height ?? undefined}
      onError={() => setBroken(true)}
    />
  );
}
