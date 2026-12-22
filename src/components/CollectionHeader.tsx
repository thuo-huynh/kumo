import { useEffect, useRef, useState, type ReactNode } from "react";
import { Cover } from "./Cover";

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

export function CollectionHeader({
  kind,
  title,
  cover,
  meta,
  children,
}: {
  kind: "album" | "artist" | "playlist";
  title: string;
  cover?: string;
  meta: ReactNode;
  children: ReactNode;
}) {
  const [ref, past] = useScrolledPast();
  return (
    <>
      <header ref={ref} className="mb-5 flex items-end gap-5">
        <Cover url={cover} size={180} alt={title} kind={kind} />
        <div className="min-w-0">
          <h1 className="truncate font-display text-[36px] leading-tight font-extrabold tracking-[-0.04em]">{title}</h1>
          <p className="mt-1 mb-4 text-fg-secondary">{meta}</p>
          <div className="flex flex-wrap gap-2">{children}</div>
        </div>
      </header>
      {/* The small header that stays. It takes no room, and only moves and fades (ADR-0004). */}
      <div aria-hidden className="pointer-events-none sticky -top-9 z-10 h-0">
        <div
          className={`-mx-12 flex h-14 items-center gap-3 border-b border-hairline-subtle bg-bg-base px-12 transition-[opacity,transform] duration-150 ${
            past ? "translate-y-0 opacity-100" : "-translate-y-full opacity-0"
          }`}
        >
          <Cover url={cover} size={32} alt="" kind={kind} />
          <span className="truncate font-display text-[18px] font-bold">{title}</span>
        </div>
      </div>
    </>
  );
}
