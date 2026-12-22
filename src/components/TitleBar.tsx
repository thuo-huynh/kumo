import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import CloseIcon from "../assets/icons/close.svg?react";
import MaximizeIcon from "../assets/icons/maximize.svg?react";
import MinimizeIcon from "../assets/icons/minimize.svg?react";
import RestoreIcon from "../assets/icons/restore.svg?react";
import markUrl from "../../assets/brand/kumo-mark.svg";

function CaptionButton({
  label,
  onClick,
  children,
  danger,
}: {
  label: string;
  onClick: () => void;
  children: ReactNode;
  danger?: boolean;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      className={`flex h-(--k-size-title-bar-caption-button-height) w-(--k-size-title-bar-caption-button-width) items-center justify-center rounded-control text-fg-secondary ${
        danger ? "hover:bg-status-error hover:text-fg-inverse" : "hover:bg-overlay-hover hover:text-fg-primary"
      }`}
    >
      {children}
    </button>
  );
}

/** Replaces the OS title bar (`decorations: false`) so the window chrome follows the Theme. */
export function TitleBar() {
  const { t } = useTranslation();
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!isTauri()) return;
    const appWindow = getCurrentWindow();
    let stale = false;
    const sync = () => void appWindow.isMaximized().then((value) => !stale && setMaximized(value));
    sync();
    const unlisten = appWindow.onResized(sync);
    return () => {
      stale = true;
      void unlisten.then((stop) => stop());
    };
  }, []);

  const icon = "size-(--k-size-title-bar-caption-icon)";
  return (
    // Above dialog overlays, and still clickable while a modal dialog is open.
    <header
      data-tauri-drag-region
      className="pointer-events-auto relative z-60 flex h-(--k-size-title-bar-height) shrink-0 items-center justify-between border-b border-hairline-subtle bg-bg-raised pr-1.5 pl-(--k-size-title-bar-drag-area-inset)"
    >
      {/* pointer-events-none lets drags on the logo reach the drag region. */}
      <div className="pointer-events-none flex items-center gap-2">
        <img src={markUrl} alt="" className="size-(--k-size-title-bar-logo-mark)" />
        <span className="font-display text-[13px] font-bold">Kumo</span>
      </div>
      <div className="flex gap-0.5">
        <CaptionButton label={t("window.minimize")} onClick={() => void getCurrentWindow().minimize()}>
          <MinimizeIcon className={icon} />
        </CaptionButton>
        <CaptionButton
          label={t(maximized ? "window.restore" : "window.maximize")}
          onClick={() => void getCurrentWindow().toggleMaximize()}
        >
          {maximized ? <RestoreIcon className={icon} /> : <MaximizeIcon className={icon} />}
        </CaptionButton>
        <CaptionButton label={t("window.close")} onClick={() => void getCurrentWindow().close()} danger>
          <CloseIcon className={icon} />
        </CaptionButton>
      </div>
    </header>
  );
}
