import { useTranslation } from "react-i18next";
import type { Settings as Model } from "../lib/api";
import { toApiError } from "../lib/api";
import { updateSettings, useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { PageTitle } from "../components/ui";

/** Native radios give arrow-key navigation and grouping for free. */
function Choice<K extends keyof Model>({
  name,
  label,
  options,
}: {
  name: K;
  label: string;
  options: [Model[K], string][];
}) {
  const { t } = useTranslation();
  const value = useSettings((s) => s[name]);
  return (
    <fieldset className="mt-6">
      <legend className="mb-2 font-semibold">{label}</legend>
      <div className="flex gap-2">
        {options.map(([option, text]) => (
          <label
            key={option}
            className="flex h-9 items-center gap-2 rounded-control border border-hairline-control px-4 has-checked:border-accent has-checked:bg-accent-tint"
          >
            <input
              type="radio"
              name={name}
              className="accent-(--k-accent-base)"
              checked={value === option}
              onChange={() =>
                updateSettings({ [name]: option }).catch((e) => toast(t(`error.${toApiError(e).code}`), "error"))
              }
            />
            {text}
          </label>
        ))}
      </div>
    </fieldset>
  );
}

export default function Settings() {
  const { t } = useTranslation();
  return (
    <>
      <PageTitle>{t("settings.title")}</PageTitle>
      <Choice
        name="language"
        label={t("settings.language")}
        options={[
          ["vi", "Tiếng Việt"],
          ["en", "English"],
        ]}
      />
      <Choice
        name="theme"
        label={t("settings.theme")}
        options={[
          ["dark", t("settings.dark")],
          ["light", t("settings.light")],
          ["system", t("settings.system")],
        ]}
      />
      <Choice
        name="accentMode"
        label={t("settings.accent")}
        options={[
          ["fixed", t("settings.fixed")],
          ["album", t("settings.album")],
        ]}
      />
    </>
  );
}
