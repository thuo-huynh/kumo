import { useEffect, useRef, useState, type ReactNode } from "react";
import { useCoverWash } from "../lib/useCoverColor";
import { useShown } from "../stores/settings";
import { Cover } from "./Cover";
import { caps } from "./ui";

/** Whether the element has scrolled out of the top of the page. */
function useScrolledPast() {
  const ref = useRef<HTMLElement>(null);
  const [past, setPast] = useState(false);
  useEffect(() => {
    if (!ref.current || typeof IntersectionObserver === "undefined") return;
    const observer = new IntersectionObserver(([entry]) =>
      setPast(!entry.isIntersecting && entry.boundingClientRect.top < (entry.rootBounds?.top ?? 0) + 1),
    );
    observer.observe(ref.current);
    return () => observer.disconnect();
  }, []);
  return [ref, past] as const;
}

/** The cover's colour, fading down from the top of the page. */
export function Wash({ url, own, height = 520 }: { url?: string | null; own?: string; height?: number }) {
  const wash = useCoverWash(url, own);
  if (!wash) return null;
  return (
    <div
      aria-hidden
      className="pointer-events-none absolute -top-8 -z-10"
      style={{ height, insetInline: "calc(-1 * var(--page-x))", backgroundImage: `linear-gradient(180deg, ${wash}, transparent)` }}
    />
  );
}

/** A picture behind the right half of the top of a page, faded into the page towards the text. */
export function Backdrop({ url }: { url?: string | null }) {
  const wash = useCoverWash(url);
  return (
    <div
      aria-hidden
      className="pointer-events-none absolute -top-8 -bottom-4 -z-10"
      style={{
        insetInline: "calc(-1 * var(--page-x))",
        backgroundImage: wash && `linear-gradient(90deg, transparent, ${wash} 60%)`,
        maskImage: "linear-gradient(#000 55%, transparent)",
      }}
    >
      <Cover
        url={url ?? undefined}
        size={544}
        alt=""
        fluid
        className="absolute inset-y-0 right-0 max-[819px]:opacity-25 !aspect-auto h-full !w-1/2 !rounded-none [mask-image:linear-gradient(90deg,transparent,#000_70%)]"
      />
    </div>
  );
}

/** Long titles get smaller type, so they stay on two lines. */
const titleSize = (title: string) =>
  title.length > 40 ? "clamp(24px,2.6vw,36px)" : title.length > 22 ? "clamp(28px,3.4vw,46px)" : "clamp(34px,4.6vw,62px)";

export function CollectionHeader({
  kind,
  title,
  cover,
  art,
  accented,
  over,
  meta,
  about,
  children,
}: {
  kind: "album" | "artist" | "playlist";
  title: string;
  cover?: string;
  /** In place of the cover, at the size given. */
  art?: (size: number) => ReactNode;
  /** The art is in the Accent, so the page takes that too. */
  accented?: boolean;
  /** The small line over the title. */
  over?: ReactNode;
  meta?: ReactNode;
  about?: ReactNode;
  children: ReactNode;
}) {
  const [ref, past] = useScrolledPast();
  const accent = useShown((s) => s.accent);
  // Artists have photos, which make a page of their own; without one they look like the rest.
  const photo = kind === "artist" && !!cover;
  return (
    <>
      {!photo && <Wash url={cover} own={accented ? accent : undefined} />}
      <header ref={ref} className={`relative flex flex-col gap-7 ${photo ? "min-h-[clamp(290px,27vw,390px)] justify-end" : ""}`}>
        {photo && <Backdrop url={cover} />}
        <div className="flex items-end gap-8 max-[1199px]:gap-6">
          {!photo && (
            <div className={`size-[clamp(168px,20vw,248px)] shrink-0 [&>*]:!size-full ${kind === "artist" ? "" : "shadow-[0_24px_60px_rgba(0,0,0,.35)]"}`}>
              {art ? art(248) : <Cover url={cover} size={248} alt={title} kind={kind} />}
            </div>
          )}
          <div className={photo ? "max-w-[58%]" : "min-w-0 flex-1"}>
            {over && <p className={caps}>{over}</p>}
            <h1
              className="mt-2 line-clamp-2 pb-[.1em] font-display leading-[1.02] font-extrabold tracking-[-0.045em] text-balance"
              style={{ fontSize: titleSize(title) }}
            >
              {title}
            </h1>
            {meta && <p className="mt-3 text-[14px] text-fg-secondary">{meta}</p>}
            {about}
          </div>
        </div>
        <div className={`flex flex-wrap items-center gap-3 ${photo ? "on-picture" : ""}`}>{children}</div>
      </header>
      {/* The small header that stays. It takes no room, and only moves and fades (ADR-0004). */}
      <div aria-hidden className="pointer-events-none sticky -top-8 z-10 -mt-9 h-0">
        <div
          className={`flex h-14 items-center gap-3 border-b border-hairline-subtle bg-bg-base transition-[opacity,translate] duration-150 ${
            past ? "translate-y-0 opacity-100" : "-translate-y-full opacity-0"
          }`}
          style={{ marginInline: "calc(-1 * var(--page-x))", paddingInline: "var(--page-x)" }}
        >
          {art ? <span className="size-9 overflow-hidden [&>*]:!size-full">{art(36)}</span> : <Cover url={cover} size={36} alt="" kind={kind} />}
          <span className="truncate font-display text-[16px] font-bold">{title}</span>
        </div>
      </div>
    </>
  );
}
