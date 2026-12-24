import { RadioGroup } from "radix-ui";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ThemeFileRow, ThemeGrid } from "../../components/ThemeStudio";
import { Row, SectionTitle, Segmented, select, Slider, SwitchRow } from "../../components/ui";
import { clampLap, LAP } from "../../lib/glow";
import { FONTS } from "../../lib/theme";
import { clampScale, useSettings } from "../../stores/settings";
import { columns, Toggle, useSave } from "./common";

const ACCENTS = { orange: "#ff8a5c", yellow: "#ffd84d", green: "#6be58f", blue: "#6cc8ff", pink: "#ff8fc0" } as const;

/** Picking a colour is also choosing to use one's own. */
function OwnAccent() {
  const { t } = useTranslation();
  const color = useSettings((s) => s.accentColor).toLowerCase();
  const chosen = useSettings((s) => s.accentMode) === "custom" ? color : "";
  const save = useSave();
  const pick = (accentColor: string) => save({ accentColor, accentMode: "custom" });
  const other = chosen && !Object.values<string>(ACCENTS).includes(chosen);
  return (
    <Row title={t("accents.pick")}>
      <div className="flex items-center gap-2.5">
        <RadioGroup.Root aria-label={t("accents.pick")} value={chosen} onValueChange={pick} className="flex gap-2.5">
          {Object.entries(ACCENTS).map(([name, value]) => (
            <RadioGroup.Item
              key={name}
              value={value}
              aria-label={t(`accents.${name as "blue"}`)}
              className="size-7 rounded-full outline-offset-3 data-[state=checked]:outline-2 data-[state=checked]:outline-fg-primary"
              style={{ background: value }}
            />
          ))}
        </RadioGroup.Root>
        <input
          type="color"
          aria-label={t("accents.other")}
          title={t("accents.other")}
          value={color || "#ffffff"}
          onChange={(e) => pick(e.target.value)}
          className={`size-7 cursor-pointer appearance-none overflow-hidden rounded-full border border-hairline-control bg-[conic-gradient(red,yellow,lime,cyan,blue,magenta,red)] outline-offset-3 [&::-webkit-color-swatch]:opacity-0 ${
            other ? "outline-2 outline-fg-primary" : ""
          }`}
        />
      </div>
    </Row>
  );
}

/** The size changes once the handle is let go: while it moves, the page growing under the pointer would move it again. */
function ScaleRow() {
  const { t } = useTranslation();
  const save = useSave();
  const scale = clampScale(useSettings((s) => s.uiScale));
  const [shown, setShown] = useState(scale);
  useEffect(() => setShown(scale), [scale]);
  return (
    <Row title={t("settings.scale")}>
      <div className="flex items-center gap-4">
        <Slider
          label={t("settings.scale")}
          min={80}
          max={150}
          step={10}
          value={shown}
          text={`${shown}%`}
          onChange={setShown}
          onCommit={(uiScale) => save({ uiScale })}
        />
        <span className="w-12 text-right font-mono text-[12px] text-fg-secondary">{shown}%</span>
      </div>
    </Row>
  );
}

export function Appearance() {
  const { t } = useTranslation();
  const s = useSettings();
  const save = useSave();
  const lapSec = clampLap(s.glowLapSec);
  const glowStill = s.glow === "off" || s.glowMotion === "still";
  const pick = <T extends string>(keys: readonly T[], name: (key: T) => string) => keys.map((key) => [key, name(key)] as const);
  return (
    <>
      <section aria-label={t("settings.theme")}>
        <SectionTitle
          more={
            <Segmented
              label={t("settings.mode")}
              value={s.theme}
              options={pick(["dark", "light", "system"] as const, (x) => t(`settings.${x}`))}
              onChange={(theme) => save({ theme })}
            />
          }
        >
          {t("settings.theme")}
        </SectionTitle>
        <ThemeGrid />
      </section>
      <div className={`${columns} !gap-y-0 border-t border-hairline-subtle`}>
        <Row title={t("settings.glow")}>
          <Segmented
            label={t("settings.glow")}
            value={s.glow}
            options={pick(["off", "soft", "medium", "strong"] as const, (x) => t(`glow.${x}`))}
            onChange={(glow) => save({ glow })}
          />
        </Row>
        <Row title={t("settings.glowMotion")}>
          <Segmented
            label={t("settings.glowMotion")}
            value={s.glowMotion}
            disabled={s.glow === "off"}
            options={pick(["clouds", "lava", "still"] as const, (x) => t(`glowMotion.${x}`))}
            onChange={(glowMotion) => save({ glowMotion })}
          />
        </Row>
        <Row title={t("settings.glowLap")} disabled={glowStill}>
          <div className="flex items-center gap-4">
            <Slider
              label={t("settings.glowLap")}
              min={LAP.least}
              max={LAP.most}
              step={LAP.step}
              disabled={glowStill}
              value={lapSec}
              text={t("settings.seconds", { count: lapSec })}
              onChange={(glowLapSec) => save({ glowLapSec })}
            />
            <span className="w-16 text-right font-mono text-[12px] text-fg-secondary">{t("settings.seconds", { count: lapSec })}</span>
          </div>
        </Row>
        <Row title={t("settings.corners")}>
          <Segmented
            label={t("settings.corners")}
            value={s.corners}
            options={pick(["square", "slight", "medium", "round"] as const, (x) => t(`corners.${x}`))}
            onChange={(corners) => save({ corners })}
          />
        </Row>
        <Row title={t("settings.accent")}>
          <Segmented
            label={t("settings.accent")}
            value={s.accentMode}
            options={[
              ["fixed", t("settings.fixed")],
              ["album", t("settings.album")],
              ["custom", t("settings.own")],
            ]}
            onChange={(accentMode) => save({ accentMode, ...(accentMode === "custom" && !s.accentColor && { accentColor: ACCENTS.orange }) })}
          />
        </Row>
        <OwnAccent />
        <Row title={t("settings.seekStyle")}>
          <Segmented
            label={t("settings.seekStyle")}
            value={s.seekStyle}
            options={pick(["wave", "still", "line"] as const, (x) => t(`settings.${x}`))}
            onChange={(seekStyle) => save({ seekStyle })}
          />
        </Row>
        <Row title={t("settings.volumeStyle")}>
          <Segmented
            label={t("settings.volumeStyle")}
            value={s.volumeStyle}
            options={pick(["knob", "bar"] as const, (x) => t(`settings.${x}`))}
            onChange={(volumeStyle) => save({ volumeStyle })}
          />
        </Row>
        <SwitchRow label={t("settings.edgeLight")} checked={!s.edgeLightOff} onChange={(on) => save({ edgeLightOff: !on })} />
        <Toggle name="compact" label={t("settings.compact")} />
        <Row title={t("settings.font")}>
          <select aria-label={t("settings.font")} className={select} value={s.font} onChange={(e) => save({ font: e.target.value })}>
            {FONTS.map((font) => (
              <option key={font} value={font}>
                {font || "Bricolage Grotesque"}
              </option>
            ))}
          </select>
        </Row>
        <ThemeFileRow />
        <ScaleRow />
      </div>
    </>
  );
}
