import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate, useParams } from "react-router";
import EditIcon from "../assets/icons/edit.svg?react";
import FilterIcon from "../assets/icons/filter.svg?react";
import { CollectionHeader } from "../components/CollectionHeader";
import { ExportMenu } from "../components/ExportMenu";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { RuleEditor } from "../components/RuleEditor";
import { PlayButtons, TrackList } from "../components/TrackList";
import { caps, Confirm, secondaryButton } from "../components/ui";
import { toApiError } from "../lib/api";
import { dataApi } from "../lib/data";
import { lengthOf } from "../lib/length";
import { useLibraryMutation } from "../lib/queries";
import { useHistoryQuery } from "../lib/useHistory";

const LIST = "/library/rules";

export default function RulePlaylist() {
  const id = useParams().id!;
  return id === "new" ? <New /> : <Page key={id} id={id} />;
}

function New() {
  const navigate = useNavigate();
  return <RuleEditor done={(id) => void navigate(`${LIST}/${id}`, { replace: true })} cancel={() => void navigate(LIST)} />;
}

function Page({ id }: { id: string }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { data, error, refetch } = useHistoryQuery(["rules", id], () => dataApi.rulePage(id));
  const [editing, setEditing] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const remove = useLibraryMutation(dataApi.deleteRules, () => void navigate(LIST));
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  const { playlist, tracks } = data;
  const close = () => setEditing(false);
  if (editing) return <RuleEditor initial={playlist} done={close} cancel={close} />;
  return (
    <>
      <CollectionHeader
        kind="playlist"
        title={playlist.name}
        cover={tracks[0]?.thumbnailUrl}
        art={() => (
          <span aria-hidden className="flex items-center justify-center rounded-surface bg-accent text-accent-on">
            <FilterIcon className="size-[36%]" />
          </span>
        )}
        over={t("collection.rules")}
        meta={<span className={caps}>{lengthOf(tracks, t)}</span>}
      >
        <PlayButtons tracks={tracks} />
        <button type="button" className={secondaryButton} onClick={() => setEditing(true)}>
          <EditIcon aria-hidden className="size-[18px]" />
          {t("rules.edit")}
        </button>
        <button type="button" className={secondaryButton} onClick={() => setDeleting(true)}>
          {t("library.delete")}
        </button>
        <ExportMenu icon="ring" name={playlist.name} tracks={tracks} />
      </CollectionHeader>
      {tracks.length === 0 ? <Empty text={t("rules.none")} /> : <TrackList tracks={tracks} />}
      <Confirm
        open={deleting}
        title={t("rules.deleteTitle", { name: playlist.name })}
        body={t("library.deleteBody")}
        action={t("library.delete")}
        onClose={() => setDeleting(false)}
        onConfirm={() => remove.mutate(id)}
      />
    </>
  );
}
