import { useQuery } from "@tanstack/react-query";
import { Dialog } from "radix-ui";
import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import CloseIcon from "../assets/icons/close.svg?react";
import { dataApi, type Rule, type RulePlaylist } from "../lib/data";
import { useLibraryMutation } from "../lib/queries";
import { Empty } from "./PageState";
import { dialogContent, dialogOverlay, IconButton, primaryButton, secondaryButton } from "./ui";

/** A new row of each kind. */
const BLANK: Record<Rule["kind"], Rule> = {
  liked: { kind: "liked", value: true },
  plays: { kind: "plays", op: "atLeast", count: 1, days: null },
  artist: { kind: "artist", name: "", exclude: false },
  bpm: { kind: "bpm", min: 100, max: 130 },
};

const field = "h-9 min-w-0 rounded-control border border-hairline-control bg-bg-base px-2 text-[13px]";

function Condition({ rule, change }: { rule: Rule; change: (rule: Rule) => void }) {
  const { t } = useTranslation();
  const select = <T extends string>(label: string, value: T, options: [T, string][], pick: (value: T) => void) => (
    <select aria-label={label} className={field} value={value} onChange={(e) => pick(e.target.value as T)}>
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
            className={`w-20 ${field}`}
            value={rule.count}
            onChange={(e) => change({ ...rule, count: Math.max(0, Math.floor(Number(e.target.value))) })}
          />
          <input
            type="number"
            min={1}
            aria-label={t("rules.days")}
            placeholder={t("rules.days")}
            title={t("rules.days")}
            className={`w-24 ${field}`}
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
            className={`w-24 ${field}`}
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
            className={`flex-1 ${field}`}
            value={rule.name}
            onChange={(e) => change({ ...rule, name: e.target.value })}
          />
        </>
      )}
    </>
  );
}

function Form({ initial, done }: { initial?: RulePlaylist; done: () => void }) {
  const { t } = useTranslation();
  const [name, setName] = useState(initial?.name ?? "");
  const [rules, setRules] = useState<Rule[]>(initial?.rules ?? [BLANK.liked]);
  const [invalid, setInvalid] = useState(false);
  const save = useLibraryMutation(
    (next: { name: string; rules: Rule[] }) => dataApi.saveRules(initial?.id ?? null, next.name, next.rules),
    done,
  );
  const submit = (e: FormEvent) => {
    e.preventDefault();
    const incomplete = !name.trim() || !rules.length || rules.some((r) => r.kind === "artist" && !r.name.trim());
    setInvalid(incomplete);
    if (!incomplete) save.mutate({ name: name.trim(), rules });
  };
  return (
    <form onSubmit={submit} className="mt-3 flex flex-col gap-2">
      <input
        aria-label={t("library.name")}
        placeholder={t("library.name")}
        maxLength={100}
        className={field}
        value={name}
        onChange={(e) => setName(e.target.value)}
      />
      {rules.map((rule, i) => (
        <div key={i} className="flex items-center gap-2">
          <Condition rule={rule} change={(next) => setRules(rules.map((r, at) => (at === i ? next : r)))} />
          {rules.length > 1 && (
            <IconButton label={t("rules.remove")} className="ml-auto" onClick={() => setRules(rules.filter((_, at) => at !== i))}>
              <CloseIcon className="size-4" />
            </IconButton>
          )}
        </div>
      ))}
      {invalid && (
        <p role="alert" className="text-[13px] text-status-error">
          {t("rules.invalid")}
        </p>
      )}
      <div className="mt-2 flex justify-between gap-2">
        <button type="button" className={secondaryButton} onClick={() => setRules([...rules, BLANK.liked])}>
          {t("rules.add")}
        </button>
        <button type="submit" className={primaryButton}>
          {t("rules.save")}
        </button>
      </div>
    </form>
  );
}

export function RuleDialog({
  open,
  onClose,
  initial,
}: {
  open: boolean;
  onClose: () => void;
  initial?: RulePlaylist;
}) {
  const { t } = useTranslation();
  return (
    <Dialog.Root open={open} onOpenChange={(o) => !o && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className={dialogOverlay} />
        <Dialog.Content className={`${dialogContent} w-[34rem]`} aria-describedby={undefined}>
          <Dialog.Title className="font-display text-[18px] font-bold">
            {t(initial ? "rules.edit" : "rules.new")}
          </Dialog.Title>
          <Form initial={initial} done={onClose} />
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

export const useRulePlaylists = () => useQuery({ queryKey: ["library", "rules"], queryFn: dataApi.rulePlaylists });

/** The Library tab. */
export function RulePlaylists() {
  const { t } = useTranslation();
  const playlists = useRulePlaylists().data ?? [];
  const [creating, setCreating] = useState(false);
  return (
    <>
      <p className="mt-4 text-[13px] text-fg-secondary">{t("rules.hint")}</p>
      <button type="button" className={`${primaryButton} my-4`} onClick={() => setCreating(true)}>
        {t("rules.new")}
      </button>
      {playlists.length === 0 && <Empty text={t("rules.empty")} />}
      <ul>
        {playlists.map((p) => (
          <li key={p.id}>
            <Link
              to={`/library/rules/${p.id}`}
              className="flex h-12 items-center rounded-control px-2 font-semibold hover:bg-overlay-hover"
            >
              {p.name}
            </Link>
          </li>
        ))}
      </ul>
      <RuleDialog open={creating} onClose={() => setCreating(false)} />
    </>
  );
}
