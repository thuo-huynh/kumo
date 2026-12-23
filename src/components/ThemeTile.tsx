import type { CSSProperties, ReactNode } from "react";
import type { Theme } from "../lib/theme";
import { blend } from "../lib/color";

/** A window in miniature, in the colours of the Theme. */
export function ThemeSample({ theme: { base, keys } }: { theme: Pick<Theme, "base" | "keys"> }) {
  const glow = base === "dark" ? 55 : 70;
  const style: CSSProperties = {
    background: `radial-gradient(120% 120% at 95% -10%, color-mix(in srgb, ${keys.glow1} ${glow}%, transparent), transparent 70%), radial-gradient(90% 90% at 0% 110%, color-mix(in srgb, ${keys.glow2} ${glow}%, transparent), transparent 70%), ${keys.background}`,
  };
  const line = (color: string, className: string) => <span className={`block rounded-[1px] ${className}`} style={{ background: color }} />;
  const muted = blend(keys.text, 0.55, keys.background);
  return (
    <span aria-hidden className="flex aspect-[1.45] overflow-hidden rounded-surface border border-hairline-control" style={style}>
      <span className="flex w-[24%] flex-col gap-[7%] border-r px-[7%] pt-[9%]" style={{ borderColor: blend(keys.text, 0.12, keys.background) }}>
        {line(keys.accent, "h-[4%] w-full")}
        {line(muted, "h-[4%] w-3/4")}
        {line(muted, "h-[4%] w-full")}
        {line(muted, "h-[4%] w-2/3")}
      </span>
      <span className="flex min-w-0 flex-1 flex-col px-[8%] pt-[10%] pb-[9%]">
        {line(keys.text, "h-[11%] w-3/5")}
        {line(muted, "mt-[5%] h-[4%] w-2/5")}
        <span className="mt-[10%] grid flex-1 grid-cols-3 gap-[6%]">
          {[0, 1, 2].map((i) => (
            <span key={i} className="rounded-[1px]" style={{ background: keys.surface }} />
          ))}
        </span>
        <span className="mt-[8%] flex items-center gap-[6%]">
          <span className="size-2 shrink-0 rounded-full" style={{ background: keys.accent }} />
          {line(keys.accent, "h-0.5 w-3/5")}
        </span>
      </span>
    </span>
  );
}

export function ThemeTile({
  theme,
  name,
  kind,
  worn,
  onWear,
  children,
}: {
  theme: Pick<Theme, "base" | "keys">;
  name: string;
  kind: string;
  worn: boolean;
  onWear: () => void;
  children?: ReactNode;
}) {
  return (
    <div className="min-w-0">
      <button
        type="button"
        aria-label={name}
        aria-pressed={worn}
        className="block w-full rounded-surface text-left outline-offset-3 transition-transform hover:-translate-y-0.5 aria-pressed:outline-2 aria-pressed:outline-accent"
        onClick={onWear}
      >
        <ThemeSample theme={theme} />
      </button>
      <div className="mt-2.5 flex min-h-6 items-center gap-2">
        <span className="truncate font-semibold">{name}</span>
        <span className="font-mono text-[11px] text-fg-secondary">{kind}</span>
        {children}
      </div>
    </div>
  );
}
