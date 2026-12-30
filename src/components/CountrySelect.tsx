import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { COUNTRIES, countryNames, useCountry } from "../lib/country";
import { updateSettings } from "../stores/settings";
import { select } from "./ui";

/** Chooses whose charts are shown, for music, podcasts and Stations alike. */
export function CountrySelect() {
  const { t, i18n } = useTranslation();
  const country = useCountry();
  const options = useMemo(() => {
    const name = countryNames(i18n.language);
    return COUNTRIES.map((code) => [code, name(code)] as const).sort((a, b) => a[1].localeCompare(b[1], i18n.language));
  }, [i18n.language]);
  return (
    <select
      aria-label={t("showsPage.chartCountry")}
      className={`${select} !h-9 shrink-0`}
      value={country ?? ""}
      onChange={(e) => void updateSettings({ country: e.target.value })}
    >
      {/* What Windows says may be a place that is not in the list. */}
      {!COUNTRIES.includes(country ?? "") && <option value={country ?? ""}>{country}</option>}
      {options.map(([code, name]) => (
        <option key={code} value={code}>
          {name}
        </option>
      ))}
    </select>
  );
}
