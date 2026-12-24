import { Popover } from "radix-ui";
import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";
import CalendarIcon from "../assets/icons/calendar.svg?react";
import LeftIcon from "../assets/icons/chevron-left.svg?react";
import RightIcon from "../assets/icons/chevron-right.svg?react";
import { addDays, addMonths, dateOf, firstWeekday, readDay, toDay, weeksOf, writeDay } from "../lib/days";
import { IconButton, input, menuPadding } from "./ui";

/** A month of days to choose one from. Arrow keys go by day and week, Page Up and Down by month, with Shift by year. */
function Calendar({ value, choose }: { value: string | null; choose: (day: string) => void }) {
  const { t, i18n } = useTranslation();
  const today = toDay(new Date());
  const [at, setAt] = useState(value ?? today);
  const grid = useRef<HTMLTableElement>(null);
  // Focus follows the arrow keys, but stays on the month buttons while those are used.
  const follow = useRef(true);
  useEffect(() => {
    if (follow.current) grid.current?.querySelector<HTMLElement>('[tabindex="0"]')?.focus();
  }, [at]);

  const month = new Intl.DateTimeFormat(i18n.language, { month: "long", year: "numeric" }).format(dateOf(at));
  const spoken = new Intl.DateTimeFormat(i18n.language, { dateStyle: "full" });
  const weeks = weeksOf(at, i18n.language);
  const weekday = (day: string, style: "long" | "narrow" | "short") => new Intl.DateTimeFormat(i18n.language, { weekday: style }).format(dateOf(day));

  const turn = (months: number) => {
    follow.current = false;
    setAt(addMonths(at, months));
  };
  const onKeyDown = (e: KeyboardEvent) => {
    const column = (dateOf(at).getDay() - firstWeekday(i18n.language) + 7) % 7;
    const to: Record<string, () => string> = {
      ArrowLeft: () => addDays(at, -1),
      ArrowRight: () => addDays(at, 1),
      ArrowUp: () => addDays(at, -7),
      ArrowDown: () => addDays(at, 7),
      Home: () => addDays(at, -column),
      End: () => addDays(at, 6 - column),
      PageUp: () => addMonths(at, e.shiftKey ? -12 : -1),
      PageDown: () => addMonths(at, e.shiftKey ? 12 : 1),
    };
    if (!to[e.key] || e.ctrlKey || e.altKey || e.metaKey) return;
    // Before the app's own shortcuts, which use the arrows too.
    e.preventDefault();
    e.stopPropagation();
    follow.current = true;
    setAt(to[e.key]());
  };

  return (
    <>
      <div className="mb-2 flex items-center justify-between gap-2">
        <IconButton label={t("calendar.previous")} onClick={() => turn(-1)}>
          <LeftIcon className="size-[18px]" />
        </IconButton>
        <p aria-live="polite" className="text-[14px] font-semibold first-letter:uppercase">
          {month}
        </p>
        <IconButton label={t("calendar.next")} onClick={() => turn(1)}>
          <RightIcon className="size-[18px]" />
        </IconButton>
      </div>
      <table ref={grid} role="grid" aria-label={month} className="border-collapse" onKeyDown={onKeyDown}>
        <thead>
          <tr>
            {weeks[0].map((day) => (
              <th key={day} scope="col" abbr={weekday(day, "long")} className="size-9 p-0 text-[12px] [@media(max-height:680px)]:size-8 font-semibold text-fg-secondary">
                {weekday(day, i18n.language === "vi" ? "narrow" : "short")}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {weeks.map((week) => (
            <tr key={week[0]}>
              {week.map((day) => (
                <td key={day} role="gridcell" aria-selected={day === value} className="p-0">
                  <button
                    type="button"
                    tabIndex={day === at ? 0 : -1}
                    aria-label={spoken.format(dateOf(day))}
                    aria-current={day === today ? "date" : undefined}
                    className={`flex size-9 items-center [@media(max-height:680px)]:size-8 justify-center rounded-[6px] text-[13px] ${
                      day === value
                        ? "bg-accent font-bold text-accent-on"
                        : `hover:bg-overlay-hover ${day.slice(0, 7) === at.slice(0, 7) ? "" : "text-fg-secondary"} ${day === today ? "border border-accent font-bold" : ""}`
                    }`}
                    onClick={() => choose(day)}
                  >
                    {dateOf(day).getDate()}
                  </button>
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}

/**
 * A day, typed or chosen from a calendar in the Theme's colours, which the browser's own cannot have.
 * `value` is `yyyy-mm-dd`, or empty while there is no day or what is typed is not one.
 */
export function DateField({ label, value, onChange }: { label: string; value: string; onChange: (day: string) => void }) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const [open, setOpen] = useState(false);
  const [typed, setTyped] = useState<string | null>(null);
  const [left, setLeft] = useState(false);
  const text = typed ?? (value && writeDay(value, i18n.language));
  // Not while it is still being typed.
  const wrong = left && !value && !!text.trim();
  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center gap-2">
        <label htmlFor={id} className="text-[13px] text-fg-secondary">
          {label}
        </label>
        <Popover.Root open={open} onOpenChange={setOpen}>
          <Popover.Anchor asChild>
            <div className="relative">
              <input
                id={id}
                autoComplete="off"
                placeholder={t("calendar.format")}
                aria-invalid={wrong}
                aria-describedby={wrong ? `${id}-wrong` : undefined}
                value={text}
                className={`${input} w-44 !pr-11 !pl-3.5 text-[13px] ${wrong ? "!border-status-error" : ""}`}
                onChange={(e) => {
                  setTyped(e.target.value);
                  setLeft(false);
                  onChange(readDay(e.target.value, i18n.language) ?? "");
                }}
                onBlur={() => {
                  setLeft(true);
                  if (value) setTyped(null);
                }}
              />
              <Popover.Trigger asChild>
                <button
                  type="button"
                  aria-label={t("calendar.open", { label })}
                  className="absolute top-1 right-1 flex size-8 items-center justify-center rounded-full text-fg-secondary hover:bg-overlay-hover hover:text-fg-primary"
                >
                  <CalendarIcon className="size-4" />
                </button>
              </Popover.Trigger>
            </div>
          </Popover.Anchor>
          <Popover.Portal>
            <Popover.Content
              align="end"
              sideOffset={6}
              collisionPadding={menuPadding}
              aria-label={label}
              className="z-50 max-h-(--radix-popover-content-available-height) overflow-y-auto rounded-panel border border-hairline-control bg-bg-elevated p-3 shadow-[0_20px_50px_rgba(0,0,0,.35)]"
              // The calendar puts the focus on its day.
              onOpenAutoFocus={(e) => e.preventDefault()}
            >
              <Calendar
                value={value || null}
                choose={(day) => {
                  setTyped(null);
                  onChange(day);
                  setOpen(false);
                }}
              />
            </Popover.Content>
          </Popover.Portal>
        </Popover.Root>
      </div>
      {wrong && (
        <p id={`${id}-wrong`} role="alert" className="text-right text-[12px] text-status-error">
          {t("calendar.wrong")}
        </p>
      )}
    </div>
  );
}
