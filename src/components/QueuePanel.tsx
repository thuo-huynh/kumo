import { useTranslation } from "react-i18next";
import { useTrackDrop } from "../lib/dnd";
import { usePlayer } from "../player/store";
import { useUi } from "../stores/ui";
import CloseIcon from "../assets/icons/close.svg?react";
import { Cover } from "./Cover";
import { IconButton } from "./ui";
import { VirtualList } from "./VirtualList";

/** Shows the Queue in play order, so Shuffle is respected. */
export function QueuePanel() {
  const { t } = useTranslation();
  const queue = usePlayer((s) => s.queue);
  const { jumpTo, removeAt, addToQueue } = usePlayer.getState();
  const { over, drop } = useTrackDrop(addToQueue);
  return (
    <aside
      aria-label={t("player.queue")}
      data-scroll
      className={`w-80 shrink-0 overflow-y-auto border-l border-hairline-subtle bg-bg-raised p-3 ${over ? "outline-2 -outline-offset-2 outline-accent" : ""}`}
      {...drop}
      onKeyDown={(e) => e.key === "Escape" && useUi.setState({ queueOpen: false })}
    >
      <div className="mb-2 flex items-center justify-between">
        <h2 className="font-display text-[18px] font-bold">{t("player.queue")}</h2>
        <IconButton label={t("library.close")} onClick={() => useUi.setState({ queueOpen: false })}>
          <CloseIcon className="size-4" />
        </IconButton>
      </div>
      {queue.order.length === 0 && <p className="text-fg-secondary">{t("player.queueEmpty")}</p>}
      <VirtualList
        count={queue.order.length}
        rowHeight={52}
        row={(position) => {
          const track = queue.items[queue.order[position]];
          const current = position === queue.position;
          return (
            <div
              aria-current={current ? "true" : undefined}
              className={`flex h-[52px] items-center gap-2 rounded-control px-1 ${current ? "bg-overlay-selected" : ""}`}
            >
              <button
                type="button"
                aria-label={t("player.jumpTo", { title: track.title })}
                className="flex min-w-0 flex-1 items-center gap-2 text-left"
                onClick={() => jumpTo(position)}
              >
                <Cover url={track.thumbnailUrl} size={40} alt="" />
                <span className="min-w-0">
                  <span className={`block truncate ${current ? "text-accent" : ""}`}>{track.title}</span>
                  <span className="block truncate text-[12px] text-fg-tertiary">{track.artists.join(", ")}</span>
                </span>
              </button>
              <IconButton
                label={t("player.removeFromQueue", { title: track.title })}
                onClick={() => removeAt(position)}
              >
                <CloseIcon className="size-4" />
              </IconButton>
            </div>
          );
        }}
      />
    </aside>
  );
}
