import { useTranslation } from "react-i18next";
import PinIcon from "../assets/icons/pin.svg?react";
import type { CatalogItem } from "../lib/api";
import { itemId, togglePin, useHomeLayout } from "../lib/home";
import { IconButton } from "./ui";

export function PinButton({ item }: { item: CatalogItem }) {
  const { t } = useTranslation();
  const pinned = useHomeLayout().pins.some((p) => itemId(p) === itemId(item));
  return (
    <IconButton ring label={t(pinned ? "home.unpin" : "home.pin")} active={pinned} onClick={() => void togglePin(item)}>
      <PinIcon className="size-[18px]" />
    </IconButton>
  );
}
