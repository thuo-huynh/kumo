/** The proxy, and what is blocked from automatic playback. */
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { api, toApiError } from "../lib/api";
import { removeBlock, useBlocks } from "../lib/blocks";
import { updateSettings, useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { primaryButton, secondaryButton } from "./ui";

const fail = (t: (key: string) => string) => (error: unknown) => {
  const { code, message } = toApiError(error);
  toast(`${t(`error.${code}`)} ${message}`, "error");
};

export function Proxy() {
  const { t } = useTranslation();
  const saved = useSettings((s) => s.proxy);
  const [mode, setMode] = useState(saved === "" || saved === "direct" ? saved : "custom");
  const [address, setAddress] = useState(mode === "custom" ? saved : "");
  const value = mode === "custom" ? address.trim() : mode;

  const save = async () => {
    // Turning the proxy on or off changes how the app starts.
    const restart = (saved === "") !== (value === "");
    try {
      await updateSettings({ proxy: value });
      toast(t(restart ? "proxy.restart" : "proxy.saved"));
    } catch (error) {
      await updateSettings({ proxy: saved }).catch(() => {});
      fail(t)(error);
    }
  };

  return (
    <fieldset className="mt-3 max-w-xl">
      <legend className="sr-only">{t("proxy.title")}</legend>
      {(["", "direct", "custom"] as const).map((option) => (
        <label key={option || "system"} className="mt-2 flex items-center gap-2">
          <input
            type="radio"
            name="proxy"
            className="accent-(--k-accent-base)"
            checked={mode === option}
            onChange={() => setMode(option)}
          />
          {t(`proxy.${option || "system"}`)}
        </label>
      ))}
      {mode === "custom" && (
        <input
          aria-label={t("proxy.address")}
          placeholder="socks5://user:password@host:1080"
          value={address}
          onChange={(e) => setAddress(e.target.value)}
          className="mt-2 h-9 w-full rounded-control border border-hairline-control bg-bg-sunken px-3"
        />
      )}
      <div className="mt-3 flex gap-2">
        <button type="button" className={primaryButton} onClick={() => void save()}>
          {t("proxy.save")}
        </button>
        {mode !== "" && (
          <button
            type="button"
            className={secondaryButton}
            onClick={() => api.testProxy(value).then(() => toast(t("proxy.works")), fail(t))}
          >
            {t("proxy.test")}
          </button>
        )}
      </div>
    </fieldset>
  );
}

export function Blocked() {
  const { t, i18n } = useTranslation();
  const blocks = useBlocks((s) => s.blocks);
  return (
    <fieldset className="mt-4 max-w-md">
      <legend className="mb-1 font-semibold">{t("blocks.title")}</legend>
      {blocks.length === 0 && <p className="text-[13px] text-fg-secondary">{t("blocks.empty")}</p>}
      {blocks.map((block) => (
        <div key={`${block.kind}:${block.id}`} className="flex h-10 items-center justify-between gap-3">
          <span className="min-w-0 truncate">
            {block.name}
            <span className="ml-2 text-[13px] text-fg-secondary">
              {block.until == null
                ? t(`blocks.${block.kind}`)
                : t("blocks.until", { date: new Date(block.until).toLocaleDateString(i18n.language) })}
            </span>
          </span>
          <button
            type="button"
            className={secondaryButton}
            aria-label={t("blocks.remove", { name: block.name })}
            onClick={() => removeBlock(block).catch(fail(t))}
          >
            {t("blocks.allow")}
          </button>
        </div>
      ))}
    </fieldset>
  );
}
