import { useTranslation } from "react-i18next";
import { useSettings } from "../stores/settings";
import { useBlocks } from "./blocks";
import { dataApi } from "./data";
import { useHistoryQuery } from "./useHistory";

/** Changes when what automatic lists leave out changes. */
export function useFilterKey() {
  const blocks = useBlocks((s) => s.blocks);
  const explicit = useSettings((s) => s.skipExplicit);
  return `${explicit} ${blocks.map((b) => `${b.kind}:${b.id}`).join()}`;
}

export const useSmartLists = () => {
  const filter = useFilterKey();
  return useHistoryQuery(["smartLists", filter], dataApi.smartLists);
};

export function useListTitle() {
  const { t } = useTranslation();
  return (id: string, part?: string | null) => {
    if (id.startsWith("best-")) return t("smartLists.bestYear", { year: id.slice(5) });
    return t(`smartLists.${id === "daylist" && part ? part : id}`);
  };
}
