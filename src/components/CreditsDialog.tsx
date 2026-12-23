/** Who made a Track, as its label told YouTube. */
import { useQuery } from "@tanstack/react-query";
import { Dialog } from "radix-ui";
import { useTranslation } from "react-i18next";
import { api, toApiError, type Track } from "../lib/api";
import { useUi } from "../stores/ui";
import { Empty, ErrorState, Skeleton } from "./PageState";
import { dialogContent, dialogOverlay } from "./ui";

function Details({ track }: { track: Track }) {
  const { t } = useTranslation();
  const credits = useQuery({ queryKey: ["credits", track.videoId], queryFn: () => api.credits(track.videoId) });
  if (credits.isPending) return <Skeleton />;
  if (credits.error)
    return <ErrorState error={toApiError(credits.error)} retry={() => void credits.refetch()} />;
  const data = credits.data;
  if (!data) return <Empty text={t("credits.none")} />;
  return (
    <div className="mt-3 max-h-96 overflow-y-auto select-text">
      <dl>
        {data.people.map((person, i) => (
          <div key={i} className="mb-2">
            <dt className="text-[13px] text-fg-secondary">{person.role}</dt>
            <dd>{person.name}</dd>
          </div>
        ))}
      </dl>
      <p className="mt-3 text-[13px] text-fg-secondary">
        {[data.label, data.released, data.copyright].filter(Boolean).join(" · ")}
      </p>
    </div>
  );
}

export function CreditsDialog() {
  const { t } = useTranslation();
  const track = useUi((s) => s.creditsTrack);
  return (
    <Dialog.Root open={!!track} onOpenChange={(open) => !open && useUi.setState({ creditsTrack: null })}>
      <Dialog.Portal>
        <Dialog.Overlay className={dialogOverlay} />
        <Dialog.Content className={dialogContent} aria-describedby={undefined}>
          <Dialog.Title className="font-display text-[18px] font-bold">
            {t("credits.title", { title: track?.title })}
          </Dialog.Title>
          {track && <Details track={track} />}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
