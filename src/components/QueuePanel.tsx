import { useTranslation } from "react-i18next";
import { useTrackDrop } from "../lib/dnd";
import * as q from "../lib/queue";
import { usePlayer } from "../player/store";
import { MAX_QUEUES } from "../player/slots";
import { useUi } from "../stores/ui";
import CloseIcon from "../assets/icons/close.svg?react";
import PlusIcon from "../assets/icons/plus.svg?react";
import TrashIcon from "../assets/icons/trash.svg?react";
import { useState } from "react";
import { isEnhanced } from "../lib/queue";
import { useJam } from "../player/jamState";
import { enhanceQueue } from "../player/radio";
import { ExportMenu } from "./ExportMenu";
import SmartIcon from "../assets/icons/shuffle-smart.svg?react";
import { Cover } from "./Cover";
import { SmartReorder } from "./SmartReorder";
import { SuggestedMark } from "./TrackList";
import { IconButton } from "./ui";
import { VirtualList } from "./VirtualList";

/** The Queues kept, numbered in the order they were made. */
function QueueTabs() {
  const { t } = useTranslation();
  const queues = usePlayer((s) => s.queues);
  const active = usePlayer((s) => s.activeQueue);
  const { switchQueue, newQueue, deleteQueue } = usePlayer.getState();
  return (
    <div className="mb-2 flex flex-wrap items-center gap-1">
      {queues.map((slot, i) => (
        <button
          key={slot.id}
          type="button"
          aria-label={t("queues.name", { n: i + 1 })}
          aria-pressed={slot.id === active}
          className={`size-8 rounded-control text-[13px] ${
            slot.id === active ? "bg-overlay-selected text-accent" : "text-fg-secondary hover:bg-overlay-hover"
          }`}
          onClick={() => switchQueue(slot.id)}
        >
          {i + 1}
        </button>
      ))}
      <IconButton label={t("queues.new")} disabled={queues.length >= MAX_QUEUES} onClick={newQueue}>
        <PlusIcon className="size-4" />
      </IconButton>
      {queues.length > 1 && (
        <IconButton label={t("queues.delete")} className="ml-auto" onClick={() => deleteQueue(active)}>
          <TrashIcon className="size-4" />
        </IconButton>
      )}
    </div>
  );
}

/** Smart shuffle, on while the Queue holds suggestions. */
function EnhanceButton() {
  const { t } = useTranslation();
  const on = usePlayer((s) => isEnhanced(s.queue));
  const empty = usePlayer((s) => s.queue.order.length === 0);
  // A Jam guest follows the host's Queue.
  const guest = useJam((s) => s.role === "guest");
  const [busy, setBusy] = useState(false);
  return (
    <IconButton
      label={t(on ? "radio.unenhance" : "radio.enhance")}
      active={on}
      disabled={empty || busy || guest}
      onClick={() => {
        if (on) return usePlayer.getState().removeSuggestions();
        setBusy(true);
        void enhanceQueue().finally(() => setBusy(false));
      }}
    >
      <SmartIcon className="size-4" />
    </IconButton>
  );
}

/** Shows the Queue in play order, so Shuffle is respected. */
export function QueuePanel() {
  const { t } = useTranslation();
  const queue = usePlayer((s) => s.queue);
  const active = usePlayer((s) => s.activeQueue);
  const { jumpTo, removeAt, addToQueue, reorderUpcoming } = usePlayer.getState();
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
        <span className="ml-auto flex items-center gap-1">
          <ExportMenu
            name={t("player.queue")}
            tracks={queue.order.map((i) => queue.items[i])}
            className="h-8 rounded-control px-2 text-[13px] text-fg-secondary hover:bg-overlay-hover disabled:opacity-50"
          />
          <EnhanceButton />
        </span>
        <IconButton label={t("library.close")} onClick={() => useUi.setState({ queueOpen: false })}>
          <CloseIcon className="size-4" />
        </IconButton>
      </div>
      <QueueTabs />
      {queue.order.length > 0 && (
        <div className="mb-2">
          <SmartReorder list={`queue:${active}`} tracks={q.upcoming(queue)} reorder={reorderUpcoming} />
        </div>
      )}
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
              {track.suggested && <SuggestedMark />}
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
