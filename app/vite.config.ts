import { defineConfig, type Plugin } from "vite";

// the reading pages and the agents' pages are pages of their own, addressed by what they show: /read/<book>/<lang> and
// /agents/<name>. In production the worker serves read.html and agent.html for those addresses; here vite does.
const pages: Plugin = {
  name: "utterfly-pages",
  configureServer(server) {
    server.middlewares.use((req, _res, next) => {
      const path = (req.url || "").split("?")[0];
      if (path === "/read" || path.startsWith("/read/")) req.url = "/read.html";
      else if (/^\/agents\/[^/]+/.test(path)) req.url = "/agent.html";
      next();
    });
  },
};

// vite bundles the site; the worker (wrangler dev on 8791) answers /api and /mcp
export default defineConfig({
  plugins: [pages],
  build: { outDir: "dist", emptyOutDir: true, rollupOptions: { input: { index: "index.html", read: "read.html", agent: "agent.html" } } },
  server: { port: 8793, strictPort: true, proxy: { "/api": "http://localhost:8791", "/mcp": "http://localhost:8791" } },
});
