import { useTranslation } from "react-i18next";
import type { ApiError } from "../lib/api";
import { secondaryButton } from "./ui";

export function Skeleton() {
  const { t } = useTranslation();
  return (
    <div role="status" aria-label={t("state.loading")} className="mt-6 flex flex-col gap-3">
      {Array.from({ length: 6 }, (_, i) => (
        <div key={i} className="h-12 animate-pulse rounded-surface bg-skeleton-base motion-reduce:animate-none" />
      ))}
    </div>
  );
}

export function ErrorState({ error, retry }: { error: ApiError; retry: () => void }) {
  const { t } = useTranslation();
  return (
    <div role="alert" className="mt-6 flex flex-col items-start gap-3">
      <p className="text-fg-secondary">{t(`error.${error.code}`)}</p>
      <button type="button" className={secondaryButton} onClick={retry}>
        {t("state.retry")}
      </button>
    </div>
  );
}

export function Empty({ text }: { text: string }) {
  return <p className="mt-6 text-fg-secondary">{text}</p>;
}

export function StaleNotice() {
  const { t } = useTranslation();
  return <p className="mb-3 text-[12px] text-fg-secondary">{t("state.stale")}</p>;
}
