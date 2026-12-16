import { expect, it } from "vitest";

import { groupTurns } from "./active-path";
import { prepareNewTurn, prepareResumedTurn } from "./prepared-turn";
import type { UiMessage } from "./ui-message";

const msg = (
    id: string,
    role: UiMessage["role"],
    patch: Partial<UiMessage> = {},
): UiMessage => ({
    id,
    role,
    blocks: [],
    content: "",
    thinking: "",
    status: "done",
    providerId: role === "assistant" ? "p1" : "",
    model: role === "assistant" ? "m1" : "",
    toolCalls: [],
    ...patch,
});

it("separates baseSettledTurns from liveTurn and strips active turn subtree", () => {
    const u0 = msg("u0", "user", { content: "prev" });
    const u1 = msg("u1", "user", {
        parentId: "u0",
        content: "live",
        createdAtMs: 1_700_000_000_000,
    });
    const a1 = msg("a1", "assistant", { parentId: "u1", content: "step 1" });
    const t1 = msg("t1", "tool", { parentId: "a1", content: "res" });

    const resumed = prepareResumedTurn([u0, u1, a1, t1], "u1");
    expect(resumed.preTree.map((m) => m.id)).toEqual(["u0"]);
    expect(resumed.baseSettledTurns).toHaveLength(1);
    expect(resumed.patch.settledTurns).toBe(resumed.baseSettledTurns);
    expect(resumed.patch.liveTurn?.id).toBe("u1");
    expect(resumed.patch.streaming).toBe(true);
    expect(resumed.patch.turnStartedAtMs).toBe(1_700_000_000_000);

    const missingUser = prepareResumedTurn([u0], "u-missing", "u0");
    expect(missingUser.userPlaceholderId).toBe("u-missing");
    expect(missingUser.baseSettledTurns).toHaveLength(1);
    expect(missingUser.providerId).toBe("");

    const baseTurns = groupTurns([u0]);
    const created = prepareNewTurn([u0], "u0", baseTurns, "p1", "m1", "next");
    expect(created.patch.settledTurns).toBe(baseTurns);
    expect(created.patch.liveTurn?.userMessage.content).toBe("next");
});
