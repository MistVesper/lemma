import { expect, it } from "vitest";

import { nonEmptyId, resolveSendParent } from "./send-parent";

it("normalizes empty ids and resolves SendInputRequest branch targets", () => {
    expect(nonEmptyId(undefined)).toBeUndefined();
    expect(nonEmptyId("")).toBeUndefined();
    expect(nonEmptyId("id-1")).toBe("id-1");

    expect(resolveSendParent(undefined, null, "a1")).toEqual({
        branch: undefined,
        targetParentId: "a1",
    });
    expect(resolveSendParent("", null, "a1")).toEqual({
        branch: { case: "fromRoot", value: true },
        targetParentId: undefined,
    });
    expect(resolveSendParent("u1", null, "a1")).toEqual({
        branch: { case: "parentMessageId", value: "u1" },
        targetParentId: "u1",
    });
    expect(resolveSendParent(undefined, { parentId: undefined }, "a1")).toEqual(
        {
            branch: { case: "fromRoot", value: true },
            targetParentId: undefined,
        },
    );
    expect(resolveSendParent(undefined, { parentId: "a0" }, "a1")).toEqual({
        branch: { case: "parentMessageId", value: "a0" },
        targetParentId: "a0",
    });
});
