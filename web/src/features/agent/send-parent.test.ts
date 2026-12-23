import { expect, it } from "vitest";

import { resolveSendParent } from "./send-parent";

it("appends to an explicit parent before a rewind before the active leaf", () => {
    const rewind = { parentId: "a0" };

    expect(resolveSendParent("u1", rewind, "a1")).toEqual({
        branch: { case: "message", value: "u1" },
        targetParentId: "u1",
    });
    expect(resolveSendParent(undefined, rewind, "a1")).toEqual({
        branch: { case: "message", value: "a0" },
        targetParentId: "a0",
    });
    expect(resolveSendParent(undefined, null, "a1")).toEqual({
        branch: { case: "activeLeaf" },
        targetParentId: "a1",
    });
});

it("starts a new root for an empty explicit parent and a rewind to the root", () => {
    const root = { branch: { case: "root" }, targetParentId: undefined };

    expect(resolveSendParent("", null, "a1")).toEqual(root);
    expect(resolveSendParent(undefined, { parentId: undefined }, "a1")).toEqual(
        root,
    );
});
