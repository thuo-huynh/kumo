import { AlertDialog } from "radix-ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate, useParams } from "react-router";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { RuleDialog } from "../components/RuleEditor";
import { PlayButtons, TrackList } from "../components/TrackList";
import { dialogContent, dialogOverlay, PageTitle, primaryButton, secondaryButton } from "../components/ui";
import { toApiError } from "../lib/api";
import { dataApi } from "../lib/data";
import { useLibraryMutation } from "../lib/queries";
import { useHistoryQuery } from "../lib/useHistory";

export default function RulePlaylist() {
  const { t } = useTranslation();
  const id = useParams().id!;
  const navigate = useNavigate();
  const { data, error, refetch } = useHistoryQuery(["rules", id], () => dataApi.rulePage(id));
  const [editing, setEditing] = useState(false);
  const remove = useLibraryMutation(dataApi.deleteRules, () => void navigate("/library?tab=rules"));
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  const { playlist, tracks } = data;
  return (
    <>
      <PageTitle>{playlist.name}</PageTitle>
      <p className="mt-1 text-fg-secondary">{t("track.count", { count: tracks.length })}</p>
      <div className="my-4 flex flex-wrap gap-2">
        <PlayButtons tracks={tracks} />
        <button type="button" className={secondaryButton} onClick={() => setEditing(true)}>
          {t("rules.edit")}
        </button>
        <AlertDialog.Root>
          <AlertDialog.Trigger className={secondaryButton}>{t("library.delete")}</AlertDialog.Trigger>
          <AlertDialog.Portal>
            <AlertDialog.Overlay className={dialogOverlay} />
            <AlertDialog.Content className={dialogContent}>
              <AlertDialog.Title className="font-display text-[18px] font-bold">
                {t("rules.deleteTitle", { name: playlist.name })}
              </AlertDialog.Title>
              <AlertDialog.Description className="mt-2 text-fg-secondary">{t("library.deleteBody")}</AlertDialog.Description>
              <div className="mt-4 flex justify-end gap-2">
                <AlertDialog.Cancel className={secondaryButton}>{t("library.cancel")}</AlertDialog.Cancel>
                <AlertDialog.Action className={primaryButton} onClick={() => remove.mutate(id)}>
                  {t("library.delete")}
                </AlertDialog.Action>
              </div>
            </AlertDialog.Content>
          </AlertDialog.Portal>
        </AlertDialog.Root>
      </div>
      {tracks.length === 0 ? <Empty text={t("rules.none")} /> : <TrackList tracks={tracks} />}
      <RuleDialog key={JSON.stringify(playlist)} open={editing} onClose={() => setEditing(false)} initial={playlist} />
    </>
  );
}
