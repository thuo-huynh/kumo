import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import CheckIcon from "../assets/icons/check.svg?react";
import FilterIcon from "../assets/icons/filter.svg?react";
import PlusIcon from "../assets/icons/plus.svg?react";
import TrashIcon from "../assets/icons/trash.svg?react";
import { dataApi, type Rule, type RulePlaylist } from "../lib/data";
import { useLibraryMutation } from "../lib/queries";
import { Empty } from "./PageState";
import { TrackList } from "./TrackList";
import { caps, IconButton, input, primaryButton, secondaryButton, SectionTitle, select as selectStyle, smallButton } from "./ui";

/** A new row of each kind. */
const BLANK: Record<Rule["kind"], Rule> = {
  liked: { kind: "liked", value: true },
  plays: { kind: "plays", op: "atLeast", count: 1, days: null },
  artist: { kind: "artist", name: "", exclude: false },
  bpm: { kind: "bpm", min: 100, max: 130 },
};



function Condition({ rule, change }: { rule: Rule; change: (rule: Rule) => void }) {
  const { t } = useTranslation();
  const select = <T extends string>(label: string, value: T, options: [T, string][], pick: (value: T) => void) => (
    <select aria-label={label} className={selectStyle} value={value} onChange={(e) => pick(e.target.value as T)}>
      {options.map(([option, text]) => (
        <option key={option} value={option}>
          {text}
        </option>
      ))}
    </select>
  );
  return (
    <>
      {select(
        t("rules.condition"),
        rule.kind,
        (Object.keys(BLANK) as Rule["kind"][]).map((kind) => [kind, t(`rules.${kind}`)]),
        (kind) => change(BLANK[kind]),
      )}
      {rule.kind === "liked" &&
        select(
          t("rules.comparison"),
          rule.value ? "is" : "isNot",
          [
            ["is", t("rules.is")],
            ["isNot", t("rules.isNot")],
          ],
          (value) => change({ ...rule, value: value === "is" }),
        )}
      {rule.kind === "plays" && (
        <>
          {select(
            t("rules.comparison"),
            rule.op,
            [
              ["atLeast", t("rules.atLeast")],
              ["atMost", t("rules.atMost")],
            ],
            (op) => change({ ...rule, op }),
          )}
          <input
            type="number"
            min={0}
            aria-label={t("rules.plays")}
            className={`w-20 ${input}`}
            value={rule.count}
            onChange={(e) => change({ ...rule, count: Math.max(0, Math.floor(Number(e.target.value))) })}
          />
          <input
            type="number"
            min={1}
            aria-label={t("rules.days")}
            placeholder={t("rules.days")}
            title={t("rules.days")}
            className={`w-24 ${input}`}
            value={rule.days ?? ""}
            onChange={(e) => change({ ...rule, days: Math.floor(Number(e.target.value)) || null })}
          />
        </>
      )}
      {rule.kind === "bpm" &&
        (["min", "max"] as const).map((end) => (
          <input
            key={end}
            type="number"
            min={0}
            aria-label={t(`rules.${end}`)}
            title={t(`rules.${end}`)}
            className={`w-24 ${input}`}
            value={rule[end]}
            onChange={(e) => change({ ...rule, [end]: Math.max(0, Math.floor(Number(e.target.value))) })}
          />
        ))}
      {rule.kind === "artist" && (
        <>
          {select(
            t("rules.comparison"),
            rule.exclude ? "excludes" : "contains",
            [
              ["contains", t("rules.contains")],
              ["excludes", t("rules.excludes")],
            ],
            (value) => change({ ...rule, exclude: value === "excludes" }),
          )}
          <input
            aria-label={t("rules.artistName")}
            className={`flex-1 ${input}`}
            value={rule.name}
            onChange={(e) => change({ ...rule, name: e.target.value })}
          />
        </>
      )}
    </>
  );
}

/** Names a rule playlist and sets its conditions; what they match shows at once. */
export function RuleEditor({ initial, done, cancel }: { initial?: RulePlaylist; done: (id: string) => void; cancel: () => void }) {
  const { t } = useTranslation();
  const [name, setName] = useState(initial?.name ?? "");
  const [rules, setRules] = useState<Rule[]>(initial?.rules ?? [BLANK.liked]);
  const [invalid, setInvalid] = useState(false);
  const save = useLibraryMutation(
    (next: { name: string; rules: Rule[] }) => dataApi.saveRules(initial?.id ?? null, next.name, next.rules),
    done,
  );
  const matching = useQuery({
    queryKey: ["library", "history", "rulesPreview", rules],
    queryFn: () => dataApi.rulesPreview(rules),
    placeholderData: keepPreviousData,
    enabled: rules.length > 0,
  }).data;
  const submit = (e: FormEvent) => {
    e.preventDefault();
    const incomplete = !name.trim() || !rules.length || rules.some((r) => r.kind === "artist" && !r.name.trim());
    setInvalid(incomplete);
    if (!incomplete) save.mutate({ name: name.trim(), rules });
  };
  return (
    <>
      <form onSubmit={submit} className="flex flex-col gap-8">
        <div className="flex flex-wrap items-end gap-x-3 gap-y-4">
          <div className="min-w-72 flex-1">
            <input
              aria-label={t("library.name")}
              placeholder={t("rulesPage.unnamed")}
              maxLength={100}
              autoFocus={!initial}
              className="w-full border-b border-hairline-control bg-transparent pb-1 font-display text-[clamp(30px,3.6vw,46px)] leading-[1.15] font-extrabold tracking-[-0.04em] placeholder:text-fg-secondary focus:border-accent focus:outline-none"
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
            <p className={`mt-3 ${caps}`}>{t("collection.rules")}</p>
          </div>
          <button type="button" className={secondaryButton} onClick={cancel}>
            {t("library.cancel")}
          </button>
          <button type="submit" className={primaryButton}>
            <CheckIcon aria-hidden className="size-[18px]" />
            {t("rules.save")}
          </button>
        </div>
        {invalid && (
          <p role="alert" className="-mt-4 text-status-error">
            {t("rules.invalid")}
          </p>
        )}
        <section>
          <SectionTitle>{t("rulesPage.all")}</SectionTitle>
          <ul className="-mt-[18px]">
            {rules.map((rule, i) => (
              <li key={i} className="flex flex-wrap items-center gap-3 border-b border-hairline-subtle py-4">
                <Condition rule={rule} change={(next) => setRules(rules.map((r, at) => (at === i ? next : r)))} />
                {rules.length > 1 && (
                  <IconButton label={t("rules.remove")} className="ml-auto" onClick={() => setRules(rules.filter((_, at) => at !== i))}>
                    <TrashIcon className="size-[18px]" />
                  </IconButton>
                )}
              </li>
            ))}
          </ul>
          <button type="button" className={`mt-4 ${smallButton}`} onClick={() => setRules([...rules, BLANK.liked])}>
            <PlusIcon aria-hidden className="size-4" />
            {t("rules.add")}
          </button>
        </section>
      </form>
      {matching && (
        <section aria-label={t("rulesPage.matches", { count: matching.length })}>
          <SectionTitle>{t("rulesPage.matches", { count: matching.length })}</SectionTitle>
          {matching.length === 0 ? <p className="text-fg-secondary">{t("rules.none")}</p> : <TrackList tracks={matching} />}
        </section>
      )}
    </>
  );
}

export const useRulePlaylists = () => useQuery({ queryKey: ["library", "rules"], queryFn: dataApi.rulePlaylists });

/** The Library tab. */
export function RulePlaylists() {
  const { t } = useTranslation();
  const playlists = useRulePlaylists().data ?? [];
  return (
    <>
      <p className="text-fg-secondary">{t("rules.hint")}</p>
      {playlists.length === 0 ? (
        <Empty text={t("rules.empty")} icon={FilterIcon} />
      ) : (
        <ul className="-mt-3">
          {playlists.map((p) => (
            <li key={p.id}>
              <Link
                to={`/library/rules/${p.id}`}
                className="flex h-16 items-center gap-4 border-b border-hairline-subtle px-3 hover:bg-overlay-hover"
              >
                <FilterIcon aria-hidden className="size-5 text-accent" />
                <span className="min-w-0 flex-1 truncate text-[15px] font-semibold">{p.name}</span>
              </Link>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
