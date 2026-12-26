import { defineConfig } from "@playwright/test";

export default defineConfig({
    testDir: "journeys",
    globalSetup: "./harness/global-setup.ts",
    timeout: 60_000,
    expect: { timeout: 15_000 },
    retries: 0,
    workers: 1,
    reporter: [["list"], ["html", { open: "never" }]],
    use: { actionTimeout: 15_000, locale: "en-US", trace: "retain-on-failure" },
});
