import { Tooltip } from "radix-ui";
import type { ComponentProps, ReactNode } from "react";

export const menuContent =
  "z-50 min-w-48 rounded-surface border border-hairline-default bg-bg-elevated p-1 text-[13px] shadow-lg";
export const menuItem =
  "flex h-8 cursor-default items-center rounded-control px-3 outline-none data-[highlighted]:bg-overlay-hover";
export const dialogOverlay = "fixed inset-0 z-40 bg-overlay-scrim";
export const dialogContent =
  "fixed top-1/2 left-1/2 z-50 w-96 -translate-x-1/2 -translate-y-1/2 rounded-surface border border-hairline-default bg-bg-elevated p-5";
export const primaryButton =
  "inline-flex h-9 items-center gap-2 rounded-control bg-accent px-4 text-[13px] font-semibold text-accent-on hover:bg-accent-hover active:bg-accent-pressed disabled:opacity-40";
export const secondaryButton =
  "inline-flex h-9 items-center gap-2 rounded-control border border-hairline-control px-4 text-[13px] hover:bg-overlay-hover disabled:opacity-40";

export function Tip({ label, children }: { label: string; children: ReactNode }) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger asChild>{children}</Tooltip.Trigger>
      <Tooltip.Portal>
        <Tooltip.Content sideOffset={6} className="z-50 rounded-control bg-bg-elevated px-2 py-1 text-[12px]">
          {label}
        </Tooltip.Content>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

/** An icon-only button: the label is its accessible name and its tooltip. */
export function IconButton({
  label,
  children,
  className = "",
  active,
  ...props
}: ComponentProps<"button"> & { label: string; active?: boolean; children: ReactNode }) {
  return (
    <Tip label={label}>
      <button
        type="button"
        aria-label={label}
        aria-pressed={active}
        className={`flex size-8 shrink-0 items-center justify-center rounded-control hover:bg-overlay-hover disabled:opacity-40 ${
          active ? "text-accent" : "text-fg-secondary hover:text-fg-primary"
        } ${className}`}
        {...props}
      >
        {children}
      </button>
    </Tip>
  );
}

export function PageTitle({ children }: { children: ReactNode }) {
  return <h1 className="font-display text-[36px] leading-tight font-extrabold tracking-[-0.04em]">{children}</h1>;
}
