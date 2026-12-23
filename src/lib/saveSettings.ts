import { updateSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { toApiError, type Settings } from "./api";
import i18n from "./i18n";

/** Changes Settings, and says so when they could not be kept. */
export const saveSettings = (change: Partial<Settings>) =>
  void updateSettings(change).catch((error) => toast(i18n.t(`error.${toApiError(error).code}`), "error"));
