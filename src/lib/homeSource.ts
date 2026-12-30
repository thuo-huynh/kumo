/** Where the suggestions of Home come from (ADR-0035), and how the Spotify account is doing. */
import { useQuery, useQueryClient, type QueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { updateSettings, useSettings } from "../stores/settings";
import { api, type SpotifyStatus } from "./api";

export type HomeSource = "youtube" | "spotify";

const KEY = ["spotify"];

/** Pages made for an account go with it. */
function forgetPages(client: QueryClient) {
  const ofSpotify = ({ queryKey: [kind, key] }: { queryKey: readonly unknown[] }) =>
    (kind === "catalog" || kind === "cached") && typeof key === "string" && key.includes(":spotify:");
  client.removeQueries({ predicate: ofSpotify });
}

export function setSpotifyStatus(client: QueryClient, status: SpotifyStatus) {
  client.setQueryData(KEY, status);
}

/** Asks again at once, as after Spotify refused the session. */
export const askSpotifyStatus = (client: QueryClient) => void client.invalidateQueries({ queryKey: KEY, exact: true });

/** Null where the answer has nothing to say. */
export function useSpotifyStatus(): SpotifyStatus | null | undefined {
  const client = useQueryClient();
  const { data } = useQuery({
    queryKey: KEY,
    queryFn: () => api.spotifyStatus().then((status) => status ?? null, () => null),
    staleTime: 0,
    refetchInterval: ({ state }) => (state.data?.sync.running ? 2000 : 30_000),
  });
  const out = data?.signedIn === false;
  useEffect(() => {
    if (!out) return;
    forgetPages(client);
    // The next account can be from elsewhere.
    if (useSettings.getState().spotifyCountry) void updateSettings({ spotifyCountry: "" });
  }, [client, out]);
  return data;
}

/** The source in use. Not known for the moment it takes to ask whether Spotify is signed in to. */
export function useHomeSource(): HomeSource | undefined {
  const wanted = useSettings((s) => s.homeSource);
  const status = useSpotifyStatus();
  if (wanted === "youtube") return "youtube";
  if (status === undefined) return undefined;
  return status?.signedIn ? "spotify" : "youtube";
}
