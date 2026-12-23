import { Dialog } from "radix-ui";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import RecognizeIcon from "../assets/icons/recognize.svg?react";
import { api, toApiError } from "../lib/api";
import { dialogContent, dialogOverlay, IconButton, primaryButton, secondaryButton } from "./ui";

type State =
  | { at: "idle" | "listening" | "none" }
  | { at: "failed"; message: string }
  | { at: "found"; title: string; artist: string };

/** Names the song playing nearby. Nothing is recorded before a button in the dialog is pressed. */
export function Recognize({ onFind }: { onFind: (query: string) => void }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [state, setState] = useState<State>({ at: "idle" });
  /** Which press is under way; answers to earlier ones are dropped. */
  const press = useRef(0);

  const listen = async (source: "microphone" | "computer") => {
    const mine = ++press.current;
    setState({ at: "listening" });
    let next: State;
    try {
      const song = await api.recognize(source);
      next = song ? { at: "found", ...song } : { at: "none" };
    } catch (error) {
      const { code } = toApiError(error);
      next = { at: "failed", message: t(code === "stream" ? "recognize.failed" : `error.${code}`) };
    }
    if (press.current === mine) setState(next);
  };
  const stop = () => {
    if (state.at === "listening") void api.stopRecognizing();
    press.current++;
    setState({ at: "idle" });
  };
  const change = (next: boolean) => {
    stop();
    setOpen(next);
  };

  return (
    <Dialog.Root open={open} onOpenChange={change}>
      <IconButton label={t("recognize.open")} onClick={() => change(true)}>
        <RecognizeIcon className="size-5" aria-hidden />
      </IconButton>
      <Dialog.Portal>
        <Dialog.Overlay className={dialogOverlay} />
        <Dialog.Content className={dialogContent}>
          <Dialog.Title className="font-display text-[18px] font-bold">{t("recognize.title")}</Dialog.Title>
          <Dialog.Description className="mt-2 text-[13px] text-fg-secondary">{t("recognize.about")}</Dialog.Description>
          <div role="status" className="mt-4 min-h-6 text-[14px]">
            {state.at === "listening" && (
              <span className="flex items-center gap-2">
                <span aria-hidden className="size-2.5 rounded-full bg-status-error motion-safe:animate-pulse" />
                {t("recognize.listening")}
              </span>
            )}
            {state.at === "none" && t("recognize.none")}
            {state.at === "failed" && state.message}
            {state.at === "found" && (
              <>
                <strong className="block">{state.title}</strong>
                {state.artist}
              </>
            )}
          </div>
          <div className="mt-4 flex flex-wrap gap-2">
            {state.at === "listening" ? (
              <button type="button" className={primaryButton} onClick={stop}>
                {t("recognize.stop")}
              </button>
            ) : (
              <>
                {state.at === "found" && (
                  <button
                    type="button"
                    className={primaryButton}
                    onClick={() => {
                      onFind(`${state.title} ${state.artist}`.trim());
                      change(false);
                    }}
                  >
                    {t("recognize.find")}
                  </button>
                )}
                <button type="button" className={secondaryButton} onClick={() => void listen("microphone")}>
                  {t("recognize.microphone")}
                </button>
                <button type="button" className={secondaryButton} onClick={() => void listen("computer")}>
                  {t("recognize.computer")}
                </button>
              </>
            )}
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
