import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import LockIcon from "../assets/icons/lock.svg?react";
import { dataApi, HISTORY_CHANGED } from "../lib/data";
import { useFail } from "../lib/useFail";
import { toast } from "../stores/ui";
import { Confirm, input, Row, smallButton, SwitchRow } from "./ui";

export function usePrivateSession() {
  const client = useQueryClient();
  const fail = useFail();
  const on = useQuery({ queryKey: ["history", "private"], queryFn: dataApi.privateSession }).data ?? false;
  const set = useMutation({
    mutationFn: dataApi.setPrivateSession,
    onSuccess: () => client.invalidateQueries({ queryKey: ["history", "private"] }),
    onError: fail,
  });
  return { on, set: set.mutate };
}

/** Over every screen, so a Private session is never forgotten. */
export function PrivateBadge() {
  const { t } = useTranslation();
  const { on, set } = usePrivateSession();
  if (!on) return null;
  return (
    <button
      type="button"
      aria-label={t("history.privateOn")}
      title={t("history.privateOn")}
      className="absolute top-2 left-1/2 z-80 flex h-7 -translate-x-1/2 items-center gap-2 rounded-full border border-accent bg-bg-elevated px-3 text-[11px] text-accent"
      onClick={() => set(false)}
    >
      <LockIcon className="size-3.5" />
      {t("history.privateBadge")}
    </button>
  );
}

/** Local midnight of a `yyyy-mm-dd` date input, `days` later. */
function midnight(date: string, days = 0) {
  const [year, month, day] = date.split("-").map(Number);
  return new Date(year, month - 1, day + days).getTime();
}

export function ImportHistory() {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);
  const fail = useFail();
  const bringIn = async () => {
    setBusy(true);
    try {
      const done = await dataApi.importHistory();
      if (done) {
        window.dispatchEvent(new Event(HISTORY_CHANGED));
        toast(t("history.imported", done));
        if (done.skipped.length > 0) toast(t("history.importSkipped", { files: done.skipped.slice(0, 5).join(", ") }));
      }
    } catch (error) {
      fail(error);
    }
    setBusy(false);
  };
  return (
    <Row title={t("history.import")} hint={t("history.importHint")}>
      <button type="button" className={smallButton} disabled={busy} onClick={() => void bringIn()}>
        {t(busy ? "history.importing" : "history.choose")}
      </button>
    </Row>
  );
}

export function PrivateSwitch() {
  const { t } = useTranslation();
  const { on, set } = usePrivateSession();
  return <SwitchRow label={t("history.private")} hint={t("history.privateHint")} checked={on} onChange={(next) => set(next)} />;
}

/** Deleting all of the history or some days of it, asked about first. */
export function ClearHistory() {
  const { t } = useTranslation();
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [asking, setAsking] = useState<"all" | "range" | null>(null);
  const fail = useFail();
  const clear = async () => {
    try {
      const all = asking === "all";
      await dataApi.clearHistory(all ? null : midnight(from), all ? null : midnight(to, 1));
      window.dispatchEvent(new Event(HISTORY_CHANGED));
      toast(t("history.deleted"));
    } catch (error) {
      fail(error);
    }
  };
  const date = (label: string, value: string, change: (v: string) => void) => (
    <label className="flex items-center gap-2 text-[13px] text-fg-secondary">
      {label}
      <input
        type="date"
        value={value}
        onChange={(e) => change(e.target.value)}
        className={`${input} !px-3.5 text-[13px] text-fg-primary`}
      />
    </label>
  );
  return (
    <>
      <Row title={t("history.deleteSome")}>
        <div className="flex flex-wrap items-center gap-2.5">
          {date(t("history.from"), from, setFrom)}
          {date(t("history.to"), to, setTo)}
          <button type="button" className={smallButton} disabled={!from || !to || from > to} onClick={() => setAsking("range")}>
            {t("history.deleteRange")}
          </button>
        </div>
      </Row>
      <Row title={t("history.deleteTitle")}>
        <button type="button" className={smallButton} onClick={() => setAsking("all")}>
          {t("history.deleteAll")}
        </button>
      </Row>
      <Confirm
        open={asking !== null}
        title={asking === "range" ? t("history.confirmRange", { from, to }) : t("history.confirmAll")}
        body={t("library.deleteBody")}
        action={t("library.delete")}
        onClose={() => setAsking(null)}
        onConfirm={() => void clear()}
      />
    </>
  );
}

export function HistorySettings() {
  const { t } = useTranslation();
  return (
    <>
      <PrivateSwitch />
      <Row title={t("history.title")} hint={t("settings.openHistoryHint")}>
        <Link to="/history" className={smallButton}>
          {t("settings.openHistory")}
        </Link>
      </Row>
      <ClearHistory />
      <ImportHistory />
    </>
  );
}
