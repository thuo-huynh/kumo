import { Slider } from "radix-ui";
import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { BANDS, gains, PRESETS, RANGE } from "../lib/equalizer";
import { useSettings } from "../stores/settings";
import { useSave } from "../pages/settings/common";
import { chip, input, smallButton, SwitchRow } from "./ui";

const hz = (band: number) => (band < 1000 ? `${band} Hz` : `${band / 1000} kHz`);
const db = (gain: number) => `${gain > 0 ? "+" : ""}${gain} dB`;
const same = (a: number[], b: number[]) => a.every((x, i) => x === b[i]);

/** Through the middle of each band's column, in a box of 1000 × 100, flat between neighbours that are equal. */
function curve(values: number[]) {
  const at = values.map((gain, i) => [i * 100 + 50, 50 - (gain / RANGE) * 50] as const);
  const line = at
    .slice(1)
    .map(([x, y], i) => `C${at[i][0] + 50} ${at[i][1]} ${x - 50} ${y} ${x} ${y}`)
    .join("");
  return `M0 ${at[0][1]}H50${line}H1000`;
}

export function Equalizer() {
  const { t } = useTranslation();
  const native = useSettings((s) => s.audioEngine === "native");
  const enabled = useSettings((s) => s.eqEnabled);
  const stored = useSettings((s) => s.eqGains);
  const own = useSettings((s) => s.eqPresets);
  const save = useSave();
  const [name, setName] = useState("");
  const now = gains(stored);
  const on = native && enabled;

  const all = [
    ...Object.entries(PRESETS).map(([id, values]) => ({ id, label: t(`equalizer.${id as "flat"}`), values })),
    ...own.map((p) => ({ id: `own:${p.name}`, label: p.name, values: gains(p.gains) })),
  ];
  const chosen = all.find((p) => same(p.values, now))?.id;
  const mine = own.find((p) => `own:${p.name}` === chosen);

  const keep = (e: FormEvent) => {
    e.preventDefault();
    const wanted = name.trim();
    if (!wanted) return;
    save({ eqPresets: [...own.filter((p) => p.name !== wanted), { name: wanted, gains: now }] });
    setName("");
  };
  const path = curve(now);

  return (
    <>
      <SwitchRow
        label={t("equalizer.enable")}
        hint={native ? undefined : t("equalizer.unsupported")}
        disabled={!native}
        checked={on}
        onChange={(eqEnabled) => save({ eqEnabled })}
      />
      <fieldset disabled={!native} className={`pt-5 ${on ? "" : "opacity-50"}`}>
        <legend className="sr-only">{t("equalizer.title")}</legend>
        <div className="relative grid h-52 grid-cols-10 border-y border-hairline-subtle">
          <svg
            aria-hidden
            viewBox="0 0 1000 100"
            preserveAspectRatio="none"
            className="pointer-events-none absolute inset-x-0 top-2 h-[calc(100%-16px)] w-full overflow-visible"
          >
            <path d="M0 50H1000" className="stroke-hairline-control" vectorEffect="non-scaling-stroke" strokeDasharray="3 5" />
            <path d={`${path}V100H0Z`} className="fill-accent opacity-10" />
            <path d={path} fill="none" className="stroke-accent" strokeWidth="2.5" vectorEffect="non-scaling-stroke" />
          </svg>
          {BANDS.map((band, i) => (
            <Slider.Root
              key={band}
              orientation="vertical"
              min={-RANGE}
              max={RANGE}
              step={1}
              disabled={!native}
              value={[now[i]]}
              onValueChange={([gain]) => save({ eqGains: now.map((g, at) => (at === i ? gain : g)) })}
              className="relative mx-auto flex h-full w-full cursor-ns-resize touch-none justify-center border-r border-hairline-subtle last:border-0 data-[disabled]:cursor-default"
            >
              <Slider.Track className="h-full w-full" />
              <Slider.Thumb
                aria-label={hz(band)}
                aria-valuetext={db(now[i])}
                className="block size-4 rounded-full border-[3px] border-bg-base bg-accent"
              />
            </Slider.Root>
          ))}
        </div>
        <div aria-hidden className="mt-2 grid grid-cols-10 text-center font-mono text-[11px] text-fg-secondary">
          {BANDS.map((band, i) => (
            <span key={band}>
              <span className="block text-fg-primary">{now[i] > 0 ? `+${now[i]}` : now[i]}</span>
              {band < 1000 ? band : `${band / 1000}k`}
            </span>
          ))}
        </div>
        <div role="group" aria-label={t("equalizer.preset")} className="mt-5 flex flex-wrap gap-2">
          {all.map((p) => (
            <button key={p.id} type="button" className={chip} aria-pressed={chosen === p.id} onClick={() => save({ eqGains: p.values })}>
              {p.label}
            </button>
          ))}
        </div>
        <form onSubmit={keep} className="mt-4 flex flex-wrap gap-2">
          <input
            aria-label={t("equalizer.name")}
            placeholder={t("equalizer.name")}
            maxLength={40}
            className={`flex-1 ${input}`}
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
          <button type="submit" className={`${smallButton} !h-10`}>
            {t("equalizer.save")}
          </button>
          {mine && (
            <button
              type="button"
              className={`${smallButton} !h-10`}
              onClick={() => save({ eqPresets: own.filter((p) => p !== mine) })}
            >
              {t("equalizer.delete")}
            </button>
          )}
        </form>
      </fieldset>
    </>
  );
}
