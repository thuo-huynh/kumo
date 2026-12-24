import { AlertDialog, Dialog, RadioGroup, Slider as Radix, Switch as RadixSwitch, Tooltip } from "radix-ui";
import { useId, type ComponentProps, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { NavLink } from "react-router";
import CloseIcon from "../assets/icons/close.svg?react";
import SearchIcon from "../assets/icons/search.svg?react";
import { focusFirstInput, returnFocus } from "../lib/focus";

const pill =
  "inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-control text-[14px] font-semibold transition-transform active:scale-[.97] disabled:pointer-events-none disabled:opacity-40";
export const primaryButton = `${pill} h-10 bg-accent px-5 text-accent-on hover:bg-accent-hover active:bg-accent-pressed`;
export const secondaryButton = `${pill} h-10 border border-hairline-control px-5 hover:bg-overlay-hover aria-pressed:border-accent aria-pressed:bg-accent-tint`;
export const ghostButton = `${pill} h-10 px-4 text-fg-secondary hover:bg-overlay-hover hover:text-fg-primary`;
/** For rows, where a full button is too much. */
export const smallButton = `${pill} h-8 border border-hairline-control px-3.5 text-[13px] hover:bg-overlay-hover aria-pressed:border-accent aria-pressed:bg-accent-tint`;
export const chip = `${pill} h-[34px] border border-hairline-control px-4 text-[13px] hover:bg-overlay-hover aria-pressed:border-fg-primary aria-pressed:bg-fg-primary aria-pressed:text-fg-inverse`;

/** The title bar stays above everything, so a menu keeps clear of it. */
export const menuPadding = { top: 58, right: 8, bottom: 8, left: 8 };
export const menuContent =
  "z-50 max-h-[min(70vh,560px,var(--radix-dropdown-menu-content-available-height))] min-w-56 overflow-y-auto rounded-panel border border-hairline-control bg-bg-elevated p-1.5 text-[14px] shadow-[0_20px_50px_rgba(0,0,0,.35)]";
export const menuItem =
  "flex h-9 cursor-default items-center gap-3 rounded-[6px] px-3 outline-none data-[disabled]:text-fg-disabled data-[highlighted]:bg-overlay-hover";
export const menuLine = "my-1.5 h-px bg-hairline-subtle";

export const dialogOverlay = "fixed inset-0 z-40 bg-overlay-scrim";
export const dialogContent =
  "fixed top-1/2 left-1/2 z-50 max-h-[calc(100vh-96px)] w-[520px] max-w-[calc(100vw-48px)] -translate-x-1/2 -translate-y-1/2 overflow-y-auto rounded-panel border border-hairline-control bg-bg-elevated px-7 py-[26px] shadow-[0_30px_80px_rgba(0,0,0,.5)]";
export const dialogTitle = "font-display text-[22px] leading-tight font-extrabold tracking-[-0.03em]";

export const input =
  "h-10 min-w-0 rounded-control border border-hairline-control bg-transparent px-[18px] text-[14px] font-medium placeholder:text-fg-secondary";
export const select =
  "h-10 max-w-full min-w-0 rounded-control border border-hairline-control bg-transparent px-4 text-[13px] font-semibold hover:bg-overlay-hover disabled:text-fg-disabled";

/** Small capitals over columns and titles. */
export const caps = "font-mono text-[11px] font-medium tracking-[0.14em] text-fg-secondary uppercase";
export const mono = "font-mono text-[12px] text-fg-secondary";
/** A bordered box. */
export const panel = "rounded-panel border border-hairline-control p-6";

export function Tip({ label, children }: { label: string; children: ReactNode }) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger asChild>{children}</Tooltip.Trigger>
      <Tooltip.Portal>
        <Tooltip.Content
          sideOffset={6}
          className="z-70 max-w-72 rounded-[6px] border border-hairline-control bg-bg-elevated px-2.5 py-1 text-[12px]"
        >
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
  ring,
  ...props
}: ComponentProps<"button"> & { label: string; active?: boolean; ring?: boolean; children: ReactNode }) {
  return (
    <Tip label={label}>
      <button
        type="button"
        aria-label={label}
        aria-pressed={active}
        className={`flex shrink-0 items-center justify-center rounded-full transition-transform hover:bg-overlay-hover active:scale-[.96] disabled:pointer-events-none disabled:opacity-40 ${
          ring ? "size-[42px] border border-hairline-control" : "size-[38px]"
        } ${active ? "text-accent" : ring ? "" : "text-fg-secondary hover:text-fg-primary"} ${className}`}
        {...props}
      >
        {children}
      </button>
    </Tip>
  );
}

export function PageTitle({ children, meta, actions }: { children: ReactNode; meta?: ReactNode; actions?: ReactNode }) {
  return (
    <div className="flex flex-wrap items-end gap-x-3.5 gap-y-3">
      <div className="min-w-[min(100%,300px)] flex-1">
        <h1 className="font-display text-[clamp(32px,3.7vw,52px)] leading-[1.08] font-extrabold tracking-[-0.045em] text-balance">
          {children}
        </h1>
        {meta && <p className={`mt-3 ${caps}`}>{meta}</p>}
      </div>
      {actions}
    </div>
  );
}

/** A section's title on a hairline, with a way to the rest of it. */
export function SectionTitle({ children, more }: { children: ReactNode; more?: ReactNode }) {
  return (
    <div className="mb-[18px] flex items-baseline justify-between gap-4 border-b border-hairline-subtle pb-2.5">
      <h2 className="min-w-0 truncate font-display text-[20px] leading-tight font-bold tracking-[-0.02em]">{children}</h2>
      {more}
    </div>
  );
}
export const moreLink = "shrink-0 text-[13px] font-semibold text-fg-secondary hover:text-fg-primary";

export function Switch({
  label,
  checked,
  disabled,
  onChange,
}: {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <RadixSwitch.Root
      aria-label={label}
      checked={checked}
      disabled={disabled}
      onCheckedChange={onChange}
      className="flex h-7 w-12 shrink-0 items-center rounded-full border border-hairline-control p-[3px] data-[state=checked]:bg-accent disabled:opacity-40"
    >
      <RadixSwitch.Thumb className="block size-5 rounded-full bg-fg-secondary transition-transform data-[state=checked]:translate-x-5 data-[state=checked]:bg-accent-on" />
    </RadixSwitch.Root>
  );
}

/** One of a few, all in view. Arrow keys move the choice. */
export function Segmented<T extends string>({
  label,
  value,
  options,
  onChange,
  disabled,
}: {
  label: string;
  value: T;
  options: (readonly [T, ReactNode, string?])[];
  onChange: (value: T) => void;
  disabled?: boolean;
}) {
  return (
    <RadioGroup.Root
      aria-label={label}
      value={value}
      disabled={disabled}
      onValueChange={(next) => onChange(next as T)}
      className="inline-flex max-w-full shrink-0 flex-wrap rounded-[22px] border border-hairline-control p-[3px]"
    >
      {options.map(([option, text, name]) => (
        <RadioGroup.Item
          key={option}
          value={option}
          aria-label={name}
          className="flex h-9 items-center gap-2 rounded-full px-4 text-[13px] font-semibold whitespace-nowrap text-fg-secondary hover:text-fg-primary data-[state=checked]:bg-fg-primary data-[state=checked]:text-fg-inverse disabled:opacity-40"
        >
          {text}
        </RadioGroup.Item>
      ))}
    </RadioGroup.Root>
  );
}

export const tabRow = "flex gap-x-[30px] overflow-x-auto border-b border-hairline-subtle";
export const tabItem =
  "relative flex h-11 shrink-0 items-center text-[14px] font-semibold whitespace-nowrap text-fg-secondary hover:text-fg-primary aria-[current=page]:text-fg-primary aria-[current=page]:shadow-[inset_0_-3px_0_var(--k-accent-base)] aria-selected:text-fg-primary aria-selected:shadow-[inset_0_-3px_0_var(--k-accent-base)]";

/** Tabs that are places, so Back and links reach them. */
export function LinkTabs({ label, tabs }: { label: string; tabs: (readonly [to: string, text: string])[] }) {
  return (
    <nav aria-label={label} className={tabRow}>
      {tabs.map(([to, text]) => (
        <NavLink key={to} to={to} end replace className={`${tabItem} -outline-offset-2`}>
          {text}
        </NavLink>
      ))}
    </nav>
  );
}

export function Slider({
  label,
  value,
  min = 0,
  max = 100,
  step = 1,
  disabled,
  text,
  onChange,
  onCommit,
  className = "w-48",
  children,
}: {
  label: string;
  value: number;
  min?: number;
  max?: number;
  step?: number;
  disabled?: boolean;
  /** The value in words, for screen readers. */
  text?: string;
  onChange: (value: number) => void;
  onCommit?: (value: number) => void;
  className?: string;
  /** Drawn in place of the line. */
  children?: ReactNode;
}) {
  return (
    <Radix.Root
      value={[value]}
      min={min}
      max={max}
      step={step}
      disabled={disabled}
      onValueChange={([v]) => onChange(v)}
      onValueCommit={([v]) => onCommit?.(v)}
      className={`relative flex h-[18px] touch-none items-center data-[disabled]:opacity-40 ${className}`}
    >
      {children ?? (
        <Radix.Track className="relative h-0.5 grow bg-hairline-control">
          <Radix.Range className="absolute -top-px h-1 bg-accent-line" />
        </Radix.Track>
      )}
      <Radix.Thumb aria-label={label} aria-valuetext={text} className="block h-4 w-1 rounded-[2px] bg-accent-line transition-transform hover:scale-125 focus-visible:scale-125 active:scale-125" />
    </Radix.Root>
  );
}

/** A line above the player bar: something about where or how the sound plays. */
export function Banner({ text, tone = "text-accent", children }: { text: string; tone?: string; children?: ReactNode }) {
  return (
    <div role="status" className="flex min-h-11 items-center gap-3 border-t border-hairline-subtle px-7 py-1.5">
      <span className={`min-w-0 flex-1 text-[13px] font-semibold ${tone}`}>{text}</span>
      {children}
    </div>
  );
}

/** One line of the Settings: what it does on the left, its control on the right. */
export function Row({
  title,
  hint,
  disabled,
  children,
}: {
  title: ReactNode;
  hint?: ReactNode;
  disabled?: boolean;
  children?: ReactNode;
}) {
  return (
    <div className="flex min-h-[66px] flex-wrap items-center gap-x-6 gap-y-2 border-b border-hairline-subtle py-3">
      <div className={`min-w-60 flex-1 ${disabled ? "text-fg-disabled" : ""}`}>
        <div className="font-semibold">{title}</div>
        {hint && <div className={`text-[13px] ${disabled ? "" : "text-fg-secondary"}`}>{hint}</div>}
      </div>
      {children}
    </div>
  );
}

export function SwitchRow({
  label,
  hint,
  ...rest
}: { label: string; hint?: ReactNode } & Omit<ComponentProps<typeof Switch>, "label">) {
  return (
    <Row title={label} hint={hint} disabled={rest.disabled}>
      <Switch label={label} {...rest} />
    </Row>
  );
}

export function SearchField({ className = "", ...props }: Omit<ComponentProps<"input">, "type">) {
  return (
    <span className={`relative inline-flex min-w-0 items-center ${className}`}>
      <SearchIcon aria-hidden className="pointer-events-none absolute left-4 size-[18px] text-fg-secondary" />
      <input type="search" className={`${input} w-full pl-11`} {...props} />
    </span>
  );
}

/** A dialog with its title and a way out. Radix keeps the focus inside and gives it back. */
export function Modal({
  open,
  onClose,
  title,
  about,
  className = "",
  children,
}: {
  open: boolean;
  onClose: () => void;
  title: string;
  about?: ReactNode;
  className?: string;
  children: ReactNode;
}) {
  const { t } = useTranslation();
  return (
    <Dialog.Root open={open} onOpenChange={(o) => !o && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className={dialogOverlay} />
        <Dialog.Content
          className={`${dialogContent} ${className}`}
          onOpenAutoFocus={focusFirstInput}
          onCloseAutoFocus={returnFocus}
          {...(!about && { "aria-describedby": undefined })}
        >
          <div className="mb-5 flex items-start gap-3">
            <div className="min-w-0 flex-1">
              <Dialog.Title className={dialogTitle}>{title}</Dialog.Title>
              {about && <Dialog.Description className="mt-1 text-fg-secondary">{about}</Dialog.Description>}
            </div>
            <Dialog.Close asChild>
              <button
                type="button"
                aria-label={t("library.close")}
                className="-mt-1 -mr-2 flex size-[38px] shrink-0 items-center justify-center rounded-full text-fg-secondary hover:bg-overlay-hover hover:text-fg-primary"
              >
                <CloseIcon className="size-[18px]" />
              </button>
            </Dialog.Close>
          </div>
          {children}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

/** Asks before something that cannot be taken back. */
export function Confirm({
  open,
  title,
  body,
  action,
  onClose,
  onConfirm,
}: {
  open: boolean;
  title: string;
  body: string;
  action: string;
  onClose: () => void;
  onConfirm: () => void;
}) {
  const { t } = useTranslation();
  return (
    <AlertDialog.Root open={open} onOpenChange={(o) => !o && onClose()}>
      <AlertDialog.Portal>
        <AlertDialog.Overlay className={dialogOverlay} />
        <AlertDialog.Content className={dialogContent} onCloseAutoFocus={returnFocus}>
          <AlertDialog.Title className={dialogTitle}>{title}</AlertDialog.Title>
          <AlertDialog.Description className="mt-2 text-fg-secondary">{body}</AlertDialog.Description>
          <div className="mt-6 flex justify-end gap-2.5">
            <AlertDialog.Cancel className={secondaryButton}>{t("library.cancel")}</AlertDialog.Cancel>
            <AlertDialog.Action className={primaryButton} onClick={onConfirm}>
              {action}
            </AlertDialog.Action>
          </div>
        </AlertDialog.Content>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  );
}

/** A labelled native select, which brings typing ahead and the arrow keys with it. */
export function Pick({ label, children, ...props }: ComponentProps<"select"> & { label: string }) {
  const id = useId();
  return (
    <>
      <label htmlFor={id} className={caps}>
        {label}
      </label>
      <select id={id} {...props} className={`${select} ${props.className ?? ""}`}>
        {children}
      </select>
    </>
  );
}
