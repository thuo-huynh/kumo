import { useTranslation } from "react-i18next";
import { Equalizer } from "../../components/Equalizer";
import { HeadphoneSettings } from "../../components/Headphones";
import { OutputSettings } from "../../components/Output";
import { Row, Segmented, select, Slider, SwitchRow } from "../../components/ui";
import type { Loudness, Settings } from "../../lib/api";
import { SPEEDS, speedOf } from "../../lib/speed";
import { useSettings } from "../../stores/settings";
import { columns, Section, Toggle, useSave } from "./common";

const ORDERS = ["lrclib", "youtubelrclib", "lrclibonly", "lrclibnetease", "neteaselrclib"] as const;

export function Playback() {
  const { t } = useTranslation();
  const s = useSettings();
  const save = useSave();
  const native = s.audioEngine === "native";
  const needsNative = native ? undefined : t("settings.needsNative");
  const fade = s.crossfadeSec ? t("settings.seconds", { count: s.crossfadeSec }) : t("settings.off");
  return (
    <div className={columns}>
      <Section title={t("settings.changing")}>
        <Row title={t("settings.crossfade")} hint={needsNative} disabled={!native}>
          <div className="flex items-center gap-4">
            <Slider
              label={t("settings.crossfade")}
              max={12}
              disabled={!native}
              value={s.crossfadeSec}
              text={fade}
              onChange={(crossfadeSec) => save({ crossfadeSec })}
            />
            <span className="w-14 text-right font-mono text-[12px] text-fg-secondary">{fade}</span>
          </div>
        </Row>
        <Toggle name="autoMix" label={t("settings.autoMix")} hint={needsNative} disabled={!native} />
        <Toggle name="sponsorBlock" label={t("settings.sponsorBlock")} />
      </Section>
      <Section title={t("settings.queue")}>
        <SwitchRow label={t("radio.autoplay")} checked={!s.autoplayOff} onChange={(on) => save({ autoplayOff: !on })} />
        <Toggle name="skipExplicit" label={t("settings.skipExplicit")} />
        <Row title={t("preview.setting")} hint={t("preview.hint")}>
          <Segmented
            label={t("preview.setting")}
            value={s.songPreview}
            options={(["hold", "menu", "off"] as const).map((how) => [how, t(`preview.${how}`)] as const)}
            onChange={(songPreview) => save({ songPreview })}
          />
        </Row>
      </Section>
      <Section title={t("settings.lyrics")}>
        <Row title={t("lyricsOrder.title")} hint={t("lyricsOrder.about")}>
          <select
            aria-label={t("lyricsOrder.title")}
            className={select}
            value={s.lyricsOrder}
            onChange={(e) => save({ lyricsOrder: e.target.value as Settings["lyricsOrder"] })}
          >
            {ORDERS.map((value) => (
              <option key={value} value={value}>
                {t(`lyricsOrder.${value}`)}
              </option>
            ))}
          </select>
        </Row>
        <SwitchRow
          label={t("lyrics.fit")}
          hint={t("lyrics.fitAbout")}
          checked={!s.lyricsFitOff}
          onChange={(on) => save({ lyricsFitOff: !on })}
        />
        <Toggle name="romanizeLyrics" label={t("settings.romanize")} />
      </Section>
      <Section title={t("settings.windows")}>
        <Toggle name="autostart" label={t("settings.autostart")} />
        <Toggle name="startHidden" label={t("settings.startHidden")} disabled={!s.autostart} />
        <Toggle name="closeToTray" label={t("settings.closeToTray")} />
        <Toggle name="trayMono" label={t("settings.trayMono")} hint={t("settings.trayMonoHint")} />
        <Toggle name="notifyTrackChange" label={t("settings.notify")} />
        <Row title={t("settings.language")}>
          <Segmented
            label={t("settings.language")}
            value={s.language}
            options={[
              ["vi", "Tiếng Việt"],
              ["en", "English"],
            ]}
            onChange={(language) => save({ language })}
          />
        </Row>
      </Section>
    </div>
  );
}

const LOUDNESS = ["off", "quiet", "normal", "loud", "veryLoud"] as const;

export function Sound() {
  const { t } = useTranslation();
  const s = useSettings();
  const save = useSave();
  const native = s.audioEngine === "native";
  return (
    <div className={columns}>
      <Section title={t("equalizer.title")}>
        <Equalizer />
      </Section>
      <Section title={t("settings.output")}>
        <Row title={t("settings.audioEngine")} hint={t("settings.engineHint")}>
          <Segmented
            label={t("settings.audioEngine")}
            value={s.audioEngine}
            options={[
              ["webview", t("settings.engineWebview")],
              ["native", t("settings.engineNative")],
            ]}
            onChange={(audioEngine) => save({ audioEngine })}
          />
        </Row>
        <Row title={t("settings.loudness")} hint={native ? undefined : t("sound.nativeOnly")} disabled={!native}>
          <Segmented
            label={t("settings.loudness")}
            disabled={!native}
            value={s.normalize ? s.loudness : "off"}
            options={LOUDNESS.map((level) => [level, t(`loudness.${level}`)] as const)}
            onChange={(level) => save(level === "off" ? { normalize: false } : { normalize: true, loudness: level as Loudness })}
          />
        </Row>
        <OutputSettings />
        <Row title={t("settings.speed")}>
          <select
            aria-label={t("settings.speed")}
            className={select}
            value={s.playbackSpeed || 100}
            onChange={(e) => save({ playbackSpeed: Number(e.target.value) })}
          >
            {SPEEDS.map((percent) => (
              <option key={percent} value={percent}>
                {speedOf(percent)}×
              </option>
            ))}
          </select>
        </Row>
      </Section>
      <Section title={t("settings.headphones")}>
        <HeadphoneSettings />
      </Section>
    </div>
  );
}
