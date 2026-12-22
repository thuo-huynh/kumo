/** The codec and bitrate of the stream in use, as far as its source says. */
import { useTranslation } from "react-i18next";
import { usePlayer } from "../player/store";

function codecName(mimeType: string) {
  const codec = /codecs="?([^",;]+)/.exec(mimeType)?.[1];
  if (!codec) return undefined;
  if (codec.startsWith("mp4a")) return "AAC";
  return codec === "opus" ? "Opus" : codec.toUpperCase();
}

export function CodecBadge() {
  const { t } = useTranslation();
  const stream = usePlayer((s) => s.stream);
  if (!stream) return null;
  const text = [codecName(stream.mimeType), stream.bitrate && `${Math.round(stream.bitrate / 1000)} kbps`]
    .filter(Boolean)
    .join(" ");
  if (!text) return null;
  const miss = stream.max && stream.max !== "max" ? stream.max : undefined;
  return (
    <span
      data-testid="codec-badge"
      title={miss && t(`premium.${miss}`)}
      className="rounded-control border border-hairline-subtle px-1.5 font-mono text-[11px] whitespace-nowrap text-fg-tertiary"
    >
      {stream.max === "max" ? `MAX · ${text}` : miss ? `${text} · ${t("premium.notMax")}` : text}
    </span>
  );
}
