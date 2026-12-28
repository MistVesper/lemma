import { readFile } from "node:fs/promises";
import path from "node:path";
import { expect } from "@playwright/test";

import {
    addProvider,
    composer,
    openSession,
    replyParagraph,
    sendMessage,
    stopButton,
} from "../harness/client-page.ts";
import { test } from "../harness/journey-test.ts";
import { fullText, textBeforeGate } from "../harness/reply-script.ts";
import gatedReply from "../replies/gated-reply.json" with { type: "json" };
import plainReply from "../replies/plain-reply.json" with { type: "json" };

const DRAFT = "Ask about the evening tide";

test("@feature:turn.send streams a reply over the engine port", async ({
    desktop,
    vendor,
    recorder,
}) => {
    const { page } = await desktop.launch();
    await expect(page).toHaveURL("app://lemma/");
    await addProvider(page, vendor.baseUrl);
    const reply = replyParagraph(page, textBeforeGate(gatedReply));

    await recorder.step(
        page,
        "stream-at-gate",
        "Stream the first half of the reply",
        async () => {
            await sendMessage(page, gatedReply.prompt);
            await vendor.waitForGate("mid-reply");
            await expect(reply).toHaveText(textBeforeGate(gatedReply));
            await expect(stopButton(page)).toBeVisible();
        },
    );

    await recorder.step(
        page,
        "complete-reply",
        "Complete the reply",
        async () => {
            vendor.releaseGate("mid-reply");
            await expect(reply).toHaveText(fullText(gatedReply));
            await expect(stopButton(page)).toBeHidden();
        },
    );
});

test("@feature:session.draft restores the reply and the unsent draft after a relaunch", async ({
    desktop,
    vendor,
    recorder,
}) => {
    const first = await desktop.launch();
    await addProvider(first.page, vendor.baseUrl);
    await recorder.step(
        first.page,
        "complete-reply",
        "Complete the reply",
        async () => {
            await sendMessage(first.page, plainReply.prompt);
            await expect(
                replyParagraph(first.page, fullText(plainReply)),
            ).toBeVisible();
            await expect(stopButton(first.page)).toBeHidden();
        },
    );

    await recorder.step(
        first.page,
        "save-draft",
        "Type a draft until it is stored",
        async () => {
            await composer(first.page).fill(DRAFT);
            await expect
                .poll(() =>
                    readFile(
                        path.join(desktop.userData, "drafts.json"),
                        "utf8",
                    ).catch(() => ""),
                )
                .toContain(DRAFT);
        },
    );
    await first.quit();

    const second = await desktop.launch();
    await recorder.step(
        second.page,
        "restore-draft",
        "Relaunch and find the reply and the draft",
        async () => {
            await openSession(second.page, plainReply.prompt);
            await expect(
                replyParagraph(second.page, fullText(plainReply)),
            ).toBeVisible();
            await expect(composer(second.page)).toHaveValue(DRAFT);
        },
    );
});
