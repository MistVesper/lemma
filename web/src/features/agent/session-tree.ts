import type { Timestamp } from "@bufbuild/protobuf/wkt";
import type { TFunction } from "i18next";

import { MessageRole, MessageStatus } from "@/gen/lemma/v1/session_pb";
import type { Message } from "@/gen/lemma/v1/session_pb";
import { failureText } from "@/i18n/failure-text";
import { formatClockTime } from "@/ui";

import { resolveActivePath } from "./conversation";
import { epochMs, messageText } from "./message-text";

type TreeRailSegment = "tee" | "bar" | "empty";

/** One node of the session branch tree with its rail geometry. */
export interface SessionTreeRow {
    id: string;
    kind: "question" | "answer";
    title: string;
    label?: string | undefined;
    meta?: string | undefined;
    rails: TreeRailSegment[];
    hasTopSpine: boolean;
    onPath: boolean;
    isLeaf: boolean;
}

interface TreeNode {
    id: string;
    kind: "question" | "answer";
    title: string;
    label: string | undefined;
    meta: string | undefined;
    onPath: boolean;
    isLeaf: boolean;
    children: TreeNode[];
}

interface BuildContext {
    childrenByParent: ReadonlyMap<string | undefined, Message[]>;
    activeAncestors: ReadonlySet<string>;
    visited: Set<string>;
    t: TFunction;
}

/**
 * Fast `O(N)` leaf branch count over `allMessages` without allocating tree rows
 * while the tree drawer is closed.
 */
export function countSessionPaths(allMessages: readonly Message[]): number {
    if (allMessages.length === 0) {
        return 0;
    }
    const ids = new Set(allMessages.map((m) => m.id));
    const parents = new Set<string>();
    for (const item of allMessages) {
        if (item.parentId !== undefined && ids.has(item.parentId)) {
            parents.add(item.parentId);
        }
    }
    let leaves = 0;
    for (const id of ids) {
        if (!parents.has(id)) {
            leaves += 1;
        }
    }
    return leaves;
}

/**
 * Builds the collapsed, active-first, rail-annotated rows of the session branch
 * tree; a failed reply without text shows its localized failure text.
 */
export function buildSessionTree(
    allMessages: readonly Message[],
    activeLeafId: string | undefined,
    t: TFunction,
): { rows: SessionTreeRow[]; pathCount: number } {
    if (allMessages.length === 0) {
        return { rows: [], pathCount: 0 };
    }
    const activeAncestors = new Set(
        resolveActivePath(allMessages, [], activeLeafId).map((item) => item.id),
    );
    const roots = buildCollapsedRoots(allMessages, activeAncestors, t);
    const pathCount = countLeaves(roots);
    const rows: SessionTreeRow[] = [];

    const emitList = (
        nodes: TreeNode[],
        prefixRails: TreeRailSegment[],
        hasParent: boolean,
    ) => {
        const [only, second] = nodes;
        if (only === undefined) {
            return;
        }
        if (second === undefined) {
            rows.push({
                id: only.id,
                kind: only.kind,
                title: only.title,
                label: only.label,
                meta: only.meta,
                rails: prefixRails,
                hasTopSpine: hasParent,
                onPath: only.onPath,
                isLeaf: only.isLeaf,
            });
            emitList(only.children, prefixRails, true);
            return;
        }
        const last = nodes.length - 1;
        for (const [idx, child] of nodes.entries()) {
            rows.push({
                id: child.id,
                kind: child.kind,
                title: child.title,
                label: child.label,
                meta: child.meta,
                rails: [...prefixRails, "tee"],
                hasTopSpine: false,
                onPath: child.onPath,
                isLeaf: child.isLeaf,
            });
            emitList(
                child.children,
                [...prefixRails, idx === last ? "empty" : "bar"],
                true,
            );
        }
    };

    emitList(roots, [], false);
    return { rows, pathCount };
}

function buildCollapsedRoots(
    allMessages: readonly Message[],
    activeAncestors: ReadonlySet<string>,
    t: TFunction,
): TreeNode[] {
    const byId = new Map(allMessages.map((item) => [item.id, item]));
    const childrenByParent = new Map<string | undefined, Message[]>();
    for (const item of allMessages) {
        const key =
            item.parentId !== undefined && byId.has(item.parentId)
                ? item.parentId
                : undefined;
        const bucket = childrenByParent.get(key) ?? [];
        bucket.push(item);
        childrenByParent.set(key, bucket);
    }
    const ctx: BuildContext = {
        childrenByParent,
        activeAncestors,
        visited: new Set(),
        t,
    };
    return buildChildren(undefined, ctx);
}

function countLeaves(nodes: TreeNode[]): number {
    return nodes.reduce(
        (sum, node) => sum + (node.isLeaf ? 1 : countLeaves(node.children)),
        0,
    );
}

function buildChildren(
    parentId: string | undefined,
    ctx: BuildContext,
): TreeNode[] {
    const raw = (ctx.childrenByParent.get(parentId) ?? []).filter(
        (child) => !ctx.visited.has(child.id),
    );
    return raw
        .map((item) => buildLogicalNode(item, ctx))
        .toSorted((a, b) => (a.onPath === b.onPath ? 0 : a.onPath ? -1 : 1));
}

function buildLogicalNode(rawItem: Message, ctx: BuildContext): TreeNode {
    ctx.visited.add(rawItem.id);
    if (rawItem.role === MessageRole.USER) {
        const children = buildChildren(rawItem.id, ctx);
        return {
            id: rawItem.id,
            kind: "question",
            title: messageText(rawItem),
            label: rawItem.label,
            meta: clockTime(rawItem.createdAt),
            onPath: ctx.activeAncestors.has(rawItem.id),
            isLeaf: children.length === 0,
            children,
        };
    }
    const chain: Message[] = [rawItem];
    let tail = rawItem;
    while (true) {
        const nextList = (ctx.childrenByParent.get(tail.id) ?? []).filter(
            (child) => !ctx.visited.has(child.id),
        );
        const only = nextList.length === 1 ? nextList[0] : undefined;
        if (only === undefined || only.role === MessageRole.USER) {
            break;
        }
        ctx.visited.add(only.id);
        chain.push(only);
        tail = only;
    }
    const children = buildChildren(tail.id, ctx);
    const lastAssistant =
        chain.findLast((item) => item.role === MessageRole.ASSISTANT) ?? tail;
    const answer = chain.findLast(
        (item) =>
            item.role === MessageRole.ASSISTANT && messageText(item) !== "",
    );
    const text = nodeText(answer, lastAssistant, ctx.t);
    const model = lastAssistant.model === "" ? undefined : lastAssistant.model;
    return {
        id: tail.id,
        kind: "answer",
        title: text === "" ? (model ?? "") : text,
        label: chain.findLast((item) => item.label !== undefined)?.label,
        meta: model ?? clockTime(lastAssistant.createdAt),
        onPath: chain.some((item) => ctx.activeAncestors.has(item.id)),
        isLeaf: children.length === 0,
        children,
    };
}

function nodeText(
    answer: Message | undefined,
    lastAssistant: Message,
    t: TFunction,
): string {
    if (answer !== undefined) {
        return messageText(answer);
    }
    if (lastAssistant.status !== MessageStatus.ERROR) {
        return "";
    }
    return failureText(lastAssistant.failure, t);
}

function clockTime(value: Timestamp | undefined): string | undefined {
    const ms = epochMs(value);
    return ms === undefined ? undefined : formatClockTime(ms);
}
