import { useEffect } from "react";
import { useNavigate } from "react-router";
import { usePlayer } from "../player/store";
import i18n from "./i18n";
import { toast } from "../stores/ui";
import { api, toApiError } from "./api";
import { parseLink } from "./links";

const PAGES = { album: "/album/", artist: "/artist/", playlist: "/playlist/" };

/** Ctrl+V outside a text box opens the pasted page, or plays the pasted video. */
export function usePasteLink() {
  const navigate = useNavigate();
  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      if (e.target instanceof HTMLElement && e.target.closest("input, textarea")) return;
      const text = e.clipboardData?.getData("text") ?? "";
      const link = parseLink(text);
      if (!link) {
        if (/^https?:\/\//.test(text.trim())) toast(i18n.t("link.unsupported"), "error");
        return;
      }
      if (link.kind !== "track") return void navigate(PAGES[link.kind] + encodeURIComponent(link.id));
      api.track(link.id).then(
        (track) => usePlayer.getState().playQueue([track]),
        (error) => toast(i18n.t(`error.${toApiError(error).code}`), "error"),
      );
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, [navigate]);
}
