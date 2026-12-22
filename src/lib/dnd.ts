import { useState, type DragEvent } from "react";
import type { Track } from "./api";

const TYPE = "application/x-kumo-track";

export const dragTrack = (track: Track) => ({
  draggable: true,
  onDragStart: (e: DragEvent) => {
    e.dataTransfer.setData(TYPE, JSON.stringify(track));
    e.dataTransfer.effectAllowed = "copy";
  },
});

/** Props for a drop target; `over` is true while a Track hovers it. */
export function useTrackDrop(onTrack: (track: Track) => void) {
  const [over, setOver] = useState(false);
  return {
    over,
    drop: {
      onDragOver: (e: DragEvent) => {
        if (!e.dataTransfer.types.includes(TYPE)) return;
        e.preventDefault();
        setOver(true);
      },
      onDragLeave: () => setOver(false),
      onDrop: (e: DragEvent) => {
        setOver(false);
        const data = e.dataTransfer.getData(TYPE);
        if (!data) return;
        e.preventDefault();
        onTrack(JSON.parse(data) as Track);
      },
    },
  };
}
