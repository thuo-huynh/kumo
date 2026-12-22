import { useTranslation } from "react-i18next";
import type { CatalogItem } from "../lib/api";
import { itemId, togglePin, useHomeLayout } from "../lib/home";
import { secondaryButton } from "./ui";

export function PinButton({ item }: { item: CatalogItem }) {
  const { t } = useTranslation();
  const pinned = useHomeLayout().pins.some((p) => itemId(p) === itemId(item));
  return (
    <button type="button" className={secondaryButton} aria-pressed={pinned} onClick={() => void togglePin(item)}>
      {t(pinned ? "home.unpin" : "home.pin")}
    </button>
  );
}
