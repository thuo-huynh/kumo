import type { ReactNode } from "react";
import { Cover } from "./Cover";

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
  return (
    <header className="mb-5 flex items-end gap-5">
      <Cover url={cover} size={180} alt={title} kind={kind} />
      <div className="min-w-0">
        <h1 className="truncate font-display text-[36px] leading-tight font-extrabold tracking-[-0.04em]">{title}</h1>
        <p className="mt-1 mb-4 text-fg-secondary">{meta}</p>
        <div className="flex flex-wrap gap-2">{children}</div>
      </div>
    </header>
  );
}
