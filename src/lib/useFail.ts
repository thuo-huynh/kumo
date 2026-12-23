import { useTranslation } from "react-i18next";
import { toast } from "../stores/ui";
import { toApiError } from "./api";

/** Says what went wrong; `detail` adds the words of what failed. */
export function useFail(detail = false) {
  const { t } = useTranslation();
  return (error: unknown) => {
    const { code, message } = toApiError(error);
    toast([t(`error.${code}`), detail && message].filter(Boolean).join(" "), "error");
  };
}
