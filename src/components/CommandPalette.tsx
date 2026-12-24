import { useQuery } from "@tanstack/react-query";
import { Dialog } from "radix-ui";
import { Fragment, useEffect, useState, type FunctionComponent, type ReactNode, type SVGProps } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import ForwardIcon from "../assets/icons/arrow-forward.svg?react";
import KeyboardIcon from "../assets/icons/keyboard.svg?react";
import LockIcon from "../assets/icons/lock.svg?react";
import PaletteIcon from "../assets/icons/palette.svg?react";
import PlaylistIcon from "../assets/icons/playlist.svg?react";
import SearchIcon from "../assets/icons/search.svg?react";
import SettingsIcon from "../assets/icons/settings.svg?react";
import { returnFocus } from "../lib/focus";
import { api, type Track } from "../lib/api";
import { usePlaylists } from "../lib/queries";
import { ACTIONS, bindings } from "../lib/shortcuts";
import { SETTINGS_TABS } from "../lib/settingsTabs";
import { run } from "../lib/useShortcuts";
import { usePlayer } from "../player/store";
import { useSettings, wearTheme } from "../stores/settings";
import { toast, useUi } from "../stores/ui";
import { Cover } from "./Cover";
import { usePrivateSession } from "./History";
import { useThemes } from "./ThemeStudio";
import { caps, dialogOverlay } from "./ui";

type Group = "songs" | "goTo" | "commands" | "themes";
interface Entry {
  key: string;
  group: Group;
  label: string;
  hint?: string;
  icon: ReactNode;
  choose: () => void;
  track?: Track;
}

const PAGES: [path: string, name: string][] = [
  ["/", "nav.home"],
  ["/search", "nav.search"],
  ["/library", "nav.library"],
  ["/liked", "library.liked"],
  ["/library/albums", "tab.albums"],
  ["/library/artists", "tab.artists"],
  ["/library/downloads", "downloads.title"],
  ["/library/local", "local.title"],
  ["/library/import", "import.open"],
  ["/smart-lists", "smartLists.title"],
  ["/radio", "radio.title"],
  ["/podcasts", "shows.podcasts"],
  ["/audiobooks", "shows.books"],
  ["/stations", "stations.title"],
  ["/stats", "stats.title"],
  ["/history", "history.title"],
  ["/stats/year", "stats.year"],
];

const close = () => useUi.setState({ palette: false });
const icon = (Icon: FunctionComponent<SVGProps<SVGSVGElement>>) => <Icon aria-hidden className="size-[18px] shrink-0 text-fg-secondary" />;

function Palette() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { shortcuts } = useSettings();
  const themes = useThemes();
  const playlists = usePlaylists().data ?? [];
  const privacy = usePrivateSession();
  const [text, setText] = useState("");
  const [query, setQuery] = useState("");
  const [at, setAt] = useState(0);
  useEffect(() => {
    const timer = setTimeout(() => setQuery(text.trim()), 300);
    return () => clearTimeout(timer);
  }, [text]);
  const songs = useQuery({
    queryKey: ["catalog", "palette", query],
    queryFn: () => api.search(query, "songs"),
    enabled: query.length > 1,
  });

  const bound = bindings(shortcuts);
  const wanted = text.trim().toLowerCase();
  const go = (path: string) => () => void navigate(path);
  const found = wanted && query.toLowerCase() === wanted ? (songs.data?.songs ?? []).slice(0, 6) : [];
  const entries: Entry[] = [
    ...PAGES.map(([path, name]): Entry => ({ key: path, group: "goTo", label: t(name), icon: icon(ForwardIcon), choose: go(path) })),
    ...playlists
      .filter((p) => !p.isLiked)
      .map((p): Entry => ({ key: `list:${p.id}`, group: "goTo", label: p.name, hint: t("track.count", { count: p.trackCount }), icon: icon(PlaylistIcon), choose: go(`/library/playlist/${p.id}`) })),
    ...Object.entries(SETTINGS_TABS).map(
      ([id, name]): Entry => ({
        key: `settings:${id}`,
        group: "goTo",
        label: id ? `${t("nav.settings")} · ${t(name)}` : t("nav.settings"),
        icon: icon(SettingsIcon),
        choose: go(`/settings${id && `/${id}`}`),
      }),
    ),
    ...ACTIONS.filter((a) => a !== "palette").map(
      (a): Entry => ({ key: a, group: "commands", label: t(`shortcuts.${a}`), hint: bound[a], icon: icon(KeyboardIcon), choose: () => run(a) }),
    ),
    {
      key: "private",
      group: "commands" as const,
      label: t(privacy.on ? "palettePage.privateOff" : "palettePage.privateOn"),
      icon: icon(LockIcon),
      choose: () => privacy.set(!privacy.on),
    },
    ...themes.map(
      ({ id, base, name }): Entry => ({
        key: `theme:${id}`,
        group: "themes",
        label: t("palettePage.theme", { name }),
        hint: t(`themes.${base}`),
        icon: icon(PaletteIcon),
        choose: () => void wearTheme({ id, base }),
      }),
    ),
  ].filter((entry) => entry.label.toLowerCase().includes(wanted));
  // Before anything is typed the Themes would only make the list long.
  const all: Entry[] = [
    ...found.map(
      (track, i): Entry => ({
        key: `track:${track.videoId}`,
        group: "songs",
        label: track.title,
        hint: track.artists.join(", "),
        icon: <Cover url={track.thumbnailUrl} size={38} alt="" />,
        choose: () => usePlayer.getState().playQueue(found, i),
        track,
      }),
    ),
    ...entries.filter((e) => wanted || e.group !== "themes"),
  ];
  const selected = Math.min(at, Math.max(all.length - 1, 0));

  const choose = (entry: Entry | undefined, toQueue = false) => {
    if (!entry) return;
    if (toQueue) {
      if (!entry.track) return;
      usePlayer.getState().addToQueue(entry.track);
      return toast(t("track.queued", { title: entry.track.title }));
    }
    close();
    entry.choose();
  };

  return (
    <>
      <div className="flex items-center gap-4 border-b border-hairline-subtle px-6">
        <SearchIcon aria-hidden className="size-5 shrink-0 text-accent" />
        <input
          autoFocus
          role="combobox"
          aria-label={t("shortcuts.palette")}
          aria-expanded="true"
          aria-controls="palette-list"
          aria-activedescendant={all[selected] ? `palette-${selected}` : undefined}
          placeholder={t("shortcuts.search")}
          className="h-[68px] min-w-0 flex-1 bg-transparent text-[18px] font-semibold outline-none placeholder:text-fg-secondary"
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            setAt(0);
          }}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") setAt(Math.min(selected + 1, all.length - 1));
            else if (e.key === "ArrowUp") setAt(Math.max(selected - 1, 0));
            else if (e.key === "Enter") choose(all[selected], e.ctrlKey);
            else return;
            e.preventDefault();
          }}
        />
        <kbd className="rounded-surface border border-hairline-control px-2 py-1 font-mono text-[11px] text-fg-secondary">Esc</kbd>
      </div>
      <ul id="palette-list" role="listbox" aria-label={t("shortcuts.palette")} data-scroll className="max-h-[min(56vh,440px)] overflow-y-auto p-2.5">
        {all.length === 0 && <li className="px-4 py-3 text-fg-secondary">{t("search.empty")}</li>}
        {all.map((entry, i) => (
          <Fragment key={entry.key}>
            {entry.group !== all[i - 1]?.group && (
              <li role="presentation" className={`px-3.5 pt-3 pb-1.5 ${caps}`}>
                {t(`palettePage.${entry.group}`)}
              </li>
            )}
            <li
              id={`palette-${i}`}
              role="option"
              aria-selected={i === selected}
              ref={i === selected ? (el) => void el?.scrollIntoView({ block: "nearest" }) : undefined}
              className={`flex min-h-11 cursor-default items-center gap-3.5 rounded-[6px] px-3.5 py-1 ${i === selected ? "bg-overlay-pressed" : ""}`}
              onMouseMove={() => setAt(i)}
              onClick={() => choose(entry)}
            >
              {entry.icon}
              <span className="min-w-0 flex-1 truncate font-semibold">{entry.label}</span>
              <span className="max-w-[45%] shrink-0 truncate text-[12px] text-fg-secondary">{entry.hint}</span>
            </li>
          </Fragment>
        ))}
      </ul>
      <p className="border-t border-hairline-subtle px-6 py-3 font-mono text-[11px] text-fg-secondary">{t("palettePage.keys")}</p>
    </>
  );
}

export function CommandPalette() {
  const { t } = useTranslation();
  const open = useUi((s) => s.palette);
  return (
    <Dialog.Root open={open} onOpenChange={(next) => useUi.setState({ palette: next })}>
      <Dialog.Portal>
        <Dialog.Overlay className={dialogOverlay} />
        <Dialog.Content
          aria-describedby={undefined}
          onCloseAutoFocus={returnFocus}
          className="fixed top-[12vh] left-1/2 z-50 w-[700px] max-w-[90vw] -translate-x-1/2 overflow-hidden rounded-panel border border-hairline-control bg-bg-elevated shadow-[0_30px_80px_rgba(0,0,0,.5)]"
        >
          <Dialog.Title className="sr-only">{t("shortcuts.palette")}</Dialog.Title>
          <Palette />
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
