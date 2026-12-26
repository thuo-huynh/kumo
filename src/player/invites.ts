/** Jam invites from outside Kumo: a link opened elsewhere, or Join pressed on Discord. */
import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { api, toApiError, type JamInvite } from "../lib/api";
import i18n from "../lib/i18n";
import { toast, useUi } from "../stores/ui";
import { joinJam } from "./jam";
import { useJam } from "./jamState";

export async function takeInvite(take: () => Promise<JamInvite | null> = api.jamTakeInvite) {
  const invite = await take();
  if (!invite) return;
  const { code, agreed } = invite;
  if (!code) return toast(i18n.t("jam.badInvite"), "error");
  // Joining would end the room the user is in, for its guests too.
  if (useJam.getState().role) return toast(i18n.t("jam.leaveFirst"), "error");
  if (!agreed) return useUi.setState({ jam: true, jamCode: code });
  await joinJam(code, "").then(
    () => useUi.setState({ jam: true }),
    (error) => toast(i18n.t(`error.${toApiError(error).code}`), "error"),
  );
}

export function connectInvites() {
  if (!isTauri()) return;
  const look = () => void takeInvite().catch(() => {});
  // Listening first, so none falls between the two.
  void listen("jam://invite", look).then(look);
}
