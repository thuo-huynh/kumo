/** Who made a Track, as its label told YouTube. */
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { api, toApiError, type Track } from "../lib/api";
import { useUi } from "../stores/ui";
import { ErrorState, Skeleton } from "./PageState";
import { caps, Modal } from "./ui";

function Details({ track }: { track: Track }) {
  const { t } = useTranslation();
  const credits = useQuery({ queryKey: ["credits", track.videoId], queryFn: () => api.credits(track.videoId) });
  if (credits.isPending) return <Skeleton />;
  if (credits.error) return <ErrorState error={toApiError(credits.error)} retry={() => void credits.refetch()} />;
  const data = credits.data;
  if (!data) return <p className="text-fg-secondary">{t("credits.none")}</p>;
  // A role with several people is one line.
  const roles = new Map<string, string[]>();
  for (const { role, name } of data.people) roles.set(role, [...(roles.get(role) ?? []), name]);
  const rows = [
    ...[...roles].map(([role, names]) => [role, names.join(", ")]),
    [t("creditsPage.label"), data.label],
    [t("creditsPage.released"), data.released],
  ].filter(([, value]) => value);
  return (
    <div className="select-text">
      <dl>
        {rows.map(([name, value]) => (
          <div key={name} className="flex items-baseline gap-4 border-b border-hairline-subtle py-3">
            <dt className={`w-[36%] shrink-0 ${caps}`}>{name}</dt>
            <dd className="min-w-0 flex-1 font-semibold wrap-anywhere">{value}</dd>
          </div>
        ))}
      </dl>
      {data.copyright && <p className="mt-4 text-[13px] text-fg-secondary">{data.copyright}</p>}
      <p className={`mt-4 ${caps}`}>{t("creditsPage.source")}</p>
    </div>
  );
}

export function CreditsDialog() {
  const { t } = useTranslation();
  const track = useUi((s) => s.creditsTrack);
  return (
    <Modal open={!!track} onClose={() => useUi.setState({ creditsTrack: null })} title={t("creditsPage.title")} about={track && [track.title, track.artists.join(", ")].filter(Boolean).join(" · ")}>
      {track && <Details track={track} />}
    </Modal>
  );
}
