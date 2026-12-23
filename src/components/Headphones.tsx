/** Crossfeed, and correction profiles bound to output devices. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { api, toApiError, type OutputDevice } from "../lib/api";
import { updateSettings, useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { secondaryButton } from "./ui";

export function HeadphoneSettings({ devices }: { devices: OutputDevice[] }) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const crossfeed = useSettings((s) => s.crossfeed);
  const data = useQuery({ queryKey: ["headphones"], queryFn: api.headphones }).data;
  const profiles = data?.profiles ?? [];

  const fail = (error: unknown) => {
    const { code, message } = toApiError(error);
    toast(`${t(`error.${code}`)} ${message}`, "error");
  };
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
    <div className="flex w-full flex-col items-start gap-3">
      <label className="flex items-center gap-2">
        <input
          type="checkbox"
          className="accent-(--k-accent-base)"
          checked={crossfeed}
          onChange={(e) => void updateSettings({ crossfeed: e.target.checked }).catch(fail)}
        />
        {t("sound.crossfeed")}
      </label>
      <h3 className="font-semibold">{t("sound.profiles")}</h3>
      <p className="text-[13px] text-fg-secondary">{t("sound.profilesHint")}</p>
      <label className={`flex cursor-pointer items-center ${secondaryButton}`}>
        {t("sound.import")}
        <input
          type="file"
          accept=".txt"
          className="sr-only"
          onChange={(e) => {
            const file = e.target.files?.[0];
            e.target.value = "";
            if (file) void importFile(file);
          }}
        />
      </label>
      {profiles.map((profile) => (
        <div key={profile.id} className="flex w-full items-center justify-between gap-3">
          <span className="min-w-0 truncate">{profile.name}</span>
          <button
            type="button"
            className={secondaryButton}
            aria-label={t("sound.deleteProfile", { name: profile.name })}
            onClick={() => void run(api.deleteHeadphones(profile.id))}
          >
            {t("library.delete")}
          </button>
        </div>
      ))}
      {profiles.length > 0 &&
        devices.map((device) => (
          <label key={device.id} className="flex w-full items-center justify-between gap-3">
            <span className="min-w-0 truncate">{t("sound.profileFor", { device: device.name })}</span>
            <select
              className="h-9 rounded-control border border-hairline-control bg-bg-sunken px-3"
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
          </label>
        ))}
    </div>
  );
}
