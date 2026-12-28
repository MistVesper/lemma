import { readFile } from "node:fs/promises";
import path from "node:path";
import { expect } from "@playwright/test";

import {
    addProvider,
    composer,
    MODEL_ID,
    openNewSession,
    openSession,
    replyParagraph,
    sendMessage,
    stopButton,
} from "../harness/client-page.ts";
import { test } from "../harness/journey-test.ts";
import {
    fullText,
    textAfterGate,
    textBeforeGate,
} from "../harness/reply-script.ts";
import { DATA_DIRECTORY } from "../harness/run-directory.ts";
import gatedReply from "../replies/gated-reply.json" with { type: "json" };
import plainReply from "../replies/plain-reply.json" with { type: "json" };
import stoppedReply from "../replies/stopped-reply.json" with { type: "json" };

const DRAFT = "Ask about the evening tide";

test.beforeEach(async ({ page, daemon, vendor }) => {
    await page.goto(daemon.url);
    await addProvider(page, vendor.baseUrl);
});

test("@feature:turn.send streams a reply and shows the same reply after a reload", async ({
    page,
    vendor,
    recorder,
}) => {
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

    const liveText = await recorder.step(
        page,
        "complete-reply",
        "Complete the reply",
        async () => {
            vendor.releaseGate("mid-reply");
            await expect(reply).toHaveText(fullText(gatedReply));
            await expect(stopButton(page)).toBeHidden();
            return reply.innerText();
        },
    );

    await recorder.step(
        page,
        "complete-and-reopen",
        "Reload, then reopen the session from the list",
        async () => {
            await page.reload();
            await expect(reply).toHaveText(liveText);
            await openNewSession(page);
            await expect(reply).toBeHidden();
            await openSession(page, gatedReply.prompt);
            await expect(reply).toHaveText(liveText);
        },
    );

    expect(vendor.requests).toHaveLength(1);
    expect(vendor.requests[0]).toMatchObject({ model: MODEL_ID, stream: true });
    expect(
        JSON.stringify(
            vendor.requests[0]?.messages.findLast(
                ({ role }) => role === "user",
            ),
        ),
    ).toContain(gatedReply.prompt);
});

test("@feature:turn.stop drops the upstream reply and keeps the session usable", async ({
    page,
    vendor,
    recorder,
}) => {
    const lateText = page.getByText(textAfterGate(stoppedReply).trim());

    await recorder.step(
        page,
        "stream-at-gate",
        "Stream the first half of the reply",
        async () => {
            await sendMessage(page, stoppedReply.prompt);
            await vendor.waitForGate("before-stop");
            await expect(
                replyParagraph(page, textBeforeGate(stoppedReply)),
            ).toBeVisible();
        },
    );

    await recorder.step(
        page,
        "stop-mid-stream",
        "Stop the running turn",
        async () => {
            await stopButton(page).click();
            await vendor.waitForDisconnect("before-stop");
            vendor.releaseGate("before-stop");
            await expect(page.getByText("Generation stopped")).toBeVisible();
            await expect(stopButton(page)).toBeHidden();
        },
    );

    await recorder.step(
        page,
        "send-after-stop",
        "Send the next message, then reload",
        async () => {
            await sendMessage(page, plainReply.prompt);
            await expect(
                replyParagraph(page, fullText(plainReply)),
            ).toBeVisible();
            await expect(stopButton(page)).toBeHidden();
            await expect(lateText).toBeHidden();
            await page.reload();
            await expect(
                replyParagraph(page, fullText(plainReply)),
            ).toBeVisible();
            await expect(page.getByText("Generation stopped")).toBeVisible();
            await expect(lateText).toBeHidden();
        },
    );
});

test("@feature:session.list keeps a turn streaming while another session is open", async ({
    page,
    vendor,
    recorder,
}) => {
    const reply = replyParagraph(page, textBeforeGate(gatedReply));

    await recorder.step(
        page,
        "stream-at-gate",
        "Stream the first half of the reply",
        async () => {
            await sendMessage(page, gatedReply.prompt);
            await vendor.waitForGate("mid-reply");
            await expect(reply).toBeVisible();
        },
    );

    await recorder.step(
        page,
        "stream-in-background-session",
        "Send a message in a new session meanwhile",
        async () => {
            await openNewSession(page);
            await sendMessage(page, plainReply.prompt);
            await expect(
                replyParagraph(page, fullText(plainReply)),
            ).toBeVisible();
            await expect(reply).toBeHidden();
        },
    );

    await recorder.step(
        page,
        "return-to-streamed-session",
        "Return to the first session and its complete reply",
        async () => {
            vendor.releaseGate("mid-reply");
            await openSession(page, gatedReply.prompt);
            await expect(reply).toHaveText(fullText(gatedReply));
            await expect(stopButton(page)).toBeHidden();
            await expect(
                replyParagraph(page, fullText(plainReply)),
            ).toBeHidden();
        },
    );
});

test("@feature:session.draft restores the reply and the unsent draft after a reload", async ({
    page,
    runDirectory,
    recorder,
}) => {
    await recorder.step(
        page,
        "complete-reply",
        "Complete the reply",
        async () => {
            await sendMessage(page, plainReply.prompt);
            await expect(
                replyParagraph(page, fullText(plainReply)),
            ).toBeVisible();
            await expect(stopButton(page)).toBeHidden();
        },
    );

    await recorder.step(
        page,
        "save-draft",
        "Type a draft until it is stored",
        async () => {
            await composer(page).fill(DRAFT);
            await expect
                .poll(() =>
                    readFile(
                        path.join(runDirectory, DATA_DIRECTORY, "drafts.json"),
                        "utf8",
                    ).catch(() => ""),
                )
                .toContain(DRAFT);
        },
    );

    await recorder.step(
        page,
        "restore-draft",
        "Reload and find the reply and the draft",
        async () => {
            await page.reload();
            await expect(
                replyParagraph(page, fullText(plainReply)),
            ).toBeVisible();
            await expect(composer(page)).toHaveValue(DRAFT);
        },
    );
});
