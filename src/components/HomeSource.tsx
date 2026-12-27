/** In the title bar: whose suggestions Home shows, how Spotify is doing, and the Private session. */
import { useQueryClient } from "@tanstack/react-query";
import { DropdownMenu } from "radix-ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import CheckIcon from "../assets/icons/check.svg?react";
import DownIcon from "../assets/icons/chevron-down.svg?react";
import LockIcon from "../assets/icons/lock.svg?react";
import RefreshIcon from "../assets/icons/refresh.svg?react";
import SpotifyIcon from "../assets/icons/spotify-link.svg?react";
import UserIcon from "../assets/icons/user.svg?react";
import YoutubeIcon from "../assets/icons/youtube-source.svg?react";
import { api, toApiError, type SpotifyStatus } from "../lib/api";
import { setSpotifyStatus, useHomeSource, useSpotifyStatus, type HomeSource as Source } from "../lib/homeSource";
import { updateSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { usePrivateSession } from "./History";
import { REASONS } from "./Spotify";
import { menuContent, menuItem, menuLine, menuPadding } from "./ui";

const NAMES: Record<Source, string> = { youtube: "YouTube Music", spotify: "Spotify" };
const ICONS = { youtube: YoutubeIcon, spotify: SpotifyIcon };

/** What is worth saying beside the source, if anything. */
function noteOf(status: SpotifyStatus | null | undefined) {
  if (!status) return null;
  const { running, error } = status.sync;
  if (error === "signed_out") return "homeSource.ended";
  if (!status.signedIn) return null;
  if (running) return "homeSource.syncing";
  return error === "network" ? "homeSource.offline" : null;
}

export function HomeSource() {
  const { t, i18n } = useTranslation();
  const client = useQueryClient();
  const status = useSpotifyStatus();
  const source = useHomeSource() ?? "youtube";
  const { on: isPrivate, set: setPrivate } = usePrivateSession();
  const [busy, setBusy] = useState(false);

  const change = async (call: () => Promise<SpotifyStatus>) => {
    setBusy(true);
    try {
      setSpotifyStatus(client, await call());
    } catch (error) {
      const { code } = toApiError(error);
      toast(t(REASONS[code] ?? `error.${code}`), "error");
    } finally {
      setBusy(false);
    }
  };

  const note = noteOf(status);
  const Icon = ICONS[source];
  const beside = note ? t(note) : source === "spotify" ? status?.name : "";
  const signedIn = !!status?.signedIn;
  const sync = status?.sync;
  const problem = sync?.error && !sync.running ? t(sync.error === "invalid_input" ? "spotify.size" : (REASONS[sync.error] ?? `error.${sync.error}`)) : "";
  const synced = sync?.running
    ? t("spotify.reading")
    : sync?.syncedAt
      ? t("spotify.synced", { at: new Date(sync.syncedAt).toLocaleTimeString(i18n.language, { timeStyle: "short" }) })
      : "";
  return (
    <DropdownMenu.Root>
      <DropdownMenu.Trigger
        aria-label={[t("homeSource.title"), NAMES[source], beside].filter(Boolean).join(" · ")}
        title={t("homeSource.title")}
        className="ml-2 flex h-8 min-w-0 items-center gap-2 rounded-full border border-hairline-control px-3 font-mono text-[11px] font-medium tracking-[0.08em] text-fg-secondary uppercase hover:bg-overlay-hover hover:text-fg-primary data-[state=open]:bg-overlay-hover data-[state=open]:text-fg-primary"
      >
        <Icon aria-hidden className="size-3.5 shrink-0" />
        <span className="shrink-0">{NAMES[source]}</span>
        {beside && <span className={`min-w-0 max-w-56 truncate ${note ? "text-accent" : ""}`}>· {beside}</span>}
        <DownIcon aria-hidden className="size-3 shrink-0" />
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        {/* Above the title bar it hangs from. */}
        <DropdownMenu.Content align="start" sideOffset={6} collisionPadding={menuPadding} className={`${menuContent} !z-70 w-80`}>
          <DropdownMenu.Label className="px-3 pt-1.5 pb-1 text-[12px] text-fg-secondary">{t("homeSource.title")}</DropdownMenu.Label>
          <DropdownMenu.RadioGroup value={source} onValueChange={(next) => void updateSettings({ homeSource: next as Source })}>
            {(["youtube", "spotify"] as const).map((name) => {
              const Mark = ICONS[name];
              // Until it is signed in to, Spotify is only offered below.
              return (
                (name === "youtube" || signedIn) && (
                  <DropdownMenu.RadioItem key={name} value={name} className={menuItem}>
                    <Mark aria-hidden className="size-4 shrink-0" />
                    <span className="min-w-0 flex-1 truncate">{NAMES[name]}</span>
                    <DropdownMenu.ItemIndicator>
                      <CheckIcon aria-hidden className="size-4 text-accent" />
                    </DropdownMenu.ItemIndicator>
                  </DropdownMenu.RadioItem>
                )
              );
            })}
          </DropdownMenu.RadioGroup>
          <DropdownMenu.Separator className={menuLine} />
          {(signedIn || problem) && (
            <DropdownMenu.Label className="px-3 py-1.5 text-[13px]">
              {signedIn && <span className="block truncate font-semibold">{t("spotify.signedIn", { name: status!.name })}</span>}
              {signedIn && synced && <span className="block text-fg-secondary">{synced}</span>}
              {problem && <span className="block text-status-error">{problem}</span>}
            </DropdownMenu.Label>
          )}
          {signedIn ? (
            <DropdownMenu.Item className={menuItem} disabled={busy || sync?.running} onSelect={() => void change(api.spotifySync)}>
              <RefreshIcon aria-hidden className="size-4" />
              {t("spotify.sync")}
            </DropdownMenu.Item>
          ) : (
            <DropdownMenu.Item className={`${menuItem} !h-auto min-h-9 py-1.5`} disabled={busy || !status?.supported} onSelect={() => void change(api.spotifySignIn)}>
              <SpotifyIcon aria-hidden className="size-4 shrink-0" />
              <span>
                {t("spotify.signIn")}
                {status && !status.supported && <span className="block text-[12px]">{t("spotify.needsWindows")}</span>}
              </span>
            </DropdownMenu.Item>
          )}
          {/* The title bar is outside the router, which follows the address. */}
          <DropdownMenu.Item className={menuItem} onSelect={() => void (window.location.hash = "#/settings/accounts")}>
            <UserIcon aria-hidden className="size-4" />
            {t("homeSource.manage")}
          </DropdownMenu.Item>
          <DropdownMenu.Separator className={menuLine} />
          <DropdownMenu.CheckboxItem className={menuItem} checked={isPrivate} onCheckedChange={(on) => setPrivate(on)}>
            <LockIcon aria-hidden className="size-4" />
            <span className="flex-1">{t("history.private")}</span>
            <DropdownMenu.ItemIndicator>
              <CheckIcon aria-hidden className="size-4 text-accent" />
            </DropdownMenu.ItemIndicator>
          </DropdownMenu.CheckboxItem>
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}
