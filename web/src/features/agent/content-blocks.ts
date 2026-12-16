/** A page a built-in web search cited. */
export interface UiWebSource {
    title: string;
    url: string;
    snippet: string;
}

interface WebSearchBlock {
    kind: "web_search";
    id: string;
    query: string;
    sources: UiWebSource[];
    state: "running" | "done";
    startedAt?: number | undefined;
    finishedAt?: number | undefined;
}

export type UiContentBlock =
    | { kind: "text"; text: string }
    | {
          kind: "thinking";
          thinking: string;
          startedAt?: number | undefined;
          finishedAt?: number | undefined;
      }
    | { kind: "tool_call"; id: string; name: string; arguments: string }
    | WebSearchBlock;

/** Text between consecutive text or thinking blocks in a derived summary. */
export const BLOCK_SEPARATOR = "\n\n";

/**
 * Derives flat text, thinking, and thinking interval bounds from ordered
 * content blocks.
 */
export function deriveBlockSummary(blocks: UiContentBlock[]): {
    content: string;
    thinking: string;
    thinkingStartedAt: number | undefined;
    thinkingFinishedAt: number | undefined;
} {
    const textParts: string[] = [];
    const thinkingParts: string[] = [];
    for (const block of blocks) {
        if (block.kind === "text") {
            textParts.push(block.text);
        } else if (block.kind === "thinking") {
            thinkingParts.push(block.thinking);
        }
    }
    return {
        content: textParts.join(BLOCK_SEPARATOR),
        thinking: thinkingParts.join(BLOCK_SEPARATOR),
        ...thinkingBounds(blocks),
    };
}

/** Start of the first and end of the last thinking block in `blocks`. */
export function thinkingBounds(blocks: readonly UiContentBlock[]): {
    thinkingStartedAt: number | undefined;
    thinkingFinishedAt: number | undefined;
} {
    const isThinking = (
        block: UiContentBlock,
    ): block is Extract<UiContentBlock, { kind: "thinking" }> =>
        block.kind === "thinking";
    return {
        thinkingStartedAt: blocks.find(isThinking)?.startedAt,
        thinkingFinishedAt: blocks.findLast(isThinking)?.finishedAt,
    };
}

/**
 * Appends or creates a text block delta at `blockIndex`, closing open thinking
 * blocks.
 */
export function appendTextDelta(
    blocks: UiContentBlock[],
    blockIndex: number,
    delta: string,
    at: number | undefined,
): UiContentBlock[] {
    const closed = closeOpenThinkingBlocks(blocks, at);
    const existing = closed[blockIndex];
    return existing?.kind === "text"
        ? closed.with(blockIndex, { kind: "text", text: existing.text + delta })
        : [...closed, { kind: "text", text: delta }];
}

/**
 * Appends or creates a thinking block delta at `blockIndex`, closing earlier
 * open thinking blocks.
 */
export function appendThinkingDelta(
    blocks: UiContentBlock[],
    blockIndex: number,
    delta: string,
    at: number | undefined,
): UiContentBlock[] {
    const closed = closeOpenThinkingBlocks(blocks, at, blockIndex);
    const existing = closed[blockIndex];
    return existing?.kind === "thinking"
        ? closed.with(blockIndex, {
              ...existing,
              thinking: existing.thinking + delta,
          })
        : [...closed, { kind: "thinking", thinking: delta, startedAt: at }];
}

/** Closes every open timed thinking block except `exceptIndex` at `at`. */
export function closeOpenThinkingBlocks(
    blocks: UiContentBlock[],
    at: number | undefined,
    exceptIndex?: number,
): UiContentBlock[] {
    return blocks.map((block, idx) =>
        block.kind === "thinking" &&
        idx !== exceptIndex &&
        block.startedAt !== undefined &&
        block.finishedAt === undefined
            ? { ...block, finishedAt: at }
            : block,
    );
}

/**
 * Starts built-in web search `id`, or updates the query of the search already
 * under way, closing open thinking blocks.
 */
export function startWebSearchBlock(
    blocks: UiContentBlock[],
    search: { id: string; query: string },
    at: number | undefined,
): UiContentBlock[] {
    const closed = closeOpenThinkingBlocks(blocks, at);
    const index = closed.findIndex(
        (block) => block.kind === "web_search" && block.id === search.id,
    );
    const existing = closed[index];
    if (existing?.kind !== "web_search") {
        return [
            ...closed,
            {
                kind: "web_search",
                id: search.id,
                query: search.query,
                sources: [],
                state: "running",
                startedAt: at,
            },
        ];
    }
    return closed.with(index, {
        ...existing,
        query: search.query === "" ? existing.query : search.query,
    });
}

/**
 * Settles built-in web search `id` with its query and cited sources, adding the
 * search when it finished without a start, and closes open thinking blocks.
 */
export function finishWebSearchBlock(
    blocks: UiContentBlock[],
    search: { id: string; query: string; sources: readonly UiWebSource[] },
    at: number | undefined,
): UiContentBlock[] {
    const closed = closeOpenThinkingBlocks(blocks, at);
    const index = closed.findIndex(
        (block) => block.kind === "web_search" && block.id === search.id,
    );
    const existing = closed[index];
    const settled = {
        sources: search.sources.map(({ title, url, snippet }) => ({
            title,
            url,
            snippet,
        })),
        state: "done",
        finishedAt: at,
    } as const;
    if (existing?.kind !== "web_search") {
        return [
            ...closed,
            {
                kind: "web_search",
                id: search.id,
                query: search.query,
                ...settled,
            },
        ];
    }
    return closed.with(index, {
        ...existing,
        ...settled,
        query: search.query === "" ? existing.query : search.query,
    });
}
