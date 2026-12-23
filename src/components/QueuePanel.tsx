import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import CloseIcon from "../assets/icons/close.svg?react";
import { useTrackDrop } from "../lib/dnd";
import { usePlayer } from "../player/store";
import { useUi } from "../stores/ui";
import { AutoplaySwitch, QueueActions, QueueList, QueueTabs } from "./QueueList";
import { IconButton } from "./ui";

const close = () => useUi.setState({ queueOpen: false });
/** Under this width it lies over the page (see `.queue-panel`). */
const FLOATS = "(max-width: 1199px)";

/** Beside the page in a wide window, over it in a narrow one. */
export function QueuePanel() {
  const { t } = useTranslation();
  const { over, drop } = useTrackDrop(usePlayer.getState().addToQueue);
  const ref = useRef<HTMLElement>(null);
  useEffect(() => {
    const floats = () => window.matchMedia?.(FLOATS).matches;
    const onKey = (e: KeyboardEvent) => {
      // An open menu or dialog closes first.
      if (e.key === "Escape" && !e.defaultPrevented && floats()) close();
    };
    const onPointer = (e: PointerEvent) => {
      const target = e.target as Element;
      const outside = !ref.current?.contains(target) && target.closest("main, nav, header");
      if (outside && floats()) close();
    };
    document.addEventListener("keydown", onKey);
    document.addEventListener("pointerdown", onPointer);
    return () => {
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("pointerdown", onPointer);
    };
  }, []);
  return (
    <aside
      ref={ref}
      aria-label={t("player.queue")}
      className={`queue-panel flex w-[348px] shrink-0 flex-col border-l border-hairline-subtle px-[22px] pt-5 ${
        over ? "outline-2 -outline-offset-2 outline-accent" : ""
      }`}
      {...drop}
      onKeyDown={(e) => e.key === "Escape" && !e.defaultPrevented && close()}
    >
      <div className="mb-3 flex items-center">
        <h2 className="mr-auto font-display text-[19px] font-bold tracking-[-0.02em]">{t("player.queue")}</h2>
        <QueueActions />
        <IconButton label={t("library.close")} className="-mr-2.5" onClick={close}>
          <CloseIcon className="size-[18px]" />
        </IconButton>
      </div>
      <QueueTabs />
      <div data-scroll className="-mx-[22px] mt-3 min-h-0 flex-1 overflow-y-auto px-[22px] pb-3">
        <QueueList />
      </div>
      <AutoplaySwitch />
    </aside>
  );
}
