/** Blend inside a Jam: asking for it, and the way to the playlist both people get. */
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import { useFail } from "../lib/useFail";
import { askBlend } from "../player/jam";
import { useBlend, useJam } from "../player/jamState";
import { useUi } from "../stores/ui";
import { smallButton } from "./ui";

export function BlendPanel() {
  const { t } = useTranslation();
  const { role, connected, guests, host } = useJam();
  const { asked, offer } = useBlend();
  // A guest's list of guests includes itself.
  const two = connected && guests.length === 1 && (role === "host" || host !== null);
  const fail = useFail(true);
  return (
    <div className="flex flex-col items-start gap-2">
      {offer && <p>{t("blend.offer", { name: offer })}</p>}
      <button type="button" className={smallButton} disabled={!two || asked} onClick={() => askBlend().catch(fail)}>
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
  if (!blend) return null;
  return (
    <section className="flex flex-wrap items-center gap-3 border-y border-hairline-subtle py-4">
      <div className="min-w-0 flex-1">
        <h3 className="font-semibold">{t("blend.title", { a: blend.names[0], b: blend.names[1] })}</h3>
        <p className="text-accent">{t("blend.match", { score: blend.score })}</p>
      </div>
      <Link to="/blend" className={smallButton} onClick={() => useUi.setState({ jam: false })}>
        {t("blendPage.open")}
      </Link>
    </section>
  );
}
