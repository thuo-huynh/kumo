import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import BackIcon from "../assets/icons/chevron-left.svg?react";
import ForwardIcon from "../assets/icons/chevron-right.svg?react";
import CloseIcon from "../assets/icons/close.svg?react";
import MaximizeIcon from "../assets/icons/maximize.svg?react";
import MinimizeIcon from "../assets/icons/minimize.svg?react";
import RestoreIcon from "../assets/icons/restore.svg?react";
import { useStage } from "../lib/useStage";
import { useUi } from "../stores/ui";
import { HomeSource } from "./HomeSource";
import { Logo } from "./Logo";

function BarButton({ label, onClick, children, danger }: { label: string; onClick: () => void; children: ReactNode; danger?: boolean }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      className={`flex size-[38px] items-center justify-center rounded-full text-fg-secondary ${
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
  // Now Playing reaches up behind the bar: no line between them.
  const joined = useUi((s) => s.nowPlaying && !s.mini);
  // The Visualizer is dark in every Theme, and so is the bar on top of it.
  const onStage = useUi((s) => s.visualizer);
  const mini = useUi((s) => s.mini !== null);
  const stage = useStage();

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

  const icon = "size-3.5";
  return (
    // Above dialog overlays, and still clickable while a modal dialog is open.
    <header
      data-tauri-drag-region
      className={`pointer-events-auto relative z-60 flex h-[50px] shrink-0 items-center gap-1 border-b pr-2 pl-[22px] ${joined ? "border-transparent" : "border-hairline-subtle"}`}
      style={onStage ? stage.variables : undefined}
    >
      {/* pointer-events-none lets drags on the logo reach the drag region. */}
      <div className="pointer-events-none mr-4 flex items-center gap-2.5">
        <Logo />
        <span className="font-display text-[15px] font-bold tracking-[-0.02em]">Kumo</span>
      </div>
      {/* The router keeps its places in the window's own history. */}
      <BarButton label={t("nav.back")} onClick={() => window.history.back()}>
        <BackIcon className="size-[18px]" />
      </BarButton>
      <BarButton label={t("nav.forward")} onClick={() => window.history.forward()}>
        <ForwardIcon className="size-[18px]" />
      </BarButton>
      {/* The Mini player has neither Home nor room for it. */}
      {!mini && <HomeSource />}
      <span className="pointer-events-none flex-1" />
      <BarButton label={t("window.minimize")} onClick={() => void getCurrentWindow().minimize()}>
        <MinimizeIcon className={icon} />
      </BarButton>
      <BarButton label={t(maximized ? "window.restore" : "window.maximize")} onClick={() => void getCurrentWindow().toggleMaximize()}>
        {maximized ? <RestoreIcon className={icon} /> : <MaximizeIcon className={icon} />}
      </BarButton>
      <BarButton label={t("window.close")} onClick={() => void getCurrentWindow().close()} danger>
        <CloseIcon className={icon} />
      </BarButton>
    </header>
  );
}
