/** The playlist made from two people's taste: agreed on inside a Jam, or from a friend's file. */
import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import DownloadIcon from "../assets/icons/download.svg?react";
import PlusIcon from "../assets/icons/plus.svg?react";
import ShareIcon from "../assets/icons/share.svg?react";
import UsersIcon from "../assets/icons/users.svg?react";
import { CardBody, cardGrid } from "../components/Card";
import { Wash } from "../components/CollectionHeader";
import { PlayButtons, TrackList } from "../components/TrackList";
import { caps, IconButton, input, Modal, PageTitle, panel, primaryButton, secondaryButton, SectionTitle } from "../components/ui";
import { toApiError } from "../lib/api";
import { dataApi } from "../lib/data";
import { lengthOf } from "../lib/length";
import { useLibraryMutation } from "../lib/queries";
import { useBlend, useJam, type Blend as Made } from "../player/jamState";
import { toast, useUi } from "../stores/ui";

/** Saving this side's taste to a file, and blending with a friend's. */
function useTasteFiles() {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);
  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    try {
      await work();
    } catch (e) {
      const { code } = toApiError(e);
      const said = { parse: "blendPage.wrongFile", invalid_input: "blendPage.nothing" }[code as string];
      toast(t(said ?? `error.${code}`), "error");
    } finally {
      setBusy(false);
    }
  };
  return {
    busy,
    save: (name: string) => run(async () => toast(t("blendPage.saved", { path: await dataApi.exportTaste(name) }))),
    open: () =>
      run(async () => {
        const result = await dataApi.importTaste(t("blendPage.you"));
        if (result) useBlend.setState({ result });
      }),
  };
}

function SaveTaste({ open, onClose, onSave }: { open: boolean; onClose: () => void; onSave: (name: string) => void }) {
  const { t } = useTranslation();
  const [name, setName] = useState("");
  const submit = (e: FormEvent) => {
    e.preventDefault();
    onSave(name.trim());
    onClose();
  };
  return (
    <Modal open={open} onClose={onClose} title={t("blendPage.save")}>
      <form onSubmit={submit} className="flex flex-col gap-4">
        <p className="text-fg-secondary">{t("blendPage.inFile")}</p>
        <div className="flex gap-2.5">
          <input
            aria-label={t("blendPage.name")}
            placeholder={t("blendPage.name")}
            maxLength={40}
            value={name}
            onChange={(e) => setName(e.target.value)}
            className={`!h-11 flex-1 ${input}`}
          />
          <button type="submit" className={primaryButton} disabled={!name.trim()}>
            {t("blendPage.saveNow")}
          </button>
        </div>
      </form>
    </Modal>
  );
}

function Shared({ blend }: { blend: Made }) {
  const { t } = useTranslation();
  // Only names travel with a taste, so the picture is the cover of a Track of theirs.
  const artists = (blend.shared ?? []).flatMap((name) => {
    const track = blend.tracks.find((x) => x.artists[0]?.toLowerCase() === name.toLowerCase());
    return track ? [{ name, track }] : [];
  });
  if (!artists.length) return null;
  return (
    <section aria-label={t("blendPage.shared")}>
      <SectionTitle>{t("blendPage.shared")}</SectionTitle>
      <div className={cardGrid}>
        {artists.slice(0, 6).map(({ name, track }) => (
          <Link key={name} to={track.artistId ? `/artist/${track.artistId}` : `/search?q=${encodeURIComponent(name)}`} className="group/card min-w-0">
            <CardBody title={name} sub={t("kind.artist")} url={track.thumbnailUrl} kind="artist" />
          </Link>
        ))}
      </div>
    </section>
  );
}

function Result({ blend, files, onShare }: { blend: Made; files: ReturnType<typeof useTasteFiles>; onShare: () => void }) {
  const { t } = useTranslation();
  // A guest's Player follows the host, so it does not start anything itself.
  const guest = useJam((s) => s.role === "guest");
  const [a, b] = blend.names;
  const name = t("blend.title", { a, b });
  const save = useLibraryMutation(
    () => dataApi.saveSmartList(name, blend.tracks),
    () => toast(t("smartLists.saved", { name })),
  );
  const from = { both: t("blendPage.both"), first: a, second: b };
  return (
    <>
      <Wash url={blend.tracks[0]?.thumbnailUrl} height={460} />
      <header className="flex flex-wrap items-center gap-x-8 gap-y-5">
        <div aria-hidden className="flex">
          {blend.names.map((person, i) => (
            <span
              key={i}
              className={`flex size-[clamp(112px,13vw,176px)] items-center justify-center rounded-full font-display text-[clamp(44px,5.4vw,76px)] font-extrabold ${
                i ? "-ml-10 bg-accent text-accent-on ring-8 ring-bg-base" : "bg-fg-primary text-fg-inverse"
              }`}
            >
              {person.trim().charAt(0).toUpperCase() || "?"}
            </span>
          ))}
        </div>
        <div className="min-w-60 flex-1">
          <p className={caps}>Blend · {lengthOf(blend.tracks, t)}</p>
          <h1 className="mt-2 font-display text-[clamp(32px,5vw,72px)] leading-[1.08] font-extrabold tracking-[-0.045em] text-balance first-letter:uppercase">
            {t("blendPage.pair", { a, b })}
          </h1>
          <p className="mt-3 max-w-xl text-fg-secondary">{t("blendPage.about")}</p>
        </div>
        <div className="text-right">
          <p className={caps}>{t("blendPage.match")}</p>
          <p className="font-display text-[clamp(44px,5.6vw,80px)] leading-none font-extrabold tracking-[-0.05em] text-accent">{blend.score}%</p>
        </div>
      </header>
      <div className="flex flex-wrap items-center gap-3">
        {!guest && <PlayButtons tracks={blend.tracks} />}
        <button type="button" className={secondaryButton} disabled={save.isPending} onClick={() => save.mutate()}>
          <PlusIcon className="size-[18px]" />
          {t("smartLists.save")}
        </button>
        <button type="button" className={secondaryButton} disabled={files.busy} onClick={() => void files.open()}>
          <DownloadIcon className="size-[18px]" />
          {t("blendPage.other")}
        </button>
        <IconButton label={t("blendPage.save")} disabled={files.busy} onClick={onShare}>
          <ShareIcon className="size-[18px]" />
        </IconButton>
      </div>
      <TrackList tracks={blend.tracks} from={blend.sides?.length ? blend.sides.map((side) => from[side]) : undefined} />
      <Shared blend={blend} />
    </>
  );
}

export default function Blend() {
  const { t } = useTranslation();
  const blend = useBlend((s) => s.result);
  const files = useTasteFiles();
  const [sharing, setSharing] = useState(false);
  const share = () => setSharing(true);
  return (
    <>
      {blend ? (
        <Result blend={blend} files={files} onShare={share} />
      ) : (
        <>
          <PageTitle>{t("statsPage.blend")}</PageTitle>
          <p className="-mt-3 max-w-2xl text-[15px] text-fg-secondary">{t("blendPage.how")}</p>
          <div className="grid max-w-4xl gap-5 [grid-template-columns:repeat(auto-fit,minmax(min(100%,320px),1fr))]">
            <section className={`flex flex-col items-start gap-4 ${panel}`}>
              <DownloadIcon aria-hidden className="size-7 text-accent" />
              <h2 className="text-[15px] font-semibold">{t("blendPage.byFile")}</h2>
              <p className="flex-1 text-fg-secondary">
                {t("blendPage.about")} {t("blendPage.inFile")}
              </p>
              <div className="flex flex-wrap gap-2.5">
                <button type="button" className={primaryButton} disabled={files.busy} onClick={share}>
                  {t("blendPage.save")}
                </button>
                <button type="button" className={secondaryButton} disabled={files.busy} onClick={() => void files.open()}>
                  {t("blendPage.import")}
                </button>
              </div>
            </section>
            <section className={`flex flex-col items-start gap-4 ${panel}`}>
              <UsersIcon aria-hidden className="size-7 text-accent" />
              <h2 className="text-[15px] font-semibold">{t("blendPage.byJam")}</h2>
              <p className="flex-1 text-fg-secondary">
                {t("blendPage.jamHow")} {t("blend.hint")}
              </p>
              <button type="button" className={secondaryButton} onClick={() => useUi.setState({ jam: true })}>
                {t("blendPage.jam")}
              </button>
            </section>
          </div>
        </>
      )}
      <SaveTaste open={sharing} onClose={() => setSharing(false)} onSave={(name) => void files.save(name)} />
    </>
  );
}
