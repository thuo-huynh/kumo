/** The Queues the user keeps. Only the active one is played; the rest keep their place. */
import * as q from "../lib/queue";

export const MAX_QUEUES = 10;

export interface QueueSlot {
  id: string;
  /** Given by the user; numbered until then. */
  name?: string;
  queue: q.QueueState;
  /** Where its current Track stopped. */
  positionSec: number;
}

export interface Queues {
  queues: QueueSlot[];
  /** Its entry in `queues` is stale: the live Queue and position are the Player's. */
  activeQueue: string;
}

export const newSlot = (): QueueSlot => ({ id: crypto.randomUUID(), queue: q.emptyQueue(), positionSec: 0 });

export function singleQueue(): Queues {
  const slot = newSlot();
  return { queues: [slot], activeQueue: slot.id };
}

/** Every Queue as it is now. */
export function snapshot({ queues, activeQueue }: Queues, live: q.QueueState, positionSec: number): QueueSlot[] {
  return queues.map((slot) => (slot.id === activeQueue ? { ...slot, queue: live, positionSec } : slot));
}
