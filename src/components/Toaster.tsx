import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import CheckIcon from "../assets/icons/check.svg?react";
import CloseIcon from "../assets/icons/close.svg?react";
import WarningIcon from "../assets/icons/warning.svg?react";
import { PreviewNotice } from "./Preview";
import { dismissToast, useUi, type Toast } from "../stores/ui";

/** Long enough to read; longer when there is something to press. */
const STAYS_MS = 4000;
const STAYS_WITH_ACTION_MS = 8000;

function Pill({ toast: { id, text, tone, action } }: { toast: Toast }) {
  const { t } = useTranslation();
  const [held, setHeld] = useState(false);
  const left = useRef(action ? STAYS_WITH_ACTION_MS : STAYS_MS);
  // Waits while it is pointed at or holds the focus, then goes on with the time that was left.
  useEffect(() => {
    if (held) return;
    const since = Date.now();
    const timer = setTimeout(() => dismissToast(id), left.current);
    return () => {
      clearTimeout(timer);
      left.current = Math.max(1500, left.current - (Date.now() - since));
    };
  }, [held, id]);
  const error = tone === "error";
  const Icon = error ? WarningIcon : CheckIcon;
  return (
    <div
      className={`page-enter pointer-events-auto flex min-h-12 max-w-full items-center gap-3 rounded-[24px] py-2 pr-2.5 pl-5 text-[14px] font-semibold shadow-[0_12px_32px_rgba(0,0,0,.3)] ${
        error ? "bg-accent text-accent-on" : "bg-fg-primary text-fg-inverse"
      }`}
      onPointerEnter={() => setHeld(true)}
      onPointerLeave={() => setHeld(false)}
      onFocus={() => setHeld(true)}
      onBlur={() => setHeld(false)}
    >
      <Icon aria-hidden className="size-[18px] shrink-0" />
      <span className="min-w-0 break-words select-text">{text}</span>
      {action && (
        <button
          type="button"
          className="shrink-0 rounded-full px-2 underline underline-offset-3 outline-current"
          onClick={() => {
            dismissToast(id);
            action.run();
          }}
        >
          {action.label}
        </button>
      )}
      <button
        type="button"
        aria-label={t("undo.dismiss")}
        className="flex size-7 shrink-0 items-center justify-center rounded-full opacity-70 outline-current hover:opacity-100"
        onClick={() => dismissToast(id)}
      >
        <CloseIcon className="size-3.5" />
      </button>
    </div>
  );
}

export function Toaster() {
  const toasts = useUi((s) => s.toasts);
  return (
    <div
      aria-live="polite"
      className="pointer-events-none fixed inset-x-6 bottom-28 z-70 flex flex-col items-center gap-2"
    >
      {toasts.map((toast) => (
        <Pill key={toast.id} toast={toast} />
      ))}
      <PreviewNotice />
    </div>
  );
}
