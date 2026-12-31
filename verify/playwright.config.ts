// scripts/verify.sh runs this. Each flow leaves a trace, a recording and its captures as evidence.
import { createHash } from "node:crypto";
import { defineConfig } from "@playwright/test";

const evidence = `../${process.env.EVIDENCE_DIR ?? ".evidence"}`;
// Ports of this checkout's own, so that two checkouts can be verified at once.
const checkout = createHash("sha256").update(process.cwd()).digest("hex");
const port = 20_000 + (Number.parseInt(checkout.slice(0, 6), 16) % 10_000);
const at = (port: number) => `http://127.0.0.1:${port}`;
const atlas = port + 20_000;

export default defineConfig({
  testDir: ".",
  outputDir: `${evidence}/flows`,
  reporter: [["list"], ["html", { outputFolder: `${evidence}/report`, open: "never" }]],
  forbidOnly: true,
  // A flow that needs a second try is a flow nobody can trust. Wait for the thing instead.
  retries: 0,
  workers: 1,
  use: { colorScheme: "dark", trace: "on", video: "on", screenshot: "on" },
  projects: [
    { name: "example", testMatch: "example.spec.ts", use: { baseURL: at(port) } },
    // Real VMs take a while.
    { name: "atlas", testIgnore: "example.spec.ts", use: { baseURL: at(atlas) }, timeout: 90_000 },
  ],
  // Never reuse a server that is already running: a recording of an old build is not evidence.
  webServer: [
    {
      command: "./serve.sh example",
      env: { WEB_PORT: String(port), API_PORT: String(port + 10_000) },
      url: at(port),
      reuseExistingServer: false,
      timeout: 30_000,
    },
    {
      command: "./serve.sh atlas",
      env: { SERVER_PORT: String(atlas) },
      url: `${at(atlas)}/ready`,
      reuseExistingServer: false,
      // The first time it downloads the image that VMs start from.
      timeout: 180_000,
      gracefulShutdown: { signal: "SIGTERM", timeout: 15_000 },
    },
  ],
});
