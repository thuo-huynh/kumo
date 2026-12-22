import { useState } from "react";
import { useTranslation } from "react-i18next";
import RadioIcon from "../assets/icons/radio.svg?react";
import type { Seed } from "../lib/radio";
import { startRadio } from "../player/radio";
import { secondaryButton } from "./ui";

export function RadioButton({ seed }: { seed: Seed }) {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);
  return (
    <button
      type="button"
      className={secondaryButton}
      disabled={busy}
      onClick={() => {
        setBusy(true);
        void startRadio(seed).finally(() => setBusy(false));
      }}
    >
      <RadioIcon className="size-3.5" />
      {t("radio.button")}
    </button>
  );
}
