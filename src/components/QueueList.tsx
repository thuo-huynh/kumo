import { useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { useTranslation } from "react-i18next";
import EditIcon from "../assets/icons/edit.svg?react";
import CloseIcon from "../assets/icons/close.svg?react";
import DragIcon from "../assets/icons/drag-handle.svg?react";
import PlusIcon from "../assets/icons/plus.svg?react";
import SmartIcon from "../assets/icons/shuffle-smart.svg?react";
import TrashIcon from "../assets/icons/trash.svg?react";
import { removeFromQueue } from "../lib/libraryActions";
import * as q from "../lib/queue";
import { saveSettings } from "../lib/saveSettings";
import { useJam } from "../player/jamState";
import { enhanceQueue } from "../player/radio";
import { MAX_QUEUES } from "../player/slots";
import { usePlayer } from "../player/store";
import { useSettings } from "../stores/settings";
import { Cover } from "./Cover";
import { NameDialog } from "./dialogs";
import { ExportMenu } from "./ExportMenu";
import { SmartReorder } from "./SmartReorder";
import { SuggestedMark } from "./TrackList";
import { formatTime } from "../lib/formatTime";
import { trackContext } from "./TrackMenu";
import { caps, chip, IconButton, Switch } from "./ui";
import { VirtualList } from "./VirtualList";

/** Smart shuffle, on while the Queue holds suggestions. */
function EnhanceButton() {
  const { t } = useTranslation();
  const on = usePlayer((s) => q.isEnhanced(s.queue));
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
      <SmartIcon className="size-[18px]" />
    </IconButton>
  );
}

/** What can be done with the whole Queue. */
export function QueueActions() {
  const { t } = useTranslation();
  const queue = usePlayer((s) => s.queue);
  const active = usePlayer((s) => s.activeQueue);
  return (
    <div className="flex items-center">
      <EnhanceButton />
      <SmartReorder icon="small" list={`queue:${active}`} tracks={q.upcoming(queue)} reorder={usePlayer.getState().reorderUpcoming} />
      <ExportMenu icon="small" name={t("player.queue")} tracks={queue.order.map((i) => queue.items[i])} />
    </div>
  );
}

/** The Queues kept: by the name they were given, or numbered in the order they were made. */
export function QueueTabs() {
  const { t } = useTranslation();
  const queues = usePlayer((s) => s.queues);
  const active = usePlayer((s) => s.activeQueue);
  const [renaming, setRenaming] = useState(false);
  const { switchQueue, newQueue, deleteQueue, renameQueue } = usePlayer.getState();
  const names = queues.map((slot, i) => slot.name ?? t("queues.name", { n: i + 1 }));
  return (
    <div role="group" aria-label={t("queue.list")} className="flex flex-wrap items-center gap-2">
      {queues.map((slot, i) => (
        <button key={slot.id} type="button" aria-pressed={slot.id === active} className={`max-w-44 ${chip}`} onClick={() => switchQueue(slot.id)}>
          <span className="truncate">{names[i]}</span>
        </button>
      ))}
      <span className="flex">
        <IconButton label={t("queues.new")} className="!size-9" disabled={queues.length >= MAX_QUEUES} onClick={newQueue}>
          <PlusIcon className="size-4" />
        </IconButton>
        <IconButton label={t("queue.rename")} className="!size-9" onClick={() => setRenaming(true)}>
          <EditIcon className="size-4" />
        </IconButton>
        {queues.length > 1 && (
          <IconButton label={t("queues.delete")} className="!size-9" onClick={() => deleteQueue(active)}>
            <TrashIcon className="size-4" />
          </IconButton>
        )}
      </span>
      <NameDialog
        open={renaming}
        onClose={() => setRenaming(false)}
        title={t("queue.rename")}
        initial={names[queues.findIndex((slot) => slot.id === active)]}
        submitLabel={t("queue.save")}
        onSubmit={(name) => renameQueue(active, name)}
      />
    </div>
  );
}

const ROW = 58;
let dragged = -1;

/** The Queue in play order, so Shuffle is respected; it opens at the Track that plays. */
export function QueueList() {
  const { t } = useTranslation();
  const queue = usePlayer((s) => s.queue);
  const activeQueue = usePlayer((s) => s.activeQueue);
  const [target, setTarget] = useState(-1);
  const ref = useRef<HTMLDivElement>(null);
  const { position, order, items } = queue;
  const at = useRef(position);
  at.current = position;
  useEffect(() => {
    const scroller = ref.current?.closest<HTMLElement>("[data-scroll]");
    if (scroller) scroller.scrollTop = at.current * ROW;
  }, [activeQueue]);

  if (!order.length) return <p className="py-4 text-fg-secondary">{t("player.queueEmpty")}</p>;
  const { jumpTo, move } = usePlayer.getState();
  const next = q.upcoming(queue);
  const minutes = Math.round(next.reduce((sum, track) => sum + (track.durationSec ?? 0), 0) / 60);
  /** Moves by keyboard; the focus goes along. */
  const step = (from: number, to: number) => {
    if (to < 0 || to >= order.length) return;
    flushSync(() => move(from, to));
    ref.current?.querySelector<HTMLElement>(`[data-handle="${to}"]`)?.focus();
  };

  return (
    <div ref={ref} className="-mx-2.5">
      <VirtualList
        count={order.length + 1}
        rowHeight={ROW}
        row={(index) => {
          // A line of its own after the Track that plays.
          if (index === position + 1) {
            return (
              <div className={`flex h-full items-center justify-between gap-3 px-2.5 ${caps}`}>
                <span>{t("queue.next", { count: next.length })}</span>
                {minutes > 0 && <span>{t("queue.minutes", { count: minutes })}</span>}
              </div>
            );
          }
          const place = index > position ? index - 1 : index;
          const track = items[order[place]];
          const current = place === position;
          return (
            <div
              {...trackContext(track)}
              aria-current={current ? "true" : undefined}
              className={`group flex h-full items-center gap-3.5 rounded-surface px-2.5 hover:bg-overlay-hover ${current ? "bg-accent-tint" : ""} ${
                place < position ? "opacity-60" : ""
              } ${target !== place ? "" : dragged > place ? "shadow-[inset_0_2px_0_var(--k-accent-base)]" : "shadow-[inset_0_-2px_0_var(--k-accent-base)]"}`}
              onDragOver={(e) => {
                if (dragged < 0) return;
                e.preventDefault();
                e.stopPropagation();
                setTarget(place);
              }}
              onDrop={(e) => {
                if (dragged < 0) return;
                e.preventDefault();
                e.stopPropagation();
                move(dragged, place);
                dragged = -1;
                setTarget(-1);
              }}
            >
              <button
                type="button"
                aria-label={t("player.jumpTo", { title: track.title })}
                className="flex min-w-0 flex-1 items-center gap-3.5 text-left"
                onClick={() => jumpTo(place)}
              >
                <Cover url={track.thumbnailUrl} size={42} alt="" />
                <span className="min-w-0">
                  <span className={`block truncate leading-[1.35] font-semibold ${current ? "text-accent" : ""}`}>{track.title}</span>
                  <span className="block truncate text-[14px] leading-[1.35] text-fg-secondary">{track.artists.join(", ")}</span>
                </span>
              </button>
              {track.suggested && <SuggestedMark />}
              <span className="relative flex h-9 w-12 shrink-0 items-center justify-end">
                <span className="font-mono text-[12px] text-fg-secondary group-focus-within:opacity-0 group-hover:opacity-0">
                  {track.durationSec ? formatTime(track.durationSec) : ""}
                </span>
                <IconButton
                  label={t("player.removeFromQueue", { title: track.title })}
                  className="absolute right-0 !size-9 opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
                  onClick={() => removeFromQueue(place)}
                >
                  <CloseIcon className="size-4" />
                </IconButton>
              </span>
              <button
                type="button"
                data-handle={place}
                draggable
                aria-label={t("queue.move", { title: track.title })}
                className="flex h-9 w-6 shrink-0 cursor-grab items-center justify-center rounded-surface text-fg-secondary hover:text-fg-primary"
                onKeyDown={(e) => {
                  if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
                  e.preventDefault();
                  step(place, place + (e.key === "ArrowUp" ? -1 : 1));
                }}
                onDragStart={(e) => {
                  dragged = place;
                  e.dataTransfer.setData("text/plain", track.title);
                  e.dataTransfer.effectAllowed = "move";
                  e.dataTransfer.setDragImage(e.currentTarget.parentElement!, 20, ROW / 2);
                }}
                onDragEnd={() => {
                  dragged = -1;
                  setTarget(-1);
                }}
              >
                <DragIcon className="size-4" />
              </button>
            </div>
          );
        }}
      />
    </div>
  );
}

export function AutoplaySwitch() {
  const { t } = useTranslation();
  const off = useSettings((s) => s.autoplayOff);
  return (
    <div className="flex h-14 shrink-0 items-center justify-between gap-4 border-t border-hairline-subtle font-semibold">
      {t("queue.autoplay")}
      <Switch label={t("queue.autoplay")} checked={!off} onChange={(on) => saveSettings({ autoplayOff: !on })} />
    </div>
  );
}
