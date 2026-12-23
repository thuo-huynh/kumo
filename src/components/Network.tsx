/** The proxy, and what is blocked from automatic playback. */
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { api } from "../lib/api";
import { removeBlock, useBlocks } from "../lib/blocks";
import { useFail } from "../lib/useFail";
import { updateSettings, useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { input, Row, Segmented, smallButton } from "./ui";

export function Proxy() {
  const { t } = useTranslation();
  const saved = useSettings((s) => s.proxy);
  const [mode, setMode] = useState(saved === "" || saved === "direct" ? saved || "system" : "custom");
  const [address, setAddress] = useState(mode === "custom" ? saved : "");
  const value = mode === "custom" ? address.trim() : mode === "system" ? "" : mode;
  const fail = useFail(true);

  const save = async () => {
    // Turning the proxy on or off changes how the app starts.
    const restart = (saved === "") !== (value === "");
    try {
      await updateSettings({ proxy: value });
      toast(t(restart ? "proxy.restart" : "proxy.saved"));
    } catch (error) {
      await updateSettings({ proxy: saved }).catch(() => {});
      fail(error);
    }
  };

  return (
    <>
      <Row title={t("proxy.title")}>
        <Segmented
          label={t("proxy.title")}
          value={mode}
          options={(["system", "direct", "custom"] as const).map((x) => [x, t(`proxy.${x}`)] as const)}
          onChange={setMode}
        />
      </Row>
      <div className="flex flex-wrap items-center gap-2.5 border-b border-hairline-subtle py-3">
        {mode === "custom" && (
          <input
            aria-label={t("proxy.address")}
            placeholder="socks5://user:password@host:1080"
            value={address}
            onChange={(e) => setAddress(e.target.value)}
            className={`min-w-60 flex-1 ${input}`}
          />
        )}
        {mode !== "system" && (
          <button type="button" className={smallButton} onClick={() => api.testProxy(value).then(() => toast(t("proxy.works")), fail)}>
            {t("proxy.test")}
          </button>
        )}
        <button type="button" className={smallButton} disabled={value === saved} onClick={() => void save()}>
          {t("proxy.save")}
        </button>
      </div>
    </>
  );
}

export function Blocked() {
  const { t, i18n } = useTranslation();
  const blocks = useBlocks((s) => s.blocks);
  const fail = useFail(true);
  return (
    <>
      <Row title={t("blocks.title")} hint={blocks.length === 0 ? t("blocks.empty") : undefined} />
      {blocks.map((block) => (
        <Row
          key={`${block.kind}:${block.id}`}
          title={block.name}
          hint={
            block.until == null
              ? t(`blocks.${block.kind}`)
              : t("blocks.until", { date: new Date(block.until).toLocaleDateString(i18n.language) })
          }
        >
          <button
            type="button"
            className={smallButton}
            aria-label={t("blocks.remove", { name: block.name })}
            onClick={() => removeBlock(block).catch(fail)}
          >
            {t("blocks.allow")}
          </button>
        </Row>
      ))}
    </>
  );
}
