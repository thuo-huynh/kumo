/** Hosting or joining a Jam. */
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import LinkIcon from "../assets/icons/link.svg?react";
import type { JamPermission } from "../lib/api";
import { useFail } from "../lib/useFail";
import { hostJam, joinJam, leaveJam, setJamPermission, useJam } from "../player/jam";
import { useSettings } from "../stores/settings";
import { toast, useUi } from "../stores/ui";
import { Toggle } from "../pages/settings/common";
import { caps, input, Modal, primaryButton, Segmented, smallButton } from "./ui";
import { BlendPanel, BlendResult } from "./Blend";

const PERMISSIONS: JamPermission[] = ["listen", "add", "playNext"];

/** Used in Settings and in the dialog behind the player bar's button. */
export function JamSettings() {
  const { t } = useTranslation();
  const jam = useJam();
  const [name, setName] = useState("");
  const invited = useUi((s) => s.jamCode);
  const [code, setCode] = useState(invited);
  useEffect(() => {
    if (invited) setCode(invited);
  }, [invited]);
  const [permission, setPermission] = useState<JamPermission>("add");
  const discord = useSettings((s) => s.discordPresence);
  const fail = useFail(true);

  const choice = (value: JamPermission, change: (p: JamPermission) => void) => (
    <div className="flex flex-wrap items-center justify-between gap-3">
      <span className="font-semibold">{t("jam.permission")}</span>
      <Segmented
        label={t("jam.permission")}
        value={value}
        options={PERMISSIONS.map((p) => [p, t(`jam.${p}`)] as const)}
        onChange={change}
      />
    </div>
  );

  if (jam.role) {
    const host = jam.role === "host";
    const names = host ? jam.guests : [...(jam.host === null ? [] : [jam.host]), ...jam.guests];
    return (
      <div className="flex flex-col gap-5">
        <p role="status" className="text-fg-secondary">
          {!jam.connected
            ? t("jam.connecting")
            : host
              ? t("jam.hosting")
              : jam.host === null
                ? t("jam.waiting")
                : t("jam.joined", { name: jam.host })}
        </p>
        {jam.invite && (
          <div>
            <p className={caps}>{t("jam.code")}</p>
            <p className="mt-1 font-mono text-[14px] break-all select-text">{jam.invite.link}</p>
            <p className="mt-2 text-[13px] text-fg-secondary">{t("jam.invite")}</p>
            <button
              type="button"
              className={`mt-3 ${smallButton}`}
              onClick={() => navigator.clipboard.writeText(jam.invite!.link).then(() => toast(t("jam.copied")), fail)}
            >
              <LinkIcon className="size-4" />
              {t("jam.copy")}
            </button>
          </div>
        )}
        {names.length === 0 ? (
          <p className="text-fg-secondary">{t("jam.nobody")}</p>
        ) : (
          <ul aria-label={t("jam.people")} className="flex flex-col gap-3">
            {names.map((person, i) => (
              <li key={`${person}-${i}`} className="flex items-center gap-3">
                <span aria-hidden className="flex size-9 items-center justify-center rounded-full bg-accent-tint font-bold">
                  {person.trim().charAt(0).toUpperCase() || "?"}
                </span>
                <span className="min-w-0 flex-1 truncate font-semibold">{person}</span>
                {!host && i === 0 && jam.host !== null && <span className="text-[13px] text-fg-secondary">{t("jam.isHost")}</span>}
              </li>
            ))}
          </ul>
        )}
        {jam.filtered && (
          <p role="status" className="text-status-error">
            {t("jam.filtered", { title: jam.filtered })}
          </p>
        )}
        {host && <div className="border-y border-hairline-subtle py-4">{choice(jam.permission, (p) => void setJamPermission(p).catch(fail))}</div>}
        {host && discord && <Toggle name="discordJam" label={t("discord.jam")} hint={t("discord.jamHint")} />}
        <BlendPanel />
        <BlendResult />
        <button type="button" className={`self-end ${smallButton}`} onClick={() => leaveJam().catch(fail)}>
          {t(host ? "jam.end" : "jam.leave")}
        </button>
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-5">
      <BlendResult />
      {invited && (
        <p role="status" className="font-semibold">
          {t("jam.invited")}
        </p>
      )}
      <p className="text-fg-secondary">{t("jam.about")}</p>
      <input
        aria-label={t("jam.name")}
        placeholder={t("jam.name")}
        maxLength={40}
        value={name}
        onChange={(e) => setName(e.target.value)}
        className={input}
      />
      {choice(permission, setPermission)}
      <button type="button" className={`self-start ${primaryButton}`} onClick={() => hostJam(name, permission).catch(fail)}>
        {t("jam.host")}
      </button>
      <form
        className="flex gap-2.5 border-t border-hairline-subtle pt-5"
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
          className={`flex-1 ${input}`}
        />
        <button type="submit" className={`${smallButton} !h-10`} disabled={!code.trim()}>
          {t("jam.join")}
        </button>
      </form>
    </div>
  );
}

export function JamDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <Modal open={open} onClose={onClose} title={t("jam.title")}>
      <JamSettings />
    </Modal>
  );
}
