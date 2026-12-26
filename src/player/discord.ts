import { api, type DiscordActivity } from "../lib/api";
import { currentTrack } from "../lib/queue";
import { useSettings } from "../stores/settings";
import { useJam } from "./jamState";
import type { createPlayer } from "./store";

type Player = ReturnType<typeof createPlayer>;

/** A start that moved less than this is the same play, not a seek. */
const DRIFT_MS = 3000;

/** Keeps the Discord status on what is playing; pausing takes it down. */
export function connectDiscord(
  { usePlayer, useProgress }: Player,
  enabled = () => useSettings.getState().discordPresence,
  send: (activity: DiscordActivity | null) => Promise<void> = api.discordUpdate,
  now: () => number = Date.now,
) {
  let shown: { key: string; startedAt: number } | null = null;

  const update = () => {
    const { status, queue } = usePlayer.getState();
    const track = currentTrack(queue);
    if (!enabled() || !track || status !== "playing") {
      if (shown) void send(null).catch(() => {});
      shown = null;
      return;
    }
    const startedAt = now() - Math.round(useProgress.getState().positionSec * 1000);
    const { language, discordJam } = useSettings.getState();
    const { role, invite, guests } = useJam.getState();
    const jam = discordJam && role === "host" && invite ? { code: invite.code, people: guests.length + 1 } : undefined;
    const key = [track.videoId, language, jam?.code, jam?.people].join(" ");
    if (shown?.key === key && Math.abs(shown.startedAt - startedAt) < DRIFT_MS) return;
    shown = { key, startedAt };
    void send({
      videoId: track.videoId,
      title: track.title,
      artists: track.artists.join(", "),
      album: track.album?.title,
      coverUrl: track.thumbnailUrl,
      startedAt,
      durationSec: track.durationSec,
      jam,
    }).catch(() => {});
  };
  usePlayer.subscribe(update);
  useProgress.subscribe(update);
  useSettings.subscribe(update);
  useJam.subscribe(update);
}
