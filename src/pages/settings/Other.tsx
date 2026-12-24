import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Backup } from "../../components/Backup";
import { CastDialog } from "../../components/Cast";
import { DownloadSettings } from "../../components/Downloads";
import { HistorySettings } from "../../components/History";
import { JamSettings } from "../../components/Jam";
import { Blocked, Proxy } from "../../components/Network";
import { Premium } from "../../components/Premium";
import { RemoteSettings } from "../../components/Remote";
import { LastFm, Scrobbling } from "../../components/Scrobbling";
import { Spotify } from "../../components/Spotify";
import { input, Row, smallButton } from "../../components/ui";
import { Updates } from "../../components/Updates";
import { api } from "../../lib/api";
import { radioApi } from "../../lib/radio";
import { ACTIONS, bindings, combo, type Action } from "../../lib/shortcuts";
import { useFail } from "../../lib/useFail";
import { checkHotkeys, useHotkeysTaken, useSettings } from "../../stores/settings";
import { toast } from "../../stores/ui";
import { columns, Section, Toggle, useSave } from "./common";

export function Devices() {
  const { t } = useTranslation();
  const [casting, setCasting] = useState(false);
  return (
    <div className={columns}>
      <Section title={t("remote.title")}>
        <RemoteSettings />
      </Section>
      <Section title={t("jam.title")}>
        <div className="pt-4">
          <JamSettings />
        </div>
      </Section>
      <Section title={t("cast.title")}>
        <Row title={t("cast.find")} hint={t("cast.about")}>
          <button type="button" className={smallButton} onClick={() => setCasting(true)}>
            {t("cast.open")}
          </button>
        </Row>
        <CastDialog open={casting} onClose={() => setCasting(false)} />
      </Section>
    </div>
  );
}

function Discord() {
  const { t } = useTranslation();
  const on = useSettings((s) => s.discordPresence);
  const appId = useSettings((s) => s.discordAppId);
  const save = useSave();
  return (
    <>
      <Toggle name="discordPresence" label={t("discord.show")} />
      {on && (
        <Row title={t("discord.appId")} hint={t("discord.hint")}>
          <input
            inputMode="numeric"
            aria-label={t("discord.appId")}
            className={`w-56 ${input}`}
            value={appId}
            onChange={(e) => save({ discordAppId: e.target.value.replace(/\D/g, "") })}
          />
        </Row>
      )}
    </>
  );
}

export function Accounts() {
  const { t } = useTranslation();
  return (
    <>
      <p className="max-w-3xl text-fg-secondary">{t("settings.noAccount")}</p>
      <div className={columns}>
        <Section title={t("settings.listening")}>
          <Premium />
          <Spotify />
        </Section>
        <Section title={t("settings.sending")}>
          <Scrobbling />
          <LastFm />
          <Discord />
        </Section>
      </div>
    </>
  );
}

/** Keys as they are printed on a keyboard. */
const printed = (keys: string) =>
  keys.replace("ArrowRight", "→").replace("ArrowLeft", "←").replace("ArrowUp", "↑").replace("ArrowDown", "↓").split(/\+(?!$)/);

function Shortcuts() {
  const { t } = useTranslation();
  const shortcuts = useSettings((s) => s.shortcuts);
  const [recording, setRecording] = useState<Action | null>(null);
  const save = useSave();
  const bound = bindings(shortcuts);
  return (
    <div className="grid gap-x-14 [grid-template-columns:repeat(auto-fit,minmax(min(100%,400px),1fr))]">
      {ACTIONS.map((action) => (
        <Row key={action} title={t(`shortcuts.${action}`)}>
          <button
            type="button"
            aria-label={t("shortcuts.change", { name: t(`shortcuts.${action}`) })}
            className="flex min-h-9 items-center gap-1.5 rounded-control px-2 hover:bg-overlay-hover"
            onClick={() => setRecording(action)}
            onBlur={() => setRecording(null)}
            onKeyDown={(e) => {
              if (recording !== action) return;
              e.preventDefault();
              e.stopPropagation();
              const pressed = combo(e);
              if (!pressed) return;
              setRecording(null);
              if (pressed === "Escape") return;
              const taken = ACTIONS.find((a) => a !== action && bound[a] === pressed);
              if (taken) toast(t("shortcuts.taken", { keys: pressed, name: t(`shortcuts.${taken}`) }), "error");
              else save({ shortcuts: { ...shortcuts, [action]: pressed } });
            }}
          >
            {recording === action ? (
              <span className="font-semibold text-accent">{t("shortcuts.press")}</span>
            ) : (
              printed(bound[action]).map((key) => (
                <kbd key={key} className="flex h-7 min-w-7 items-center justify-center rounded-[4px] border border-hairline-control px-2 font-mono text-[12px]">
                  {key}
                </kbd>
              ))
            )}
          </button>
        </Row>
      ))}
    </div>
  );
}

export function Keys() {
  const { t } = useTranslation();
  const save = useSave();
  const taken = useHotkeysTaken((s) => s.keys);
  useEffect(() => void checkHotkeys(), []);
  return (
    <>
      <Section title={t("settings.global")}>
        <Toggle
          name="globalHotkeys"
          label={t("settings.globalHotkeys")}
          hint={taken.length ? t("settings.hotkeysTaken", { keys: taken.join(", ") }) : undefined}
        />
      </Section>
      <Section
        title={t("settings.inKumo")}
        more={
          <button type="button" className={smallButton} onClick={() => save({ shortcuts: {} })}>
            {t("shortcuts.reset")}
          </button>
        }
      >
        <Shortcuts />
      </Section>
    </>
  );
}

export function Data() {
  const { t } = useTranslation();
  const info = useQuery({ queryKey: ["appInfo"], queryFn: () => api.appInfo().catch(() => null) });
  const fail = useFail();
  return (
    <div className={columns}>
      <Section title={t("settings.storage")}>
        <DownloadSettings />
        <Backup />
      </Section>
      <Section title={t("settings.suggestions")}>
        <HistorySettings />
        <Row title={t("radio.resetTaste")} hint={t("radio.resetHint")}>
          <button
            type="button"
            className={smallButton}
            onClick={() => radioApi.resetTaste().then(() => toast(t("radio.resetDone")), fail)}
          >
            {t("radio.resetNow")}
          </button>
        </Row>
        <Blocked />
      </Section>
      <Section title={t("settings.network")}>
        <Proxy />
        <Row title={`Kumo ${info.data?.version ?? ""}`} hint={t("settings.credits")} />
        <Updates />
      </Section>
    </div>
  );
}
