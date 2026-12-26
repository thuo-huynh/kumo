/** The YouTube sign-in, and the two things it is used for: 256 kbps audio and the history. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { api, type PremiumStatus } from "../lib/api";
import { useFail } from "../lib/useFail";
import { useSave } from "../pages/settings/common";
import { useSettings } from "../stores/settings";
import { Row, smallButton, SwitchRow } from "./ui";

export function Premium() {
  const { t } = useTranslation();
  const client = useQueryClient();
  const on = useSettings((s) => s.maxQuality);
  const history = useSettings((s) => s.youtubeHistory);
  const save = useSave();
  const { data: status } = useQuery({ queryKey: ["premium"], queryFn: () => api.premiumStatus().catch(() => null) });
  const [waiting, setWaiting] = useState(false);
  const fail = useFail(true);

  const change = async (call: () => Promise<PremiumStatus>) => {
    setWaiting(true);
    try {
      client.setQueryData(["premium"], await call());
    } catch (error) {
      fail(error);
    } finally {
      setWaiting(false);
    }
  };
  const state = !status
    ? undefined
    : !status.supported
      ? "premium.needsWindows"
      : status.signedIn
        ? "premium.signedIn"
        : waiting
          ? "premium.waiting"
          : on || history
            ? "premium.needsSignIn"
            : undefined;

  return (
    <>
      <SwitchRow label={t("premium.maxQuality")} hint={t("premium.about")} checked={on} onChange={(maxQuality) => save({ maxQuality })} />
      <Row title="YouTube Premium" hint={state && t(state)}>
        {status?.supported && (
          <button
            type="button"
            className={smallButton}
            // Signing out stays possible while a sign-in waits.
            disabled={waiting && !status.signedIn}
            onClick={() => void change(status.signedIn ? api.premiumSignOut : api.premiumSignIn)}
          >
            {t(status.signedIn ? "premium.signOut" : "premium.signIn")}
          </button>
        )}
      </Row>
      <SwitchRow
        label={t("premium.history")}
        hint={t(history && status?.historyRefused ? "premium.historyRefused" : "premium.historyAbout")}
        checked={history}
        disabled={!status?.signedIn && !history}
        onChange={(youtubeHistory) => save({ youtubeHistory })}
      />
    </>
  );
}
