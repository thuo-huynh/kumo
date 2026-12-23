/** Hosting or joining a Jam. */
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toApiError, type JamPermission } from "../lib/api";
import { hostJam, joinJam, leaveJam, setJamPermission, useJam } from "../player/jam";
import { toast } from "../stores/ui";
import { primaryButton, secondaryButton } from "./ui";
import { BlendPanel, BlendResult } from "./Blend";

const PERMISSIONS: JamPermission[] = ["listen", "add", "playNext"];

const field = "h-9 rounded-control border border-hairline-control bg-bg-sunken px-3";

export function JamSettings() {
  const { t } = useTranslation();
  const jam = useJam();
  const [name, setName] = useState("");
  const [code, setCode] = useState("");
  const [permission, setPermission] = useState<JamPermission>("add");
  const fail = (error: unknown) => {
    const { code: kind, message } = toApiError(error);
    toast(`${t(`error.${kind}`)} ${message}`, "error");
  };

  const choice = (value: JamPermission, change: (p: JamPermission) => void) => (
    <label className="flex items-center gap-2">
      {t("jam.permission")}
      <select className={field} value={value} onChange={(e) => change(e.target.value as JamPermission)}>
        {PERMISSIONS.map((p) => (
          <option key={p} value={p}>
            {t(`jam.${p}`)}
          </option>
        ))}
      </select>
    </label>
  );

  if (jam.role) {
    return (
      <div className="mt-3 flex max-w-xl flex-col items-start gap-3">
        <p role="status" className="text-fg-secondary">
          {!jam.connected
            ? t("jam.connecting")
            : jam.role === "host"
              ? t("jam.hosting")
              : jam.host === null
                ? t("jam.waiting")
                : t("jam.joined", { name: jam.host })}
        </p>
        {jam.invite && (
          <>
            <p className="text-[13px] text-fg-secondary">{t("jam.invite")}</p>
            <p className="font-mono text-[11px] break-all select-text">{jam.invite.link}</p>
            <button
              type="button"
              className={secondaryButton}
              onClick={() =>
                navigator.clipboard.writeText(jam.invite!.link).then(() => toast(t("jam.copied")), fail)
              }
            >
              {t("jam.copy")}
            </button>
          </>
        )}
        {jam.role === "host" && choice(jam.permission, (p) => void setJamPermission(p).catch(fail))}
        <p className="text-[13px]">
          {jam.guests.length === 0 ? t("jam.nobody") : t("jam.guests", { names: jam.guests.join(", ") })}
        </p>
        {jam.filtered && (
          <p role="status" className="text-[13px] text-status-error">
            {t("jam.filtered", { title: jam.filtered })}
          </p>
        )}
        <BlendPanel />
        <BlendResult />
        <button type="button" className={secondaryButton} onClick={() => leaveJam().catch(fail)}>
          {t(jam.role === "host" ? "jam.end" : "jam.leave")}
        </button>
      </div>
    );
  }

  return (
    <div className="mt-3 flex max-w-xl flex-col items-start gap-3">
      <BlendResult />
      <p className="text-[13px] text-fg-secondary">{t("jam.about")}</p>
      <input
        aria-label={t("jam.name")}
        placeholder={t("jam.name")}
        maxLength={40}
        value={name}
        onChange={(e) => setName(e.target.value)}
        className={field}
      />
      {choice(permission, setPermission)}
      <button type="button" className={primaryButton} onClick={() => hostJam(name, permission).catch(fail)}>
        {t("jam.host")}
      </button>
      <form
        className="flex w-full gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          joinJam(code, name).catch(fail);
        }}
      >
        <input
          aria-label={t("jam.code")}
          placeholder={t("jam.code")}
          value={code}
          onChange={(e) => setCode(e.target.value)}
          className={`min-w-0 flex-1 ${field}`}
        />
        <button type="submit" className={secondaryButton} disabled={!code.trim()}>
          {t("jam.join")}
        </button>
      </form>
    </div>
  );
}
