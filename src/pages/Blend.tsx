/** The playlist made from two people's taste. It is agreed on inside a Jam. */
import { useTranslation } from "react-i18next";
import PlusIcon from "../assets/icons/plus.svg?react";
import UsersIcon from "../assets/icons/users.svg?react";
import { PlayButtons, TrackList } from "../components/TrackList";
import { caps, PageTitle, panel, primaryButton, secondaryButton } from "../components/ui";
import { dataApi } from "../lib/data";
import { lengthOf } from "../lib/length";
import { useLibraryMutation } from "../lib/queries";
import { useBlend, useJam, type Blend as Made } from "../player/jamState";
import { toast, useUi } from "../stores/ui";

function Result({ blend }: { blend: Made }) {
  const { t } = useTranslation();
  // A guest's Player follows the host, so it does not start anything itself.
  const guest = useJam((s) => s.role === "guest");
  const name = t("blend.title", { a: blend.names[0], b: blend.names[1] });
  const save = useLibraryMutation(
    () => dataApi.saveSmartList(name, blend.tracks),
    () => toast(t("smartLists.saved", { name })),
  );
  return (
    <>
      <header className="flex flex-wrap items-end gap-7">
        <div aria-hidden className="flex">
          {blend.names.map((person, i) => (
            <span
              key={i}
              className={`flex size-32 items-center justify-center rounded-full border-4 border-bg-base font-display text-[52px] font-extrabold ${
                i ? "-ml-8 bg-accent text-accent-on" : "bg-fg-primary text-fg-inverse"
              }`}
            >
              {person.trim().charAt(0).toUpperCase() || "?"}
            </span>
          ))}
        </div>
        <div className="min-w-60 flex-1">
          <p className={caps}>Blend · {lengthOf(blend.tracks, t)}</p>
          <h1 className="mt-2 font-display text-[clamp(34px,4.4vw,58px)] leading-[1.05] font-extrabold tracking-[-0.045em] text-balance">{name}</h1>
        </div>
        <p className="font-display text-[34px] font-extrabold tracking-[-0.03em] text-accent">{t("blend.match", { score: blend.score })}</p>
      </header>
      <div className="flex flex-wrap items-center gap-3">
        {!guest && <PlayButtons tracks={blend.tracks} />}
        <button type="button" className={secondaryButton} disabled={save.isPending} onClick={() => save.mutate()}>
          <PlusIcon className="size-[18px]" />
          {t("smartLists.save")}
        </button>
      </div>
      <TrackList tracks={blend.tracks} />
    </>
  );
}

export default function Blend() {
  const { t } = useTranslation();
  const blend = useBlend((s) => s.result);
  if (blend) return <Result blend={blend} />;
  return (
    <>
      <PageTitle>{t("statsPage.blend")}</PageTitle>
      <div className={`flex max-w-xl flex-col items-start gap-4 ${panel}`}>
        <UsersIcon aria-hidden className="size-7 text-accent" />
        <p className="text-[17px] font-semibold">{t("blendPage.how")}</p>
        <p className="text-fg-secondary">{t("blend.hint")}</p>
        <button type="button" className={primaryButton} onClick={() => useUi.setState({ jam: true })}>
          {t("blendPage.jam")}
        </button>
      </div>
    </>
  );
}
