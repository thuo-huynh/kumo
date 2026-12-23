/** Crossfeed, and correction profiles bound to output devices. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { api } from "../lib/api";
import { useFail } from "../lib/useFail";
import { useSave } from "../pages/settings/common";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { useOutputDevices } from "./Output";
import { Row, select, smallButton, SwitchRow } from "./ui";

export function HeadphoneSettings() {
  const { t } = useTranslation();
  const client = useQueryClient();
  const native = useSettings((s) => s.audioEngine === "native");
  const crossfeed = useSettings((s) => s.crossfeed);
  const devices = useOutputDevices(native) ?? [];
  const data = useQuery({ queryKey: ["headphones"], queryFn: api.headphones }).data;
  const profiles = data?.profiles ?? [];
  const save = useSave();
  const fail = useFail(true);
  /** Runs `change`, then shows what is now saved. */
  const run = (change: Promise<unknown>) =>
    change.then(() => client.invalidateQueries({ queryKey: ["headphones"] }), fail);

  const importFile = async (file: File) => {
    const name = file.name.replace(/\.[^.]*$/, "");
    // Larger than any profile; not worth sending.
    const text = await file.slice(0, 128 * 1024).text();
    await run(api.importHeadphones(name, text).then(() => toast(t("sound.imported", { name }))));
  };

  return (
    <>
      <SwitchRow
        label={t("sound.crossfeed")}
        hint={native ? undefined : t("sound.nativeOnly")}
        disabled={!native}
        checked={crossfeed}
        onChange={(on) => save({ crossfeed: on })}
      />
      <Row title={t("sound.profiles")} hint={t("sound.profilesHint")} disabled={!native}>
        <label
          className={`${smallButton} focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-accent ${
            native ? "cursor-pointer" : "pointer-events-none opacity-40"
          }`}
        >
          {t("sound.import")}
          <input
            type="file"
            accept=".txt"
            disabled={!native}
            className="sr-only"
            onChange={(e) => {
              const file = e.target.files?.[0];
              e.target.value = "";
              if (file) void importFile(file);
            }}
          />
        </label>
      </Row>
      {profiles.map((profile) => (
        <Row key={profile.id} title={<span className="block truncate">{profile.name}</span>}>
          <button
            type="button"
            className={smallButton}
            aria-label={t("sound.deleteProfile", { name: profile.name })}
            onClick={() => void run(api.deleteHeadphones(profile.id))}
          >
            {t("library.delete")}
          </button>
        </Row>
      ))}
      {profiles.length > 0 &&
        devices.map((device) => (
          <Row key={device.id} title={t("sound.profileFor", { device: device.name })}>
            <select
              aria-label={t("sound.profileFor", { device: device.name })}
              className={`w-56 ${select}`}
              value={data?.devices[device.id] ?? ""}
              onChange={(e) => void run(api.assignHeadphones(device.id, Number(e.target.value) || null))}
            >
              <option value="">{t("sound.noProfile")}</option>
              {profiles.map((profile) => (
                <option key={profile.id} value={profile.id}>
                  {profile.name}
                </option>
              ))}
            </select>
          </Row>
        ))}
    </>
  );
}
