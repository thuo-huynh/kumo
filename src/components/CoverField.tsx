import { useEffect, useRef } from "react";
import { coverUrl } from "../lib/api";
import { field } from "../lib/coverField";
import { useActiveTheme, useSettings } from "../stores/settings";

/** The cover's own colours as a soft field behind what is playing. Drawn once a cover, small, and stretched. */
export function CoverField({ url }: { url: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const theme = useActiveTheme();
  const glow = useSettings((s) => s.glow);
  useEffect(() => {
    let stale = false;
    const image = new Image();
    image.crossOrigin = "anonymous";
    image.onload = () => {
      const target = canvas.current?.getContext("2d", { willReadFrequently: true });
      if (stale || !target) return;
      field(target, image, theme, glow);
      canvas.current!.dataset.ready = "true";
    };
    image.src = coverUrl(url, 48);
    return () => {
      stale = true;
    };
  }, [url, theme, glow]);
  return (
    <canvas
      ref={canvas}
      aria-hidden
      width={96}
      height={60}
      className="pointer-events-none absolute inset-0 -z-10 size-full opacity-0 transition-opacity duration-700 data-[ready=true]:opacity-100 motion-reduce:transition-none"
    />
  );
}
