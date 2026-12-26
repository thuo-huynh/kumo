import { resolve } from "node:path";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";
import svgr from "vite-plugin-svgr";

// Vercel says where the site lives; pictures for shared links need the full address.
const home = process.env.VERCEL_PROJECT_PRODUCTION_URL;
process.env.VITE_SITE_URL ??= home ? `https://${home}` : "http://localhost:1430";

/** Answers the board's requests from a database in this process, so working on the site needs no account. */
function localBoard(): Plugin {
  return {
    name: "local-board",
    apply: "serve",
    async configureServer(server) {
      if (process.env.VITE_SUPABASE_URL) return;
      const { openDatabase } = await import("./dev/database.ts");
      const { db, rpc } = await openDatabase();
      const { SAMPLES } = await import("./dev/samples.ts");
      await db.exec(SAMPLES);
      server.middlewares.use("/rest/v1/rpc/", async (req, res) => {
        let text = "";
        for await (const part of req) text += part;
        const { status, body } = await rpc((req.url ?? "").slice(1), JSON.parse(text || "{}"));
        res.writeHead(status, { "content-type": "application/json" }).end(JSON.stringify(body));
      });
    },
  };
}

/** Both pages have an address without a slash at the end, as on Vercel (`cleanUrls`). */
const cleanUrls: Plugin = {
  name: "clean-urls",
  configureServer: ({ middlewares }) =>
    void middlewares.use((req, _res, next) => {
      req.url = req.url?.replace(/^\/gop-y(?=$|\?)/, "/gop-y/index.html");
      next();
    }),
};

export default defineConfig({
  root: import.meta.dirname,
  plugins: [react(), svgr({ include: "**/*.svg?react" }), cleanUrls, localBoard()],
  server: { port: 1430, strictPort: true, fs: { allow: [".."] } },
  build: {
    target: "es2022",
    rollupOptions: { input: { home: resolve(import.meta.dirname, "index.html"), feedback: resolve(import.meta.dirname, "gop-y/index.html") } },
  },
});
