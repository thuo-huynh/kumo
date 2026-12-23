import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import MoreIcon from "../assets/icons/more.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import SlidersIcon from "../assets/icons/sliders.svg?react";
import { playFrom, Shelf } from "../components/Card";
import { Cover } from "../components/Cover";
import { Empty, ErrorState, Skeleton, StaleNotice } from "../components/PageState";
import { PlayButtons, PlayingMark } from "../components/TrackList";
import { formatTime } from "../lib/formatTime";
import { trackContext } from "../components/TrackMenu";
import { collect, Releases } from "../components/Upcoming";
import { caps, moreLink, PageTitle, secondaryButton, SectionTitle, Tip } from "../components/ui";
import { api, type Track } from "../lib/api";
import { dataApi, type SmartList } from "../lib/data";
import { isHidden } from "../lib/home";
import { lengthOf } from "../lib/length";
import { useFollowedArtists, useLibraryMutation } from "../lib/queries";
import { currentTrack } from "../lib/queue";
import { useHeard } from "../lib/shows";
import { NowHero, partOfDay, Shortcuts } from "../components/HomeTop";
import { useNowTrack } from "../lib/useNowTrack";
import { Backdrop } from "../components/CollectionHeader";
import { useHome, type Going, type Section } from "../lib/useHome";
import { useListTitle } from "../lib/useSmartLists";
import { usePlayer } from "../player/store";
import { toast } from "../stores/ui";

function Customize() {
  const { t } = useTranslation();
  return (
    <Tip label={t("home.customize")}>
      <Link
        to="/home"
        aria-label={t("home.customize")}
        className="flex size-[50px] shrink-0 items-center justify-center rounded-full border border-hairline-control hover:bg-overlay-hover"
      >
        <SlidersIcon className="size-[18px]" />
      </Link>
    </Tip>
  );
}

/** The Smart list for this time of the day opens the page. */
function Daylist({ list }: { list: SmartList }) {
  const { t, i18n } = useTranslation();
  const name = useListTitle();
  const cover = list.tracks[0]?.thumbnailUrl;
  const weekday = new Date().toLocaleDateString(i18n.language, { weekday: "long" }).replace(/^Thứ/, "thứ");
  const save = useLibraryMutation(
    (title: string) => dataApi.saveSmartList(title, list.tracks),
    (_, title) => toast(t("smartLists.saved", { name: title })),
  );
  return (
    <section aria-label={t("homePage.daylist")} className="relative flex min-h-[270px] flex-col justify-end">
      <Backdrop url={cover} />
      <h1 className="max-w-[60%] font-display text-[clamp(44px,6.4vw,92px)] leading-[1.02] font-extrabold tracking-[-0.055em] text-balance">
        {t(`homePage.${list.part ?? "morning"}`, { weekday })}
      </h1>
      <p className={`mt-4 ${caps}`}>
        {name(list.id, list.part)} · {lengthOf(list.tracks, t)}
      </p>
      <div className="on-picture mt-5 flex flex-wrap items-center gap-3">
        <PlayButtons tracks={list.tracks} />
        <button
          type="button"
          className={secondaryButton}
          disabled={save.isPending}
          onClick={() => save.mutate(`${name(list.id, list.part)} · ${new Date().toLocaleDateString(i18n.language)}`)}
        >
          {t("homePage.save")}
        </button>
        <Tip label={t("homePage.whole")}>
          <Link
            to="/smart-lists/daylist"
            aria-label={t("homePage.whole")}
            className="flex size-[50px] shrink-0 items-center justify-center rounded-full border border-hairline-control hover:bg-overlay-hover"
          >
            <MoreIcon className="size-[18px]" />
          </Link>
        </Tip>
        <Customize />
      </div>
    </section>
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
              className="group flex h-16 w-full items-center gap-3.5 rounded-surface px-2 text-left hover:bg-overlay-hover"
              onClick={() => playFrom(track, tracks)}
            >
              <span className="w-6 shrink-0 font-mono text-[13px] text-fg-secondary">
                {track.videoId === playingId ? (
                  <PlayingMark />
                ) : (
                  <>
                    <span className="group-hover:hidden">{String(i + 1).padStart(2, "0")}</span>
                    <PlayIcon className="hidden size-4 text-fg-primary group-hover:block" />
                  </>
                )}
              </span>
              <Cover url={track.thumbnailUrl} size={46} alt="" />
              <span className="min-w-0 flex-1">
                <span className={`block truncate leading-[1.35] font-semibold ${track.videoId === playingId ? "text-accent" : ""}`}>{track.title}</span>
                <span className="block truncate text-[14px] leading-[1.35] text-fg-secondary">{track.artists.join(", ")}</span>
              </span>
              {!!track.durationSec && <span className="font-mono text-[13px] text-fg-secondary">{formatTime(track.durationSec)}</span>}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

function GoingCard({ going }: { going: Going }) {
  const { t } = useTranslation();
  const heard = useHeard((s) => (going.kind === "part" ? s[going.part.track.videoId] : undefined));
  const box = "flex h-[74px] w-full items-center gap-4 overflow-hidden rounded-surface border border-hairline-control pr-4 text-left hover:bg-overlay-hover";
  const body = (title: string, sub: string, cover?: string, artist?: boolean) => (
    <>
      <Cover url={cover} size={artist ? 54 : 72} alt="" kind={artist ? "artist" : "album"} className={artist ? "ml-2.5" : "!rounded-none"} />
      <span className="min-w-0">
        <span className="block truncate font-semibold">{title}</span>
        <span className="block truncate text-[14px] text-fg-secondary">{sub}</span>
      </span>
    </>
  );
  if (going.kind === "place")
    return (
      <Link to={going.to} className={box}>
        {body(going.title, going.sub || t("kind.artist"), going.cover, going.artist)}
      </Link>
    );
  const { track } = going.part;
  const left = track.durationSec && heard ? t("shows.left", { time: formatTime(Math.max(track.durationSec - heard.positionSec, 0)) }) : track.artists.join(", ");
  return (
    <button type="button" aria-label={t("track.play", { title: track.title })} className={box} onClick={() => usePlayer.getState().playQueue([track])}>
      {body(track.title, left, track.thumbnailUrl)}
    </button>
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
              <GoingCard key={going.kind === "part" ? going.part.track.videoId : going.to} going={going} />
            ))}
          </div>
        </section>
      );
    case "upcoming":
      return <Coming name={section.name} />;
    case "shelf":
      return <Shelf title={section.name} items={section.items} />;
  }
}

export default function Home() {
  const { t, i18n } = useTranslation();
  const { sections, layout, catalog } = useHome();
  const track = useNowTrack();
  const shown = sections.filter((s) => !isHidden(s.key, layout));
  const greets = shown[0]?.kind !== "daylist";
  const today = new Date();
  return (
    <>
      {greets && (
        <PageTitle
          meta={today.toLocaleDateString(i18n.language, { weekday: "long", day: "numeric", month: "long" })}
          actions={sections.length > 0 && <Customize />}
        >
          {t(`homePage.hello.${partOfDay(today.getHours())}`)}
        </PageTitle>
      )}
      {greets && track && <NowHero track={track} />}
      {catalog.stale && <StaleNotice />}
      {catalog.data?.length === 0 && !sections.length && <Empty text={t("home.empty")} />}
      {shown.map((section, i) => (
        <Part key={`${section.key} ${i}`} section={section} />
      ))}
      {catalog.loading && <Skeleton cards />}
      {catalog.error && <ErrorState error={catalog.error} retry={catalog.retry} />}
    </>
  );
}
