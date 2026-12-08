import { defineConfig } from "vite";

// The dev and preview servers are for checks on the machine itself: loopback only, one fixed
// port, and no fallback to another port when it is taken. Never pass --host.
const local = { host: "127.0.0.1", port: 41573, strictPort: true };

export default defineConfig({
  // GitHub Pages serves a project repository under /<repository>/.
  base: "/maple-calculator/",
  server: local,
  preview: local,
});
