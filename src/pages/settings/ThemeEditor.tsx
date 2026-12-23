/** Making and changing one's own Theme. */
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useNavigate, useParams } from "react-router";
import WarningIcon from "../../assets/icons/warning.svg?react";
import { Cover } from "../../components/Cover";
import { Empty } from "../../components/PageState";
import { ImportTheme, saveThemeFile } from "../../components/ThemeStudio";
import { Confirm, input, Modal, PageTitle, primaryButton, Row, secondaryButton, SectionTitle, Segmented, smallButton } from "../../components/ui";
import { api } from "../../lib/api";
import { blend, contrast, onColor, READABLE } from "../../lib/color";
import { dataApi } from "../../lib/data";
import { KEYS, newThemeId, ownThemes, secondaryText, textBackgrounds, themeVariables, type Glow, type Keys, type Theme } from "../../lib/theme";
import { useSavedAlbums } from "../../lib/queries";
import { useFail } from "../../lib/useFail";
import { updateSettings, useActiveTheme, useSettings, wearTheme } from "../../stores/settings";
import { toast } from "../../stores/ui";

/** The pairs a reader depends on, each at its worst where the glow is strongest. */
function pairs(theme: Theme, glow: Glow) {
  const { keys } = theme;
  const worst = (color: string) =>
    textBackgrounds(theme, glow).reduce((least, b) => Math.min(least, contrast(color, b)), 21);
  return [
    { id: "textOn", ratio: worst(keys.text), color: keys.text, on: keys.background, low: "low" },
    { id: "mutedOn", ratio: worst(secondaryText(theme, glow)), color: secondaryText(theme, glow), on: keys.background, low: "low" },
    { id: "buttonOn", ratio: contrast(keys.onAccent ?? onColor(keys.accent), keys.accent), color: keys.onAccent ?? onColor(keys.accent), on: keys.accent, low: "low" },
    { id: "accentOn", ratio: worst(keys.accent), color: keys.accent, on: keys.background, low: "low_accent" },
  ] as const;
}

function Preview({ theme, glow }: { theme: Theme; glow: Glow }) {
  const { t } = useTranslation();
  return (
    <div
      data-testid="theme-preview"
      className="overflow-hidden rounded-panel border border-hairline-control bg-bg-base p-7 text-fg-primary [background-image:radial-gradient(90%_110%_at_100%_-10%,var(--k-glow-1),transparent_70%),radial-gradient(70%_80%_at_0%_110%,var(--k-glow-2),transparent_70%)]"
      style={{ ...themeVariables(theme, glow), colorScheme: theme.base } as React.CSSProperties}
    >
      <p className="font-mono text-[11px] tracking-[0.14em] text-fg-secondary uppercase">{t("themes.sampleKind")}</p>
      <p className="mt-2 font-display text-[38px] leading-none font-extrabold tracking-[-0.045em]">{t("themes.sampleTitle")}</p>
      <div className="mt-5 flex items-center gap-2.5">
        <span className="flex h-11 items-center rounded-full bg-accent px-6 font-semibold text-accent-on">{t("player.play")}</span>
        <span className="flex h-11 items-center rounded-full border border-hairline-control px-6 font-semibold">{t("player.shuffle")}</span>
      </div>
      <ol className="mt-5">
        {[1, 2, 3].map((i) => (
          <li key={i} className={`flex h-12 items-center gap-4 rounded-surface px-3 ${i === 1 ? "bg-accent-tint" : ""}`}>
            <span className="font-mono text-[12px] text-fg-secondary">0{i}</span>
            <span className={`flex-1 font-semibold ${i === 1 ? "text-accent" : ""}`}>{t("themes.sampleTrack")}</span>
            <span className="text-fg-secondary">{t("themes.sampleArtist")}</span>
            <span className="font-mono text-[12px] text-fg-secondary">03:48</span>
          </li>
        ))}
      </ol>
    </div>
  );
}

/** Covers there is a reason to know: the last ones heard, then Saved albums. */
function CoverPicker({ open, onClose, onPick }: { open: boolean; onClose: () => void; onPick: (url: string) => void }) {
  const { t } = useTranslation();
  const heard = useQuery({
    queryKey: ["library", "history", "covers"],
    queryFn: () => dataApi.historyPage({ before: null, query: "", source: null }),
    enabled: open,
  }).data;
  const albums = useSavedAlbums().data;
  const urls = [...new Set([...(heard ?? []).map((x) => x.track.thumbnailUrl), ...(albums ?? []).map((a) => a.thumbnailUrl)])];
  const covers = urls.filter((url): url is string => !!url).slice(0, 24);
  return (
    <Modal open={open} onClose={onClose} title={t("themes.fromCover")}>
      {covers.length === 0 && <p className="text-fg-secondary">{t("themes.noCovers")}</p>}
      <div className="grid grid-cols-[repeat(auto-fill,84px)] justify-between gap-3">
        {covers.map((url, i) => (
          <button key={url} type="button" aria-label={t("themes.cover", { n: i + 1 })} className="hover:opacity-85" onClick={() => onPick(url)}>
            <Cover url={url} size={84} alt="" />
          </button>
        ))}
      </div>
    </Modal>
  );
}

function Editor({ id, start }: { id: string | null; start: Theme }) {
  const { t } = useTranslation();
  const go = useNavigate();
  const fail = useFail();
  const glow = useSettings((s) => s.glow);
  const [theme, setTheme] = useState(start);
  const [picking, setPicking] = useState(false);
  const [removing, setRemoving] = useState(false);
  const set = (change: Partial<Keys>) =>
    setTheme((now) => {
      // These two were worked out for the old colours.
      const { muted: _, onAccent: __, ...keys } = now.keys;
      return { ...now, keys: { ...keys, ...change } };
    });
  const name = theme.name.trim();

  const save = async () => {
    const own = { ...theme, name, id: id ?? newThemeId() };
    const others = useSettings.getState().themes;
    const themes = id ? others.map((x) => (x.id === id ? own : x)) : [...others, own];
    try {
      await wearTheme(own, { themes });
      toast(t("themes.saved", { name }));
      void go("/settings", { replace: true });
    } catch (error) {
      fail(error);
    }
  };
  const remove = async () => {
    try {
      // A slot whose Theme is gone falls back to Volt or Paper.
      await updateSettings({ themes: useSettings.getState().themes.filter((x) => x.id !== id) });
      toast(t("themes.removed", { name: start.name }));
      void go("/settings", { replace: true });
    } catch (error) {
      fail(error);
    }
  };
  const fromCover = (url: string) => {
    setPicking(false);
    api.accentFromCover(url, theme.base).then(({ base: accent }) => {
      const dark = theme.base === "dark";
      const ground = dark ? "#0b0a09" : "#faf8f5";
      const background = blend(accent, dark ? 0.05 : 0.06, ground);
      set({
        accent,
        background,
        surface: blend(accent, dark ? 0.1 : 0.02, dark ? "#1a1917" : "#ffffff"),
        text: blend(accent, 0.06, dark ? "#f6f2ec" : "#16130f"),
        glow1: accent,
        glow2: blend(accent, 0.6, background),
      });
    }, fail);
  };

  return (
    <>
      <PageTitle
        actions={
          <div className="flex flex-wrap gap-2.5">
            {id && (
              <button type="button" className={secondaryButton} onClick={() => setRemoving(true)}>
                {t("themes.remove")}
              </button>
            )}
            <button type="button" className={primaryButton} disabled={!name} onClick={() => void save()}>
              {t("themes.save")}
            </button>
          </div>
        }
      >
        {t(id ? "themes.editTitle" : "themes.newTitle")}
      </PageTitle>
      <div className="grid items-start gap-x-14 gap-y-9 [grid-template-columns:repeat(auto-fit,minmax(min(100%,380px),1fr))]">
        <section aria-label={t("themes.colours")}>
          <Row title={t("themes.name")}>
            <input
              aria-label={t("themes.name")}
              maxLength={60}
              className={`w-60 ${input}`}
              value={theme.name}
              onChange={(e) => setTheme({ ...theme, name: e.target.value })}
            />
          </Row>
          <Row title={t("themes.kind")}>
            <Segmented
              label={t("themes.kind")}
              value={theme.base}
              options={[
                ["dark", t("themes.dark")],
                ["light", t("themes.light")],
              ]}
              onChange={(base) => setTheme({ ...theme, base })}
            />
          </Row>
          {KEYS.map((key) => (
            <Row key={key} title={t(`themes.${key}`)}>
              <span className="font-mono text-[12px] text-fg-secondary uppercase">{theme.keys[key]}</span>
              <input
                type="color"
                aria-label={t(`themes.${key}`)}
                value={theme.keys[key]}
                onChange={(e) => set({ [key]: e.target.value })}
                className="h-9 w-16 cursor-pointer rounded-surface border border-hairline-control bg-transparent p-1"
              />
            </Row>
          ))}
          <Row title={t("themes.fromCover")}>
            <button type="button" className={smallButton} onClick={() => setPicking(true)}>
              {t("themes.pickCover")}
            </button>
          </Row>
          <Row title={t("settings.themeFile")}>
            <div className="flex gap-2">
              <ImportTheme onTheme={setTheme} />
              <button type="button" className={smallButton} onClick={() => saveThemeFile({ ...theme, name: name || t("themes.newTitle") })}>
                {t("themes.export")}
              </button>
            </div>
          </Row>
        </section>
        <section aria-label={t("themes.preview")} className="min-w-0">
          <SectionTitle>{t("themes.preview")}</SectionTitle>
          <Preview theme={theme} glow={glow} />
          <ul className="mt-6">
            {pairs(theme, glow).map(({ id: pair, ratio, color, on, low }) => (
              <li key={pair} className="flex min-h-14 items-center gap-4 border-b border-hairline-subtle py-2">
                <span aria-hidden className="flex size-9 items-center justify-center rounded-surface border border-hairline-control font-bold" style={{ color, background: on }}>
                  Aa
                </span>
                <span className="min-w-0 flex-1">
                  <span className="block font-semibold">{t(`themes.${pair}`)}</span>
                  {ratio < READABLE && (
                    <span role="status" className="flex items-center gap-1.5 text-[13px] text-status-error">
                      <WarningIcon className="size-4 shrink-0" />
                      {t(`themes.${low}`)}
                    </span>
                  )}
                </span>
                <span className="font-mono text-[12px]">{`${(Math.floor(ratio * 10) / 10).toFixed(1)}:1`}</span>
              </li>
            ))}
          </ul>
        </section>
      </div>
      <CoverPicker open={picking} onClose={() => setPicking(false)} onPick={fromCover} />
      <Confirm
        open={removing}
        title={t("themes.removeTitle", { name: start.name })}
        body={t("library.deleteBody")}
        action={t("themes.remove")}
        onClose={() => setRemoving(false)}
        onConfirm={() => void remove()}
      />
    </>
  );
}

export default function ThemeEditor() {
  const { t } = useTranslation();
  const { id } = useParams();
  const themes = useSettings((s) => s.themes);
  const active = useActiveTheme();
  const fresh = id === "new";
  const found = fresh ? { ...active, name: "" } : ownThemes({ themes }).find((x) => x.id === id);
  if (!found)
    return (
      <Empty text={t("themes.missing")}>
        <Link to="/settings" className={smallButton}>
          {t("settings.title")}
        </Link>
      </Empty>
    );
  return <Editor key={id} id={fresh ? null : found.id} start={{ name: found.name, base: found.base, keys: found.keys }} />;
}
