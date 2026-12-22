import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { RouterProvider } from "react-router";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import "./lib/i18n";
import "./styles/index.css";
import { createRouter, Providers } from "./App";
import { loadSettings } from "./stores/settings";

const queryClient = new QueryClient({
  defaultOptions: { queries: { staleTime: 5 * 60 * 1000, refetchOnWindowFocus: false, retry: 1 } },
});

// Settings come first so the first render has the right Theme and language.
void loadSettings().then(() => {
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <QueryClientProvider client={queryClient}>
        <Providers>
          <RouterProvider router={createRouter()} />
        </Providers>
      </QueryClientProvider>
    </StrictMode>,
  );
});
