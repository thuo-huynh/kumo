import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { Link, useNavigate } from "react-router";
import PlayIcon from "../assets/icons/play.svg?react";
import SlidersIcon from "../assets/icons/sliders.svg?react";
import { CardRow, ListCard, playFrom, Shelf } from "../components/Card";
import { Cover } from "../components/Cover";
import { Empty, ErrorState, Skeleton, StaleNotice } from "../components/PageState";
import { PlayingMark } from "../components/TrackList";
import { formatTime } from "../lib/formatTime";
import { trackContext } from "../components/TrackMenu";
import { collect, Releases } from "../components/Upcoming";
import { moreLink, SectionTitle, smallButton, Tip } from "../components/ui";
import { api, type Track } from "../lib/api";
import { dataApi, type SmartList } from "../lib/data";
import { isHidden } from "../lib/home";
import { askSpotifyStatus } from "../lib/homeSource";
import { lengthOf } from "../lib/length";
import { useFollowedArtists, useLibraryMutation } from "../lib/queries";
import { currentTrack } from "../lib/queue";
import { useHeard } from "../lib/shows";
import { Greeting, HeroCard, NowHero, Shortcuts } from "../components/HomeTop";
import { useNowTrack } from "../lib/useNowTrack";
import { ListArt } from "../components/ListArt";
import { useHome, type Section } from "../lib/useHome";
import { useListTitle } from "../lib/useSmartLists";
import { usePlayer } from "../player/store";
import { updateSettings } from "../stores/settings";
import { toast } from "../stores/ui";

function Customize() {
  const { t } = useTranslation();
  return (
    <Tip label={t("home.customize")}>
      <Link
        to="/home"
        aria-label={t("home.customize")}
        className="flex size-[42px] shrink-0 items-center justify-center rounded-full border border-hairline-control hover:bg-overlay-hover"
      >
        <SlidersIcon className="size-[18px]" />
      </Link>
    </Tip>
  );
}

/** The Smart list for this time of the day. */
function Daylist({ list }: { list: SmartList }) {
  const { t, i18n } = useTranslation();
  const name = useListTitle();
  const navigate = useNavigate();
  const cover = list.tracks[0]?.thumbnailUrl;
  const weekday = new Date().toLocaleDateString(i18n.language, { weekday: "long" }).replace(/^Thứ/, "thứ");
  const save = useLibraryMutation(
    (title: string) => dataApi.saveSmartList(title, list.tracks),
    (_, title) => toast(t("smartLists.saved", { name: title })),
  );
  const title = t(`homePage.${list.part ?? "morning"}`, { weekday });
  return (
    <HeroCard
      name={t("homePage.daylist")}
      label={name(list.id, list.part)}
      title={title}
      sub={lengthOf(list.tracks, t)}
      url={cover}
      art={<ListArt tracks={list.tracks} />}
      onPlay={() => usePlayer.getState().playQueue(list.tracks, 0, { shuffle: false })}
      onOpen={() => void navigate("/smart-lists/daylist")}
      openLabel={t("homePage.whole")}
    >
      <button
        type="button"
        className={smallButton}
        disabled={save.isPending}
        onClick={() => save.mutate(`${name(list.id, list.part)} · ${new Date().toLocaleDateString(i18n.language)}`)}
      >
        {t("homePage.save")}
      </button>
    </HeroCard>
  );
}

const QUICK = 9;

function Quick({ name, tracks }: { name: string; tracks: Track[] }) {
  const { t } = useTranslation();
  const playingId = usePlayer((s) => currentTrack(s.queue)?.videoId);
  return (
    <section aria-label={name}>
      <SectionTitle
        more={
          <button type="button" className={moreLink} onClick={() => usePlayer.getState().playQueue(tracks, 0, { shuffle: false })}>
            {t("homePage.playAll")}
          </button>
        }
      >
        {name}
      </SectionTitle>
      <ul className="-mx-2 grid auto-cols-[minmax(0,1fr)] grid-flow-col grid-rows-3 gap-x-6 max-[1199px]:[&>li:nth-child(n+7)]:hidden">
        {tracks.slice(0, QUICK).map((track, i) => (
          <li key={track.videoId} {...trackContext(track)}>
            <button
              type="button"
              className="group flex h-14 w-full items-center gap-3.5 rounded-surface px-2 text-left hover:bg-overlay-hover"
              onClick={() => playFrom(track, tracks)}
            >
              <span className="w-6 shrink-0 font-mono text-[12px] text-fg-secondary">
                {track.videoId === playingId ? (
                  <PlayingMark />
                ) : (
                  <>
                    <span className="group-hover:hidden">{String(i + 1).padStart(2, "0")}</span>
                    <PlayIcon className="hidden size-4 text-fg-primary group-hover:block" />
                  </>
                )}
              </span>
              <Cover url={track.thumbnailUrl} size={40} alt="" />
              <span className="min-w-0 flex-1">
                <span className={`block truncate leading-[1.35] font-semibold ${track.videoId === playingId ? "text-accent" : ""}`}>{track.title}</span>
                <span className="block truncate text-[13px] leading-[1.35] text-fg-secondary">{track.artists.join(", ")}</span>
              </span>
              {!!track.durationSec && <span className="font-mono text-[12px] text-fg-secondary">{formatTime(track.durationSec)}</span>}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** An episode or a chapter to go on with. */
function GoingCard({ track }: { track: Track }) {
  const { t } = useTranslation();
  const heard = useHeard((s) => s[track.videoId]);
  const left = track.durationSec && heard ? t("shows.left", { time: formatTime(Math.max(track.durationSec - heard.positionSec, 0)) }) : track.artists.join(", ");
  return (
    <button
      type="button"
      aria-label={t("track.play", { title: track.title })}
      className="flex h-16 w-full items-center gap-4 overflow-hidden rounded-surface border border-hairline-control pr-4 text-left hover:bg-overlay-hover"
      onClick={() => usePlayer.getState().playQueue([track])}
    >
      <Cover url={track.thumbnailUrl} size={62} alt="" className="!rounded-none" />
      <span className="min-w-0">
        <span className="block truncate font-semibold">{track.title}</span>
        <span className="block truncate text-[13px] text-fg-secondary">{left}</span>
      </span>
    </button>
  );
}

/** The Smart lists, but for the one of this hour, which has a card of its own. */
function Lists({ name, lists }: { name: string; lists: SmartList[] }) {
  const { t } = useTranslation();
  const title = useListTitle();
  return (
    <CardRow title={name} count={lists.length} more={<SeeAll to="/smart-lists" name={name} />}>
      {lists.map((list) => (
        <ListCard
          key={list.id}
          to={`/smart-lists/${list.id}`}
          title={title(list.id, list.part)}
          sub={lengthOf(list.tracks, t)}
          art={<ListArt tracks={list.tracks} />}
          onPlay={() => usePlayer.getState().playQueue(list.tracks, 0)}
        />
      ))}
    </CardRow>
  );
}

function SeeAll({ to, name }: { to: string; name: string }) {
  const { t } = useTranslation();
  return (
    <Link to={to} className={moreLink} aria-label={t("searchPage.allOf", { name })}>
      {t("artist.showAll")}
    </Link>
  );
}

/** Only drawn once it was turned on, so no name leaves before that. */
function Coming({ name }: { name: string }) {
  const { t } = useTranslation();
  const names = (useFollowedArtists().data ?? []).map((a) => a.name);
  const { data } = useQuery({
    queryKey: ["upcoming", names],
    queryFn: () => collect(names, api.upcoming),
    enabled: names.length > 0,
    staleTime: Infinity,
  });
  return (
    <section aria-label={name}>
      <SectionTitle>{name}</SectionTitle>
      {!data ? (
        <p className="text-fg-secondary">{t("upcoming.checking")}</p>
      ) : data.releases.length ? (
        <Releases releases={data.releases.slice(0, 6)} />
      ) : (
        <p className="text-fg-secondary">{t(data.failed ? "homePage.failed" : "upcoming.none")}</p>
      )}
    </section>
  );
}

function Part({ section }: { section: Section }) {
  switch (section.kind) {
    case "daylist":
      return <Daylist list={section.list} />;
    case "shortcuts":
      return <Shortcuts name={section.name} items={section.items} />;
    case "quick":
      return <Quick name={section.name} tracks={section.tracks} />;
    case "continue":
      return (
        <section aria-label={section.name}>
          <SectionTitle>{section.name}</SectionTitle>
          <div className="grid grid-cols-[repeat(auto-fit,minmax(220px,1fr))] gap-3.5">
            {section.items.map((going) => (
              <GoingCard key={going.track.videoId} track={going.track} />
            ))}
          </div>
        </section>
      );
    case "lists":
      return <Lists name={section.name} lists={section.lists} />;
    case "upcoming":
      return <Coming name={section.name} />;
    case "shelf":
      return <Shelf title={section.name} items={section.items} more={section.more && <SeeAll to={section.more} name={section.name} />} />;
  }
}

export default function Home() {
  const { t } = useTranslation();
  const { sections, layout, catalog, source } = useHome();
  const track = useNowTrack();
  const shown = sections.filter((s) => !isHidden(s.key, layout));
  const client = useQueryClient();
  // The menu in the title bar says so at once, and Home goes to YouTube Music.
  const refused = source === "spotify" && catalog.failed === "signed_out";
  useEffect(() => {
    if (refused) askSpotifyStatus(client);
  }, [client, refused]);
  return (
    <>
      <Greeting>{sections.length > 0 && <Customize />}</Greeting>
      {track && <NowHero track={track} />}
      {catalog.stale && <StaleNotice />}
      {catalog.data?.length === 0 && !sections.length && <Empty text={t("home.empty")} />}
      {shown.map((section, i) => (
        <Part key={`${section.key} ${i}`} section={section} />
      ))}
      {catalog.loading && <Skeleton cards />}
      {catalog.error && (
        <ErrorState error={catalog.error} retry={catalog.retry}>
          {source === "spotify" && (
            <button type="button" className={smallButton} onClick={() => void updateSettings({ homeSource: "youtube" })}>
              {t("homeSource.useYoutube")}
            </button>
          )}
        </ErrorState>
      )}
    </>
  );
}
