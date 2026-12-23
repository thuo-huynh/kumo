import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useParams } from "react-router";
import CheckIcon from "../assets/icons/check.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import PlusIcon from "../assets/icons/plus.svg?react";
import { CollectionHeader } from "../components/CollectionHeader";
import { KeepButton } from "../components/Downloads";
import { ErrorState, Skeleton } from "../components/PageState";
import { Notes, PartList } from "../components/Spoken";
import { primaryButton, secondaryButton } from "../components/ui";
import { toApiError } from "../lib/api";
import { nextPart, showsApi, useHeard, type ShowPage } from "../lib/shows";
import { usePlayer } from "../player/store";
import { toast } from "../stores/ui";

function Page({ page }: { page: ShowPage }) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const { show, about, parts } = page;
  const book = show.kind === "book";
  const heard = useHeard();
  const [busy, setBusy] = useState(false);
  const key = ["shows", "show", show.id];
  const run = async (action: () => Promise<unknown>) => {
    setBusy(true);
    try {
      await action();
      await client.invalidateQueries({ queryKey: ["shows", "shelf"] });
    } catch (error) {
      toast(t(`error.${toApiError(error).code}`), "error");
    }
    setBusy(false);
  };
  const save = () =>
    run(async () => {
      await showsApi.save(show.id, !show.saved);
      client.setQueryData(key, { ...page, show: { ...show, saved: !show.saved } });
    });
  const refresh = () => run(async () => client.setQueryData(key, await showsApi.show(show.id, true)));
  const tracks = parts.map((p) => p.track);
  const next = book ? nextPart(parts, heard) : 0;
  const begun = parts.some((p) => heard[p.track.videoId]);
  const saved = book ? "shows.keptBook" : "shows.subscribed";
  return (
    <>
      <CollectionHeader
        kind="album"
        title={show.title}
        cover={show.coverUrl ?? undefined}
        meta={[show.author, t("shows.parts", { count: parts.length })].filter(Boolean).join(" · ")}
      >
        <button
          type="button"
          className={primaryButton}
          disabled={!parts.length}
          onClick={() => usePlayer.getState().playQueue(book ? tracks : tracks.slice(0, 1), next)}
        >
          <PlayIcon className="size-3.5" />
          {t(!book ? "shows.playLatest" : begun ? "shows.resume" : "shows.start")}
        </button>
        <button
          type="button"
          aria-pressed={show.saved}
          className={secondaryButton}
          disabled={busy}
          onClick={() => void save()}
        >
          {show.saved ? <CheckIcon className="size-3.5" /> : <PlusIcon className="size-3.5" />}
          {t(show.saved ? saved : book ? "shows.keepBook" : "shows.subscribe")}
        </button>
        {/* All of a podcast would be hundreds of hours; its episodes are downloaded one by one. */}
        {book && <KeepButton owner={`album:${show.id}`} name={show.title} tracks={tracks} />}
        {!book && (
          <button type="button" className={secondaryButton} disabled={busy} onClick={() => void refresh()}>
            {t("shows.refresh")}
          </button>
        )}
      </CollectionHeader>
      <div className="max-h-40 max-w-3xl overflow-y-auto" tabIndex={0} role="group" aria-label={t("shows.notes")}>
        <Notes lines={about} />
      </div>
      <PartList parts={parts} onward={book} />
    </>
  );
}

export default function Show() {
  const id = useParams().browseId!;
  const client = useQueryClient();
  const { data, error, refetch } = useQuery({
    queryKey: ["shows", "show", id],
    queryFn: () => showsApi.show(id),
    staleTime: Infinity,
    retry: false,
  });
  // What is kept is shown at once; a feed that is followed was refreshed in the background.
  useEffect(() => () => void client.invalidateQueries({ queryKey: ["shows", "show", id] }), [client, id]);
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  return data ? <Page key={id} page={data} /> : <Skeleton />;
}
