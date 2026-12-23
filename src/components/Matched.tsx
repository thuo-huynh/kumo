/** An Album or Artist of a Spotify library: its page is the Catalog's, looked for when opened. */
import { useQuery } from "@tanstack/react-query";
import { Navigate } from "react-router";
import { api, toApiError } from "../lib/api";
import { ErrorState, Skeleton } from "./PageState";

export function Matched({ id, to }: { id: string; to: "album" | "artist" }) {
  const { data, error, refetch } = useQuery({
    queryKey: ["spotify", "find", id],
    queryFn: () => api.spotifyFind(id),
    retry: false,
  });
  if (data) return <Navigate replace to={`/${to}/${data.videoId}`} />;
  return error ? <ErrorState error={toApiError(error)} retry={() => void refetch()} /> : <Skeleton />;
}
