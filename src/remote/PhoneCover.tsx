import { useState } from "react";

/** The addresses a large cover may be at, best first: the page asks YouTube's image hosts itself. */
export function largeCovers(url: string): string[] {
  const video = /^https:\/\/[\w.]+\.ytimg\.com\/vi(?:_webp)?\/([\w-]{11})\//.exec(url)?.[1];
  if (video) return [...["maxresdefault", "hq720"].map((name) => `https://i.ytimg.com/vi/${video}/${name}.jpg`), url];
  const google = /^(https:\/\/[\w.-]+\.(?:googleusercontent|ggpht)\.com\/.+?)=w\d/.exec(url)?.[1];
  return google ? [`${google}=w1080-h1080-l90-rj`, url] : [url];
}

export function PhoneCover({ url, className }: { url: string; className: string }) {
  const [missing, setMissing] = useState<string[]>([]);
  const all = largeCovers(url);
  const src = all.find((x) => !missing.includes(x)) ?? url;
  const next = () => src !== all.at(-1) && setMissing((before) => [...before, src]);
  return (
    <img
      src={src}
      alt=""
      referrerPolicy="no-referrer"
      onError={next}
      // The grey picture YouTube sends for one it does not have.
      onLoad={(e) => e.currentTarget.naturalWidth === 120 && next()}
      className={`object-cover ${className}`}
    />
  );
}
