import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertDialog } from "radix-ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import LockIcon from "../assets/icons/lock.svg?react";
import { toApiError } from "../lib/api";
import { dataApi, HISTORY_CHANGED } from "../lib/data";
import { toast } from "../stores/ui";
import { dialogContent, dialogOverlay, primaryButton, secondaryButton } from "./ui";

function usePrivateSession() {
  const client = useQueryClient();
  const { t } = useTranslation();
  const on = useQuery({ queryKey: ["history", "private"], queryFn: dataApi.privateSession }).data ?? false;
  const set = useMutation({
    mutationFn: dataApi.setPrivateSession,
    onSuccess: () => client.invalidateQueries({ queryKey: ["history", "private"] }),
    onError: (error) => toast(t(`error.${toApiError(error).code}`), "error"),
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
      className="absolute top-2 left-1/2 z-80 flex h-7 -translate-x-1/2 items-center gap-2 rounded-full border border-accent bg-bg-elevated px-3 text-[12px] text-accent"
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

function ImportHistory() {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);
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
      toast(t(`error.${toApiError(error).code}`), "error");
    }
    setBusy(false);
  };
  return (
    <div className="mt-4">
      <button type="button" className={secondaryButton} disabled={busy} onClick={() => void bringIn()}>
        {t(busy ? "history.importing" : "history.import")}
      </button>
      <p className="mt-1 max-w-xl text-[13px] text-fg-secondary">{t("history.importHint")}</p>
    </div>
  );
}

export function HistorySettings() {
  const { t } = useTranslation();
  const { on, set } = usePrivateSession();
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [asking, setAsking] = useState<"all" | "range" | null>(null);
  const clear = async () => {
    try {
      const all = asking === "all";
      await dataApi.clearHistory(all ? null : midnight(from), all ? null : midnight(to, 1));
      window.dispatchEvent(new Event(HISTORY_CHANGED));
      toast(t("history.deleted"));
    } catch (error) {
      toast(t(`error.${toApiError(error).code}`), "error");
    }
  };
  const date = (label: string, value: string, change: (v: string) => void) => (
    <label className="flex items-center gap-2 text-[13px]">
      {label}
      <input
        type="date"
        value={value}
        onChange={(e) => change(e.target.value)}
        className="h-9 rounded-control border border-hairline-control bg-bg-base px-3"
      />
    </label>
  );
  return (
    <fieldset className="mt-4 mb-6">
      <legend className="font-semibold">{t("history.title")}</legend>
      <label className="mt-3 flex items-center gap-2">
        <input
          type="checkbox"
          className="accent-(--k-accent-base)"
          checked={on}
          onChange={(e) => set(e.target.checked)}
        />
        {t("history.private")}
      </label>
      <p className="mt-1 max-w-xl text-[13px] text-fg-secondary">{t("history.privateHint")}</p>
      <div className="mt-3 flex flex-wrap items-center gap-3">
        {date(t("history.from"), from, setFrom)}
        {date(t("history.to"), to, setTo)}
        <button
          type="button"
          className={secondaryButton}
          disabled={!from || !to || from > to}
          onClick={() => setAsking("range")}
        >
          {t("history.deleteRange")}
        </button>
      </div>
      <button type="button" className={`mt-3 ${secondaryButton}`} onClick={() => setAsking("all")}>
        {t("history.deleteAll")}
      </button>
      <ImportHistory />
      <AlertDialog.Root open={asking !== null} onOpenChange={(open) => !open && setAsking(null)}>
        <AlertDialog.Portal>
          <AlertDialog.Overlay className={dialogOverlay} />
          <AlertDialog.Content className={dialogContent}>
            <AlertDialog.Title className="font-display text-[18px] font-bold">
              {asking === "range" ? t("history.confirmRange", { from, to }) : t("history.confirmAll")}
            </AlertDialog.Title>
            <AlertDialog.Description className="mt-2 text-fg-secondary">
              {t("library.deleteBody")}
            </AlertDialog.Description>
            <div className="mt-4 flex justify-end gap-2">
              <AlertDialog.Cancel className={secondaryButton}>{t("library.cancel")}</AlertDialog.Cancel>
              <AlertDialog.Action className={primaryButton} onClick={() => void clear()}>
                {t("library.delete")}
              </AlertDialog.Action>
            </div>
          </AlertDialog.Content>
        </AlertDialog.Portal>
      </AlertDialog.Root>
    </fieldset>
  );
}
