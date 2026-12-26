import { expect } from "@playwright/test";
import type { Locator, Page } from "@playwright/test";

/** ID of the model `addProvider` adds. */
export const MODEL_ID = "journey-model";

/** Adds a custom provider with one model at `baseUrl` through the settings. */
export async function addProvider(page: Page, baseUrl: string): Promise<void> {
    await page.getByRole("link", { name: "App settings" }).click();
    await page.getByRole("link", { name: "AI Providers" }).click();
    await page.getByRole("button", { name: "New provider" }).click();
    await page.getByLabel("Provider ID").fill("journey-vendor");
    await page.getByLabel("API key").fill("sk-journey");
    await page.getByLabel("Base URL").fill(baseUrl);
    await page.getByRole("button", { name: "Save and create" }).click();

    await page.getByRole("button", { name: "Add model" }).click();
    const modelField = page.getByRole("textbox", { name: "Add model" });
    await modelField.fill(MODEL_ID);
    await modelField.press("Enter");
    await expect(page.getByRole("group", { name: MODEL_ID })).toBeVisible();
    await page.getByRole("link", { name: "Back to sessions" }).click();
}

export function composer(page: Page): Locator {
    return page.getByRole("textbox", { name: "Type a message…" });
}

export async function sendMessage(page: Page, text: string): Promise<void> {
    await composer(page).fill(text);
    await page.getByRole("button", { name: "Send", exact: true }).click();
}

/** The paragraph of a reply that starts with `text`. */
export function replyParagraph(page: Page, text: string): Locator {
    return page.getByRole("paragraph").filter({ hasText: text });
}

/** The button stopping the running turn, shown while a turn runs. */
export function stopButton(page: Page): Locator {
    return page.getByRole("button", { name: "Stop", exact: true });
}

/**
 * Opens the home view, where the next message starts a new session. The URL
 * changes while the composer of the previous session is still shown, so this
 * waits for the wordmark of the home view.
 */
export async function openNewSession(page: Page): Promise<void> {
    await page
        .getByRole("button", { name: "New session", exact: true })
        .click();
    await expect(
        page.getByRole("main").getByRole("img", { name: "Lemma" }),
    ).toBeVisible();
}

/** Opens the listed session titled `title`, its first message. */
export async function openSession(page: Page, title: string): Promise<void> {
    await page.getByRole("button", { name: title }).click();
    await expect(page).toHaveURL(/\/sessions\//u);
}
