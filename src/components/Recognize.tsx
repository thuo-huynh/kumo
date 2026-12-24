import { Dialog } from "radix-ui";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import CloseIcon from "../assets/icons/close.svg?react";
import RecognizeIcon from "../assets/icons/recognize.svg?react";
import { returnFocus } from "../lib/focus";
import { api, toApiError } from "../lib/api";
import { caps, IconButton, primaryButton, secondaryButton, Segmented } from "./ui";

type Source = "microphone" | "computer";
type State =
  | { at: "idle" | "listening" | "none" }
  | { at: "failed"; message: string }
  | { at: "found"; title: string; artist: string };

const RINGS = [56, 46, 37, 28];

/** Names the song playing nearby. Nothing is recorded before the round button is pressed. */
export function Recognize({ onFind }: { onFind: (query: string) => void }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [state, setState] = useState<State>({ at: "idle" });
  const [source, setSource] = useState<Source>("computer");
  /** Which press is under way; answers to earlier ones are dropped. */
  const press = useRef(0);
  const round = useRef<HTMLButtonElement>(null);
  const listening = state.at === "listening";

  const listen = async () => {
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
    if (listening) void api.stopRecognizing();
    press.current++;
    setState({ at: "idle" });
  };
  const change = (next: boolean) => {
    stop();
    setOpen(next);
  };

  return (
    <Dialog.Root open={open} onOpenChange={change}>
      <IconButton ring label={t("recognize.open")} onClick={() => change(true)}>
        <RecognizeIcon className="size-5" aria-hidden />
      </IconButton>
      <Dialog.Portal>
        <Dialog.Content
          // Not the way out, whose tooltip would then take the first Escape.
          onCloseAutoFocus={returnFocus}
          onOpenAutoFocus={(e) => {
            e.preventDefault();
            round.current?.focus();
          }}
          className="fixed inset-0 z-50 flex items-center justify-center gap-[6vw] overflow-y-auto [background:var(--glowing)] p-14 max-[900px]:flex-col max-[900px]:gap-8"
        >
          <Dialog.Close asChild>
            <IconButton label={t("library.close")} className="absolute top-14 right-6">
              <CloseIcon className="size-5" />
            </IconButton>
          </Dialog.Close>
          <div className="relative flex size-[min(60vh,42vw,520px)] shrink-0 items-center justify-center">
            {/* The rings stand still; that it listens is in words and in their strength (ADR-0004). */}
            {RINGS.map((share) => (
              <span
                key={share}
                aria-hidden
                className={`absolute rounded-full border border-accent ${listening ? "bg-accent-tint opacity-80" : "opacity-25"}`}
                style={{ width: `${share * 1.75}%`, height: `${share * 1.75}%` }}
              />
            ))}
            <button
              ref={round}
              type="button"
              aria-label={t(listening ? "recognize.stop" : "recognizePage.listen")}
              className="relative flex size-[34%] items-center justify-center rounded-full bg-accent text-accent-on transition-transform hover:bg-accent-hover active:scale-[.97]"
              onClick={() => (listening ? stop() : void listen())}
            >
              <RecognizeIcon aria-hidden className="size-[34%]" />
            </button>
          </div>
          <div className="w-full max-w-md">
            <div role="status" className={`min-h-5 ${caps} !text-accent`}>
              {listening && t("recognize.listening")}
            </div>
            <Dialog.Title className="mt-2 font-display text-[clamp(30px,3.6vw,48px)] leading-[1.04] font-extrabold tracking-[-0.045em] text-balance">
              {state.at === "found" ? state.title : t("recognize.title")}
            </Dialog.Title>
            {state.at === "found" && <p className="mt-2 text-[18px] font-semibold">{state.artist}</p>}
            {(state.at === "none" || state.at === "failed") && (
              <p role="alert" className="mt-3 font-semibold">
                {state.at === "failed" ? state.message : t("recognize.none")}
              </p>
            )}
            <Dialog.Description className="mt-4 text-fg-secondary">{t("recognize.about")}</Dialog.Description>
            <div className="mt-6 flex flex-wrap items-center gap-3">
              {state.at === "found" ? (
                <>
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
                  <button type="button" className={secondaryButton} onClick={() => void listen()}>
                    {t("recognizePage.again")}
                  </button>
                </>
              ) : (
                <Segmented
                  label={t("recognizePage.source")}
                  value={source}
                  disabled={listening}
                  options={[
                    ["computer", t("recognizePage.computer")],
                    ["microphone", t("recognizePage.microphone")],
                  ]}
                  onChange={setSource}
                />
              )}
            </div>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
