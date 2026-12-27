/** The country whose charts of podcasts and Stations are shown, the same for both. */
import { useQuery } from "@tanstack/react-query";
import { useSettings } from "../stores/settings";
import { api } from "./api";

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
