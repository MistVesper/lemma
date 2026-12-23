import { describe, expect, it } from "vitest";

import type { Failure } from "@/gen/wire/Failure";
import type { Message } from "@/gen/wire/Message";
import type { MessageRole } from "@/gen/wire/MessageRole";
import { i18n } from "@/i18n";
import { wireMessage } from "@/testing/wire";

import { buildSessionTree, countSessionPaths } from "./session-tree";

const t = i18n.t;

const msg = (
    id: string,
    role: MessageRole,
    patch: {
        parentId?: string;
        content?: string;
        createdAtMs?: number;
        label?: string;
        failure?: Failure;
        model?: string;
    } = {},
): Message =>
    wireMessage({
        id,
        role,
        status: patch.failure === undefined ? "done" : "error",
        ...(role === "assistant"
            ? { providerId: "p1", model: patch.model ?? "m1" }
            : {}),
        blocks:
            patch.content === undefined || patch.content === ""
                ? []
                : [{ case: "text", value: patch.content }],
        ...(patch.failure === undefined ? {} : { failure: patch.failure }),
        ...(patch.parentId === undefined ? {} : { parentId: patch.parentId }),
        ...(patch.label === undefined ? {} : { label: patch.label }),
        ...(patch.createdAtMs === undefined
            ? {}
            : { createdAt: patch.createdAtMs }),
    });

const timedOut: Failure = {
    reason: "provider_timeout",
    detail: "upstream 504",
};

describe("buildSessionTree", () => {
    it("returns empty tree for empty messages", () => {
        expect(countSessionPaths([])).toBe(0);
        expect(buildSessionTree([], undefined, t)).toEqual({
            rows: [],
            pathCount: 0,
        });
    });

    it("collapses assistant-tool-assistant chains and formats TreePaneRow metadata", () => {
        const atMs = new Date(2026, 9, 31, 8, 9).getTime();
        const messages = [
            msg("u1", "user", { content: "read a", createdAtMs: atMs }),
            msg("a1", "assistant", { parentId: "u1", content: "" }),
            msg("t1", "tool", { parentId: "a1", content: "A" }),
            msg("t2", "tool", { parentId: "t1", content: "B" }),
            msg("a2", "assistant", {
                parentId: "t2",
                content: "Done reading.",
                label: "settled",
            }),
        ];

        const tree = buildSessionTree(messages, "a2", t);

        expect(tree.pathCount).toBe(1);
        expect(tree.rows).toEqual([
            {
                id: "u1",
                kind: "question",
                title: "read a",
                label: undefined,
                meta: "08:09",
                rails: [],
                hasTopSpine: false,
                onPath: true,
                isLeaf: false,
            },
            {
                id: "a2",
                kind: "answer",
                title: "Done reading.",
                label: "settled",
                meta: "m1",
                rails: [],
                hasTopSpine: true,
                onPath: true,
                isLeaf: true,
            },
        ]);
    });

    it("lays out fork rails with active-first sorting across branches and roots", () => {
        const messages = [
            msg("u0", "user", { content: "alt root" }),
            msg("u1", "user", { content: "main root" }),
            msg("a1", "assistant", { parentId: "u1", content: "reply 1" }),
            msg("t1", "tool", { parentId: "a1", content: "tool out" }),
            msg("u2a", "user", { parentId: "t1", content: "branch off" }),
            msg("a2a", "assistant", { parentId: "u2a", failure: timedOut }),
            msg("u2c", "user", { parentId: "t1", content: "branch off 2" }),
            msg("u2b", "user", { parentId: "t1", content: "branch active" }),
            msg("a2b", "assistant", {
                parentId: "u2b",
                content: "active leaf",
            }),
        ];

        const tree = buildSessionTree(messages, "a2b", t);

        expect(tree.pathCount).toBe(4);
        expect(countSessionPaths(messages)).toBe(4);
        expect(
            tree.rows.map((r) => ({
                id: r.id,
                rails: r.rails,
                top: r.hasTopSpine,
                onPath: r.onPath,
                leaf: r.isLeaf,
            })),
        ).toEqual([
            { id: "u1", rails: ["tee"], top: false, onPath: true, leaf: false },
            { id: "t1", rails: ["bar"], top: true, onPath: true, leaf: false },
            {
                id: "u2b",
                rails: ["bar", "tee"],
                top: false,
                onPath: true,
                leaf: false,
            },
            {
                id: "a2b",
                rails: ["bar", "bar"],
                top: true,
                onPath: true,
                leaf: true,
            },
            {
                id: "u2a",
                rails: ["bar", "tee"],
                top: false,
                onPath: false,
                leaf: false,
            },
            {
                id: "a2a",
                rails: ["bar", "bar"],
                top: true,
                onPath: false,
                leaf: true,
            },
            {
                id: "u2c",
                rails: ["bar", "tee"],
                top: false,
                onPath: false,
                leaf: true,
            },
            { id: "u0", rails: ["tee"], top: false, onPath: false, leaf: true },
        ]);
    });

    it("falls back to clock times without a model and keeps dangling and orphan nodes", () => {
        const atMs = new Date(2026, 9, 31, 9, 4).getTime();
        const messages = [
            msg("d1", "user", {
                parentId: "missing",
                content: "dangling",
                createdAtMs: atMs,
            }),
            wireMessage({
                id: "a1",
                role: "assistant",
                parentId: "d1",
                createdAt: atMs,
            }),
            msg("t1", "tool", { parentId: "a1", content: "" }),
        ];
        const tree = buildSessionTree(messages, "t1", t);
        expect(tree.rows.map((r) => [r.id, r.title, r.meta])).toEqual([
            ["d1", "dangling", "09:04"],
            ["t1", "", "09:04"],
        ]);

        const orphanTool = [msg("t0", "tool", { content: "orphan" })];
        const orphanTree = buildSessionTree(orphanTool, undefined, t);
        expect(orphanTree.rows[0]?.id).toBe("t0");
    });

    it("titles a failed reply without text with its localized failure text", () => {
        const messages = [
            msg("u1", "user", { content: "ask" }),
            msg("a1", "assistant", { parentId: "u1", failure: timedOut }),
        ];

        const tree = buildSessionTree(messages, "a1", t);

        expect(tree.rows.at(-1)).toMatchObject({
            id: "a1",
            kind: "answer",
            title: t("failure.reason.providerTimeout"),
        });
    });
});
