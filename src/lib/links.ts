export type Link = { kind: "track" | "album" | "artist" | "playlist"; id: string };

const ID = /^[\w-]+$/;

/** What a YouTube or YouTube Music link points at, or null. */
export function parseLink(text: string): Link | null {
  let url: URL;
  try {
    url = new URL(text.trim());
  } catch {
    return null;
  }
  const host = url.hostname.replace(/^(www|music|m)\./, "");
  if (url.protocol !== "https:" || (host !== "youtube.com" && host !== "youtu.be")) return null;
  const [first, second] = url.pathname.split("/").filter(Boolean);
  const found = (kind: Link["kind"], id: string | null | undefined): Link | null =>
    id && ID.test(id) ? { kind, id } : null;
  if (host === "youtu.be") return found("track", first);
  if (first === "watch") return found("track", url.searchParams.get("v"));
  if (first === "shorts") return found("track", second);
  if (first === "playlist") return found("playlist", url.searchParams.get("list"));
  if (first === "channel") return found("artist", second);
  if (first === "browse" && second?.startsWith("MPRE")) return found("album", second);
  if (first === "browse" && second?.startsWith("UC")) return found("artist", second);
  if (first === "browse" && second?.startsWith("VL")) return found("playlist", second.slice(2));
  return null;
}
