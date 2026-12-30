/** The order of Home, what is off it, and what is pinned to it. */
import { useRef, useState } from "react";
import { flushSync } from "react-dom";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import CheckIcon from "../assets/icons/check.svg?react";
import DragIcon from "../assets/icons/drag-handle.svg?react";
import PinIcon from "../assets/icons/pin.svg?react";
import PlusIcon from "../assets/icons/plus.svg?react";
import RefreshIcon from "../assets/icons/refresh.svg?react";
import { describe } from "../components/Card";
import { CountrySelect } from "../components/CountrySelect";
import { Cover } from "../components/Cover";
import { IconButton, PageTitle, primaryButton, secondaryButton, SectionTitle, smallButton, Switch, Tip } from "../components/ui";
import { isHidden, itemId, moveShelf, resetHome, toggleHidden, togglePin, UPCOMING } from "../lib/home";
import { useHome } from "../lib/useHome";

let dragged = -1;

export default function HomeEdit() {
  const { t } = useTranslation();
  const { sections, layout } = useHome();
  const [target, setTarget] = useState(-1);
  const list = useRef<HTMLUListElement>(null);
  const rows = [...new Map(sections.map((s) => [s.key, s.name]))];
  const keys = rows.map(([key]) => key);
  const move = (from: number, to: number) => void moveShelf(keys, from, to);
  /** Moves by keyboard; the focus goes along. */
  const step = (from: number, to: number) => {
    if (to < 0 || to >= rows.length) return;
    flushSync(() => move(from, to));
    list.current?.querySelector<HTMLElement>(`[data-handle="${to}"]`)?.focus();
  };
  return (
    <>
      <PageTitle
        actions={
          <div className="flex flex-wrap gap-2.5">
            <button type="button" className={secondaryButton} onClick={() => void resetHome()}>
              <RefreshIcon className="size-[18px]" />
              {t("homePage.reset")}
            </button>
            <Link to="/" className={primaryButton}>
              <CheckIcon className="size-[18px]" />
              {t("home.done")}
            </Link>
          </div>
        }
      >
        {t("homePage.edit")}
      </PageTitle>
      <div className="grid gap-x-11 gap-y-9 min-[1100px]:grid-cols-2">
        <section aria-label={t("homePage.sections")}>
          <SectionTitle>{t("homePage.sections")}</SectionTitle>
          <ul ref={list} className="-mt-[18px]">
            {rows.map(([key, name], i) => (
              <li
                key={key}
                className={`flex min-h-[62px] items-center gap-4 border-b border-hairline-subtle py-2 ${
                  target !== i ? "" : dragged > i ? "shadow-[inset_0_2px_0_var(--k-accent-base)]" : "shadow-[inset_0_-2px_0_var(--k-accent-base)]"
                }`}
                onDragOver={(e) => {
                  if (dragged < 0) return;
                  e.preventDefault();
                  setTarget(i);
                }}
                onDrop={(e) => {
                  if (dragged < 0) return;
                  e.preventDefault();
                  if (dragged !== i) move(dragged, i);
                  dragged = -1;
                  setTarget(-1);
                }}
              >
                <Tip label={t("queue.move", { title: name })}>
                  <button
                    type="button"
                    draggable
                    data-handle={i}
                    aria-label={t("queue.move", { title: name })}
                    className="flex size-9 shrink-0 cursor-grab items-center justify-center rounded-full text-fg-secondary hover:bg-overlay-hover"
                    onDragStart={(e) => {
                      dragged = i;
                      e.dataTransfer.effectAllowed = "move";
                      e.dataTransfer.setDragImage(e.currentTarget.closest("li")!, 0, 0);
                    }}
                    onDragEnd={() => {
                      dragged = -1;
                      setTarget(-1);
                    }}
                    onKeyDown={(e) => {
                      if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
                      e.preventDefault();
                      step(i, i + (e.key === "ArrowUp" ? -1 : 1));
                    }}
                  >
                    <DragIcon className="size-4" />
                  </button>
                </Tip>
                <span className="min-w-0 flex-1">
                  <span className={`block truncate font-semibold ${isHidden(key, layout) ? "text-fg-secondary" : ""}`}>{name}</span>
                  {key === UPCOMING && <span className="block text-[13px] text-fg-secondary">{t("upcoming.hint")}</span>}
                </span>
                <Switch label={name} checked={!isHidden(key, layout)} onChange={() => void toggleHidden(key)} />
              </li>
            ))}
          </ul>
        </section>
        <div className="flex flex-col gap-9">
          <section aria-label={t("homePage.music")}>
            <SectionTitle>{t("homePage.music")}</SectionTitle>
            <CountrySelect />
            <p className="mt-3 text-fg-secondary">{t("homePage.musicAbout")}</p>
          </section>
          <section aria-label={t("home.pinned")}>
            <SectionTitle>{t("home.pinned")}</SectionTitle>
            <ul>
              {layout.pins.map((pin) => {
                const { title, sub } = describe(pin, t);
                return (
                  <li key={itemId(pin)} className="flex items-center gap-4 py-2">
                    <Cover url={pin.thumbnailUrl ?? undefined} size={52} alt="" kind={pin.type === "artist" ? "artist" : "album"} />
                    <span className="min-w-0 flex-1">
                      <span className="block truncate font-semibold">{title}</span>
                      <span className="block truncate text-[13px] text-fg-secondary">{sub}</span>
                    </span>
                    <IconButton label={t("homePage.unpin", { name: title })} active onClick={() => void togglePin(pin)}>
                      <PinIcon className="size-[18px]" />
                    </IconButton>
                  </li>
                );
              })}
            </ul>
            <p className="mt-2 mb-4 text-fg-secondary">{t("homePage.howToPin")}</p>
            <Link to="/library/albums" className={smallButton}>
              <PlusIcon className="size-4" />
              {t("homePage.pinMore")}
            </Link>
          </section>
        </div>
      </div>
    </>
  );
}
