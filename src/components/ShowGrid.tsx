import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import { toApiError } from "../lib/api";
import { showsApi, type FoundShow, type Show } from "../lib/shows";
import { toast } from "../stores/ui";
import { Cover } from "./Cover";

/** Opens a Show by its feed or page: it is read, and then has a page of its own. */
export function useOpenShow() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const client = useQueryClient();
  const [opening, setOpening] = useState<string | null>(null);
  const open = async (show: Pick<FoundShow, "kind" | "source">) => {
    setOpening(show.source);
    try {
      const id = await showsApi.open(show.kind, show.source);
      await client.invalidateQueries({ queryKey: ["shows", "show", id] });
      navigate(`/album/${id}`);
    } catch (error) {
      toast(t(`error.${toApiError(error).code}`), "error");
      setOpening(null);
    }
  };
  return { open, opening };
}

/** Shows as cards; those kept here open at once, the others are read first. */
export function ShowGrid({ shows }: { shows: (FoundShow | Show)[] }) {
  const navigate = useNavigate();
  const { open, opening } = useOpenShow();
  return (
    <div className="mt-3 flex flex-wrap gap-4">
      {shows.map((show) => (
        <button
          key={show.source}
          type="button"
          disabled={opening !== null}
          aria-busy={opening === show.source}
          className={`block w-40 text-left ${opening === show.source ? "animate-pulse motion-reduce:animate-none" : ""}`}
          onClick={() => ("id" in show ? navigate(`/album/${show.id}`) : void open(show))}
        >
          <Cover url={show.coverUrl ?? undefined} size={160} alt="" />
          <span className="mt-2 block truncate font-semibold">{show.title}</span>
          <span className="block truncate text-[13px] text-fg-secondary">{show.author}</span>
        </button>
      ))}
    </div>
  );
}
