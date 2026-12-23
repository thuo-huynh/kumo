/** Keeps the Queues in the database, so they are still there after a restart. */
import { useEffect } from "react";
import { dataApi, RESTORE_FAILED, RESTORED, RESTORING, type SavedQueue } from "../lib/data";
import { snapshot, type QueueSlot } from "./slots";
import { usePlayer, useProgress } from "./store";

const SAVE_AFTER_MS = 500;
/** How often the position of what is playing is written. */
const POSITION_EVERY_MS = 5_000;

const usable = (s: SavedQueue) => Array.isArray(s.state?.items) && Array.isArray(s.state?.order);

function connect() {
  /** Nothing is written until the saved Queues are in, or they would be lost. */
  let ready = false;
  let gone = false;
  let pending: ReturnType<typeof setTimeout> | undefined;
  let positionAt = 0;

  const save = () => {
    clearTimeout(pending);
    pending = undefined;
    const state = usePlayer.getState();
    const queues = snapshot(state, state.queue, useProgress.getState().positionSec).map((slot) => ({
      id: slot.id,
      active: slot.id === state.activeQueue,
      positionSec: slot.positionSec,
      state: slot.name ? { ...slot.queue, name: slot.name } : slot.queue,
    }));
    dataApi.saveQueues(queues).catch(() => {});
  };
  const savePosition = () => {
    positionAt = Date.now();
    dataApi.saveQueuePosition(usePlayer.getState().activeQueue, useProgress.getState().positionSec).catch(() => {});
  };

  const load = async (replace: boolean) => {
    ready = false;
    clearTimeout(pending);
    pending = undefined;
    try {
      const saved = (await dataApi.loadQueues()).filter(usable);
      if (gone) return;
      const slots: QueueSlot[] = saved.map(({ id, positionSec, state: { name, ...queue } }) => ({ id, name, queue, positionSec }));
      const active = saved.find((s) => s.active)?.id ?? saved[0]?.id;
      const { queue, queues, restoreQueues } = usePlayer.getState();
      // At launch, not over something the user has already started.
      if (active && (replace || (queue.order.length === 0 && queues.length === 1))) restoreQueues(slots, active);
      ready = true;
    } catch {
      // Left as they are on disk.
    }
  };

  const offPlayer = usePlayer.subscribe((state, before) => {
    if (!ready) return;
    if (state.queue !== before.queue || state.queues !== before.queues || state.activeQueue !== before.activeQueue) {
      clearTimeout(pending);
      pending = setTimeout(save, SAVE_AFTER_MS);
    } else if (state.status === "paused" && before.status !== "paused") savePosition();
  });
  const offProgress = useProgress.subscribe(() => {
    if (ready && usePlayer.getState().status === "playing" && Date.now() - positionAt >= POSITION_EVERY_MS)
      savePosition();
  });
  const onHidden = () => {
    if (!ready) return;
    if (pending) save();
    else savePosition();
  };
  const onRestored = () => void load(true);
  /** Whether writing is to start again if the restore under way fails. */
  let wasReady = false;
  // Written now, ahead of the restore; nothing more until it is in.
  const onRestoring = () => {
    wasReady = ready;
    if (pending) save();
    ready = false;
  };
  const onRestoreFailed = () => {
    ready = wasReady;
  };
  window.addEventListener(RESTORING, onRestoring);
  window.addEventListener(RESTORE_FAILED, onRestoreFailed);
  window.addEventListener("pagehide", onHidden);
  window.addEventListener(RESTORED, onRestored);
  void load(false);

  return () => {
    if (pending) save();
    gone = true;
    offPlayer();
    offProgress();
    window.removeEventListener("pagehide", onHidden);
    window.removeEventListener(RESTORED, onRestored);
    window.removeEventListener(RESTORING, onRestoring);
    window.removeEventListener(RESTORE_FAILED, onRestoreFailed);
  };
}

export function useQueueStorage() {
  useEffect(connect, []);
}
