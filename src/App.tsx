import { useTranslation } from "react-i18next";
import { NavLink, Outlet } from "react-router";
import { createHashRouter } from "react-router";
import HomeIcon from "./assets/icons/home.svg?react";
import SearchIcon from "./assets/icons/search.svg?react";
import LibraryIcon from "./assets/icons/library.svg?react";
import SettingsIcon from "./assets/icons/settings.svg?react";
import PlayIcon from "./assets/icons/play.svg?react";
import markUrl from "../assets/brand/kumo-mark.svg";

const navClass = ({ isActive }: { isActive: boolean }) =>
  `flex h-9 items-center gap-3 rounded-control px-3 text-[14px] transition-colors ${
    isActive ? "bg-overlay-selected text-fg-primary" : "text-fg-secondary hover:bg-overlay-hover hover:text-fg-primary"
  }`;

export function Shell() {
  const { t } = useTranslation();
  return (
    <div className="flex h-full flex-col bg-bg-base">
      <div className="flex min-h-0 flex-1">
        <aside className="flex w-60 shrink-0 flex-col gap-6 border-r border-hairline-subtle bg-bg-raised px-4 pt-6">
          <div className="flex items-center gap-2.5">
            <img src={markUrl} alt="" className="h-9 w-9" />
            <div>
              <div className="font-display text-[22px] leading-none font-extrabold tracking-[-0.02em]">Kumo</div>
              <div className="mt-1 font-mono text-[9px] tracking-[0.14em] text-fg-tertiary uppercase">
                {t("app.tagline")}
              </div>
            </div>
          </div>
          <nav className="flex flex-col gap-1">
            <NavLink to="/" end className={navClass}>
              <HomeIcon className="size-[18px]" />
              {t("nav.home")}
            </NavLink>
            <NavLink to="/search" className={navClass}>
              <SearchIcon className="size-[18px]" />
              {t("nav.search")}
            </NavLink>
            <NavLink to="/library" className={navClass}>
              <LibraryIcon className="size-[18px]" />
              {t("nav.library")}
            </NavLink>
          </nav>
          <nav className="mt-auto mb-4 flex flex-col gap-1">
            <NavLink to="/settings" className={navClass}>
              <SettingsIcon className="size-[18px]" />
              {t("nav.settings")}
            </NavLink>
          </nav>
        </aside>
        <main className="min-w-0 flex-1 overflow-y-auto px-12 pt-9 pb-8">
          <Outlet />
        </main>
      </div>
      <footer className="flex h-[88px] shrink-0 items-center gap-4 border-t border-hairline-subtle bg-bg-raised px-5">
        <div className="size-14 rounded-surface bg-bg-overlay" />
        <div className="min-w-0 flex-1">
          <div className="truncate text-[14px] font-semibold text-fg-primary">{t("player.empty")}</div>
          <div className="mt-1 text-[13px] text-fg-tertiary">—</div>
        </div>
        <button
          type="button"
          aria-label={t("player.play")}
          className="flex size-12 items-center justify-center rounded-control bg-accent text-accent-on transition-colors hover:bg-accent-hover active:bg-accent-pressed disabled:opacity-40"
          disabled
        >
          <PlayIcon className="size-4" />
        </button>
        <div className="flex-1" />
      </footer>
    </div>
  );
}

function Placeholder({ titleKey, bodyKey }: { titleKey: string; bodyKey: string }) {
  const { t } = useTranslation();
  return (
    <section>
      <h1 className="font-display text-[36px] leading-none font-extrabold tracking-[-0.04em]">{t(titleKey)}</h1>
      <p className="mt-5 max-w-xl text-[15px] leading-normal text-fg-secondary">{t(bodyKey)}</p>
    </section>
  );
}

export const router = createHashRouter([
  {
    path: "/",
    element: <Shell />,
    children: [
      { index: true, element: <Placeholder titleKey="home.title" bodyKey="home.placeholder" /> },
      { path: "search", element: <Placeholder titleKey="search.title" bodyKey="search.placeholder" /> },
      { path: "library", element: <Placeholder titleKey="library.title" bodyKey="library.placeholder" /> },
      { path: "settings", element: <Placeholder titleKey="home.title" bodyKey="home.placeholder" /> },
    ],
  },
]);
