// Parcours automatiques : l'interface de l'application Windows dans Chromium (voir README.md).
import { defineConfig } from "@playwright/test";

const PORT = 1422;

export default defineConfig({
  testDir: ".",
  testMatch: "*.parcours.js",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  reporter: process.env.CI ? [["list"], ["github"]] : "list",
  use: {
    baseURL: `http://localhost:${PORT}`,
    locale: "fr-FR",
    timezoneId: "Europe/Paris",
    viewport: { width: 1400, height: 900 },
    trace: "retain-on-failure",
  },
  webServer: {
    command: `npx vite --port ${PORT} --strictPort`,
    cwd: "..",
    url: `http://localhost:${PORT}`,
    reuseExistingServer: !process.env.CI,
  },
});
