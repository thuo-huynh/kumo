/** Blend inside a Jam: asking for it, and the playlist both people get. */
import { useTranslation } from "react-i18next";
import { toApiError } from "../lib/api";
import { dataApi } from "../lib/data";
import { useLibraryMutation } from "../lib/queries";
import { askBlend } from "../player/jam";
import { useBlend, useJam } from "../player/jamState";
import { toast } from "../stores/ui";
import { PlayButtons, TrackList } from "./TrackList";
import { secondaryButton } from "./ui";

export function BlendPanel() {
  const { t } = useTranslation();
  const { role, connected, guests, host } = useJam();
  const { asked, offer } = useBlend();
  // A guest's list of guests includes itself.
  const two = connected && guests.length === 1 && (role === "host" || host !== null);
  const fail = (error: unknown) => {
    const { code, message } = toApiError(error);
    toast(`${t(`error.${code}`)} ${message}`, "error");
  };
  return (
    <div className="flex flex-col items-start gap-1">
      {offer && <p>{t("blend.offer", { name: offer })}</p>}
      <button type="button" className={secondaryButton} disabled={!two || asked} onClick={() => askBlend().catch(fail)}>
        {t("blend.ask")}
      </button>
      {asked && <p role="status">{t("blend.waiting")}</p>}
      <p className="text-[13px] text-fg-secondary">{two ? t("blend.hint") : t("blend.two")}</p>
    </div>
  );
}

export function BlendResult() {
  const { t } = useTranslation();
  const blend = useBlend((s) => s.result);
  // A guest's Player follows the host, so it does not start anything itself.
  const guest = useJam((s) => s.role === "guest");
  const name = blend ? t("blend.title", { a: blend.names[0], b: blend.names[1] }) : "";
  const save = useLibraryMutation(
    () => dataApi.saveSmartList(name, blend!.tracks),
    () => toast(t("smartLists.saved", { name })),
  );
  if (!blend) return null;
  return (
    <section className="w-full">
      <h3 className="font-semibold">{name}</h3>
      <p className="text-accent">{t("blend.match", { score: blend.score })}</p>
      <div className="my-2 flex flex-wrap gap-2">
        {!guest && <PlayButtons tracks={blend.tracks} />}
        <button type="button" className={secondaryButton} disabled={save.isPending} onClick={() => save.mutate()}>
          {t("smartLists.save")}
        </button>
      </div>
      <TrackList tracks={blend.tracks} />
    </section>
  );
}
