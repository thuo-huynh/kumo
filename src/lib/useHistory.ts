/** Views worked out from the listening history. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { dataApi, HISTORY_CHANGED } from "./data";

/** Loads the views again whenever a listen is written or deleted. */
export function useHistoryChanges() {
  const client = useQueryClient();
  useEffect(() => {
    const changed = () => void client.invalidateQueries({ queryKey: ["library", "history"] });
    window.addEventListener(HISTORY_CHANGED, changed);
    return () => window.removeEventListener(HISTORY_CHANGED, changed);
  }, [client]);
}

/** Loads again when the page opens too. */
export function useHistoryQuery<T>(key: readonly unknown[], queryFn: () => Promise<T>) {
  useHistoryChanges();
  // Under "library", so Like and playlist writes refresh these too.
  return useQuery({ queryKey: ["library", "history", ...key], queryFn, refetchOnMount: "always" });
}

export const useStats = (from: number | null, to: number | null) =>
  useHistoryQuery(["stats", from, to], () => dataApi.stats(from, to));
