/** Where a Track comes from, told by its id (ADR-0019). Mirrors `src-tauri/src/origin.rs`. */
export type Origin = "youtube" | "local" | "podcast" | "audiobook" | "radio" | "heard";

const PREFIXES: Record<string, Origin> = {
  local: "local",
  pod: "podcast",
  book: "audiobook",
  radio: "radio",
  heard: "heard",
};

export function originOf(id: string): Origin {
  const colon = id.indexOf(":");
  return (colon > 0 && PREFIXES[id.slice(0, colon)]) || "youtube";
}

/** Songs, as against spoken words and radio stations. */
export const isMusic = (id: string) => ["youtube", "local", "heard"].includes(originOf(id));

/** Only these ids may be sent to YouTube, or to a service that speaks in YouTube ids. */
export const isYoutube = (id: string) => originOf(id) === "youtube";
