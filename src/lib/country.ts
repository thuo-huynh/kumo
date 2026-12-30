/** The country whose charts of music, podcasts and Stations are shown, the same for all. */
import { useQuery } from "@tanstack/react-query";
import { useSettings } from "../stores/settings";
import { api, type HomeShelf } from "./api";

/** ISO 3166-1, but for what is not lived in. Neither directory lists its own in one place. */
export const COUNTRIES =
  "AD AE AF AG AI AL AM AO AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ BR BS BT BW BY BZ CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GT GU GW GY HK HN HR HT HU ID IE IL IM IN IQ IR IS IT JE JM JO JP KE KG KH KI KM KN KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY MZ NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS RU RW SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ TC TD TG TH TJ TK TL TM TN TO TR TT TV TW TZ UA UG US UY UZ VA VC VE VG VI VN VU WF WS YE YT ZA ZM ZW".split(
    " ",
  );

/** Undefined for the moment it takes to ask Windows. */
export function useCountry(): string | undefined {
  const chosen = useSettings((s) => s.country);
  const { data } = useQuery({ queryKey: ["region"], queryFn: () => api.region().catch(() => "US"), staleTime: Infinity, enabled: !chosen });
  return chosen || data;
}

/** Names a country in the interface's language, and gives back what is not a code as it is. */
export function countryNames(language: string) {
  const names = new Intl.DisplayNames([language], { type: "region", fallback: "code" });
  return (code: string) => (/^[A-Z]{2}$/.test(code) ? names.of(code)! : code);
}

/** Music in English is listened to nearly everywhere, so it comes beside that of the country. */
export const chartCountries = (country: string) => [...new Set([country, "US", "GB"])];

/** "50 bài hát hàng đầu tại Brazil": Spotify's name for a chart ends in its country. */
const NAMES = ["vi", "en"].map(countryNames);
const ALSO: Record<string, string[]> = { US: ["mỹ", "usa"], GB: ["anh", "uk"] };

/**
 * The country of a Spotify account, read from the names of the charts on its Home, as nothing
 * else there says it. `here` wins, since charts of other countries can be shown beside it.
 */
export function accountCountry(shelves: HomeShelf[], here: string): string | undefined {
  const titles = shelves
    .flatMap((shelf) => shelf.items)
    .filter((item) => item.type === "playlist" && item.author === "Spotify" && /\b50\b/.test(item.title))
    .map((item) => ("title" in item ? item.title.toLowerCase() : ""));
  const has = (code: string) => {
    const names = [...NAMES.map((name) => name(code).toLowerCase()), ...(ALSO[code] ?? [])];
    return titles.some((title) => names.some((name) => title.endsWith(` ${name}`)));
  };
  return has(here) ? here : COUNTRIES.find(has);
}
