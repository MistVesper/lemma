import type { UiMessage } from "./ui-message";

/**
 * Upserts a settled message from `MessageSettled` into `items`, folding tool
 * result metadata into the calling assistant step when `settled.role ===
 * "tool"`.
 */
export function applySettledMessage(
    items: UiMessage[],
    currentId: string,
    placeholderId: string | undefined,
    settled: UiMessage,
    at: number | undefined,
): { items: UiMessage[]; nextCurrentId: string; clearedPlaceholder: boolean } {
    if (settled.role === "user") {
        if (placeholderId !== undefined) {
            return {
                clearedPlaceholder: true,
                nextCurrentId: currentId,
                items: items.map((it) => {
                    if (it.id === placeholderId) {
                        return settled;
                    }
                    if (it.parentId === placeholderId) {
                        return { ...it, parentId: settled.id };
                    }
                    return it;
                }),
            };
        }
        const exists = items.some((it) => it.id === settled.id);
        return {
            clearedPlaceholder: false,
            nextCurrentId: currentId,
            items: exists
                ? items.map((it) => (it.id === settled.id ? settled : it))
                : [settled, ...items],
        };
    }

    if (settled.role === "assistant") {
        const targetId = items.some((it) => it.id === settled.id)
            ? settled.id
            : currentId;
        const updated = items.map((it) => {
            if (it.id !== targetId) {
                return it;
            }
            const existingById = new Map(it.toolCalls.map((tc) => [tc.id, tc]));
            const toolCalls = settled.toolCalls.map((tc) => {
                const prev = existingById.get(tc.id);
                return prev ?? { ...tc, state: "running" as const };
            });
            return {
                ...settled,
                status:
                    settled.status === "done"
                        ? ("streaming" as const)
                        : settled.status,
                toolCalls,
            };
        });
        const exists = updated.some((it) => it.id === settled.id);
        return {
            clearedPlaceholder: false,
            nextCurrentId: settled.id,
            items: exists ? updated : [...items, settled],
        };
    }

    const result = settled.toolResult;
    const withFolded = items.map((it) => {
        if (
            result === undefined ||
            it.role !== "assistant" ||
            !it.toolCalls.some((tc) => tc.id === result.toolCallId)
        ) {
            return it;
        }
        return {
            ...it,
            toolCalls: it.toolCalls.map((tc) =>
                tc.id === result.toolCallId
                    ? {
                          ...tc,
                          output: settled.content,
                          details: result.details,
                          isError: result.isError,
                          startedAt: result.startedAt ?? tc.startedAt,
                          finishedAt: result.finishedAt ?? at,
                          state: "done" as const,
                      }
                    : tc,
            ),
        };
    });
    const exists = withFolded.some((it) => it.id === settled.id);
    return {
        clearedPlaceholder: false,
        nextCurrentId: currentId,
        items: exists
            ? withFolded.map((it) => (it.id === settled.id ? settled : it))
            : [...withFolded, settled],
    };
}
