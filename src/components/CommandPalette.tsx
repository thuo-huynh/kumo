import { useQuery } from "@tanstack/react-query";
import { Dialog } from "radix-ui";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import { api } from "../lib/api";
import { ACTIONS, bindings } from "../lib/shortcuts";
import { run } from "../lib/useShortcuts";
import { usePlayer } from "../player/store";
import { useSettings } from "../stores/settings";
import { useUi } from "../stores/ui";
import { dialogOverlay } from "./ui";

interface Entry {
  key: string;
  label: string;
  hint?: string;
  choose: () => void;
}

const close = () => useUi.setState({ palette: false });

function Palette() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const shortcuts = useSettings((s) => s.shortcuts);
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
  const pages: [string, string][] = [
    ["/", "nav.home"],
    ["/search", "nav.search"],
    ["/library", "nav.library"],
    ["/liked", "library.liked"],
    ["/local", "local.title"],
    ["/stations", "stations.title"],
    ["/podcasts", "shows.podcasts"],
    ["/audiobooks", "shows.books"],
    ["/settings", "nav.settings"],
  ];
  const wanted = text.trim().toLowerCase();
  const entries: Entry[] = [
    ...pages.map(([path, name]) => ({ key: path, label: t(name), choose: () => void navigate(path) })),
    ...ACTIONS.filter((a) => a !== "palette").map((a) => ({
      key: a,
      label: t(`shortcuts.${a}`),
      hint: bound[a],
      choose: () => run(a),
    })),
  ].filter((entry) => entry.label.toLowerCase().includes(wanted));
  const found = wanted && query.toLowerCase() === wanted ? (songs.data?.songs ?? []).slice(0, 6) : [];
  entries.push(
    ...found.map((track, i) => ({
      key: `track:${track.videoId}`,
      label: track.title,
      hint: track.artists.join(", "),
      choose: () => usePlayer.getState().playQueue(found, i),
    })),
  );
  const selected = Math.min(at, Math.max(entries.length - 1, 0));

  const choose = (entry: Entry | undefined) => {
    if (!entry) return;
    close();
    entry.choose();
  };

  return (
    <>
      <input
        autoFocus
        role="combobox"
        aria-label={t("shortcuts.palette")}
        aria-expanded="true"
        aria-controls="palette-list"
        aria-activedescendant={entries[selected] ? `palette-${selected}` : undefined}
        placeholder={t("shortcuts.search")}
        className="w-full border-b border-hairline-default bg-transparent px-4 py-3 outline-none"
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          setAt(0);
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown") setAt(Math.min(selected + 1, entries.length - 1));
          else if (e.key === "ArrowUp") setAt(Math.max(selected - 1, 0));
          else if (e.key === "Enter") choose(entries[selected]);
          else return;
          e.preventDefault();
        }}
      />
      <ul id="palette-list" role="listbox" data-scroll className="max-h-80 overflow-y-auto p-1">
        {entries.map((entry, i) => (
          <li
            key={entry.key}
            id={`palette-${i}`}
            role="option"
            aria-selected={i === selected}
            ref={i === selected ? (el) => el?.scrollIntoView({ block: "nearest" }) : undefined}
            className={`flex cursor-default justify-between gap-3 rounded-control px-3 py-2 ${i === selected ? "bg-overlay-hover" : ""}`}
            onMouseMove={() => setAt(i)}
            onClick={() => choose(entry)}
          >
            <span className="truncate">{entry.label}</span>
            <span className="shrink-0 text-[12px] text-fg-secondary">{entry.hint}</span>
          </li>
        ))}
      </ul>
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
          className="fixed top-24 left-1/2 z-50 w-[560px] max-w-[90vw] -translate-x-1/2 rounded-surface border border-hairline-default bg-bg-elevated"
        >
          <Dialog.Title className="sr-only">{t("shortcuts.palette")}</Dialog.Title>
          <Palette />
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
