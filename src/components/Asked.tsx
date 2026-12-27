import type { UseQueryResult } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { toApiError } from "../lib/api";
import { Empty, ErrorState, Skeleton } from "./PageState";
import { SectionTitle, smallButton } from "./ui";

/** A section with an answer of its own from the network, so that one failing leaves the others alone. */
export function AskedSection<T>({
  title,
  about,
  more,
  asked,
  cards,
  missing,
  children,
}: {
  title: string;
  about?: string;
  more?: ReactNode;
  asked: Pick<UseQueryResult<T[]>, "data" | "error" | "refetch">;
  cards?: boolean;
  /** What to say where there is no such list at all. */
  missing?: string;
  children: (found: T[]) => ReactNode;
}) {
  const { t } = useTranslation();
  const error = asked.error && toApiError(asked.error);
  return (
    <section aria-label={title}>
      <SectionTitle more={more}>{title}</SectionTitle>
      {about && <p className="-mt-2 mb-4 text-[13px] text-fg-secondary">{about}</p>}
      {error?.code === "not_found" && missing ? (
        <Empty text={missing} />
      ) : error ? (
        <ErrorState error={error} retry={() => void asked.refetch()} />
      ) : !asked.data ? (
        <Skeleton cards={cards} />
      ) : asked.data.length ? (
        children(asked.data)
      ) : (
        <Empty text={missing ?? t("shows.nothing")} />
      )}
    </section>
  );
}

/** Turns a list that comes a page at a time. */
export function Pages({ page, last, busy, turn }: { page: number; last: boolean; busy: boolean; turn: (by: number) => void }) {
  const { t } = useTranslation();
  return (
    <div className="mt-6 flex gap-2">
      <button type="button" className={smallButton} disabled={page <= 0 || busy} onClick={() => turn(-1)}>
        {t("shows.previous")}
      </button>
      <button type="button" className={smallButton} disabled={last || busy} onClick={() => turn(1)}>
        {t("shows.next")}
      </button>
    </div>
  );
}
