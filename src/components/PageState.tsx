import type { FunctionComponent, ReactNode, SVGProps } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import ErrorIcon from "../assets/icons/error.svg?react";
import NoteIcon from "../assets/icons/music-note.svg?react";
import OfflineIcon from "../assets/icons/offline.svg?react";
import RefreshIcon from "../assets/icons/refresh.svg?react";
import type { ApiError } from "../lib/api";
import { useDownloads } from "../lib/downloads";
import { panel, primaryButton, smallButton } from "./ui";

type Icon = FunctionComponent<SVGProps<SVGSVGElement>>;

const bone = "animate-pulse rounded-surface bg-skeleton-base motion-reduce:animate-none";

/** Stands where rows, or with `cards` where cards, are about to be. */
export function Skeleton({ cards }: { cards?: boolean }) {
  const { t } = useTranslation();
  return (
    <div
      role="status"
      aria-label={t("state.loading")}
      className={cards ? "grid grid-cols-[repeat(auto-fill,minmax(176px,1fr))] gap-x-[22px] gap-y-7" : "flex flex-col gap-2"}
    >
      {Array.from({ length: 6 }, (_, i) =>
        cards ? (
          <div key={i}>
            <div className={`aspect-square ${bone}`} />
            <div className={`mt-3 h-4 w-3/4 ${bone}`} />
            <div className={`mt-2 h-3 w-1/2 ${bone}`} />
          </div>
        ) : (
          <div key={i} className={`h-[52px] ${bone}`} />
        ),
      )}
    </div>
  );
}

function Notice({ icon: Icon, text, role, children }: { icon: Icon; text: string; role?: string; children?: ReactNode }) {
  return (
    <div role={role} className={`flex max-w-xl flex-col items-start gap-4 ${panel}`}>
      <Icon aria-hidden className="size-7 text-accent" />
      <p className="text-[15px] font-semibold">{text}</p>
      {children && <div className="flex flex-wrap gap-2.5">{children}</div>}
    </div>
  );
}

/** `text` says it better than the kind of the error does; `children` are other ways out. */
export function ErrorState({ error, retry, text, children }: { error: ApiError; retry: () => void; text?: string; children?: ReactNode }) {
  const { t } = useTranslation();
  const downloaded = useDownloads((s) => s.playable.size);
  const offline = error.code === "network";
  return (
    <Notice role="alert" icon={offline ? OfflineIcon : ErrorIcon} text={text ?? t(`error.${error.code}`)}>
      {offline && downloaded > 0 && (
        <Link to="/library/downloads" className={`${primaryButton} !h-9 !px-4 !text-[13px]`}>
          {t("state.openDownloads")}
        </Link>
      )}
      <button type="button" className={smallButton} onClick={retry}>
        <RefreshIcon className="size-4" />
        {t("state.retry")}
      </button>
      {children}
    </Notice>
  );
}

export function Empty({ text, icon = NoteIcon, children }: { text: string; icon?: Icon; children?: ReactNode }) {
  return (
    <Notice icon={icon} text={text}>
      {children}
    </Notice>
  );
}

export function StaleNotice() {
  const { t } = useTranslation();
  return <p className="text-[13px] text-fg-secondary">{t("state.stale")}</p>;
}
