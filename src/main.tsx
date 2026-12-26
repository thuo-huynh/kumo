import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { RouterProvider } from "react-router";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { loadBlocks } from "./lib/blocks";
import { connectDownloads } from "./lib/downloads";
import { loadHeard } from "./lib/shows";
import { followLibrary } from "./lib/queries";
import "./lib/i18n";
import "./styles/index.css";
import pickerScrollbar from "./styles/picker-scrollbar.css?raw";
import { createRouter, Providers } from "./App";
import { connectNotifications, connectTaskbar, connectTaskbarButtons, connectTray } from "./player/media";
import { connectCast } from "./player/cast";
import { connectInvites } from "./player/invites";
import { connectJam } from "./player/jam";
import { connectRemote } from "./player/remote";
import { connectDiscord } from "./player/discord";
import { connectScrobble } from "./player/scrobble";
import { connectSpotify } from "./player/spotify";
import { connectSponsorBlock } from "./player/sponsor";
import { connectSystemControls } from "./player/systemControls";
import { output, usePlayer, useProgress } from "./player/store";
import { TitleBar } from "./components/TitleBar";
import { loadSettings } from "./stores/settings";

// As it is written: Lightning CSS does not know these selectors, and drops them from a build.
document.head.append(Object.assign(document.createElement("style"), { textContent: pickerScrollbar }));

const queryClient = new QueryClient({
  defaultOptions: { queries: { staleTime: 5 * 60 * 1000, refetchOnWindowFocus: false, retry: 1 } },
});

connectTaskbar({ usePlayer, useProgress });
connectTray({ usePlayer, useProgress });
connectTaskbarButtons({ usePlayer, useProgress });
connectNotifications({ usePlayer, useProgress });
connectSponsorBlock({ usePlayer, useProgress });
connectScrobble({ usePlayer, useProgress });
connectDiscord({ usePlayer, useProgress });
connectSystemControls({ usePlayer, useProgress });
connectRemote({ usePlayer, useProgress }, output);
connectCast({ usePlayer, useProgress }, output);
connectJam({ usePlayer, useProgress }, () => output.getPosition());
connectInvites();

void loadBlocks();
connectDownloads();
void loadHeard();
followLibrary(queryClient);
connectSpotify();

// Settings come first so the first render has the right Theme and language.
void loadSettings().then(() => {
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <QueryClientProvider client={queryClient}>
        <Providers>
          <div className="flex h-full flex-col">
            <TitleBar />
            <div className="min-h-0 flex-1">
              <RouterProvider router={createRouter()} />
            </div>
          </div>
        </Providers>
      </QueryClientProvider>
    </StrictMode>,
  );
});
