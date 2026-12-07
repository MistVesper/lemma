export type UiContentBlock =
    | { kind: "text"; text: string }
    | {
          kind: "thinking";
          thinking: string;
          startedAt?: number | undefined;
          finishedAt?: number | undefined;
      }
    | { kind: "tool_call"; id: string; name: string; arguments: string };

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
    const thinkingBlocks: Extract<UiContentBlock, { kind: "thinking" }>[] = [];
    for (const block of blocks) {
        if (block.kind === "text") {
            textParts.push(block.text);
        } else if (block.kind === "thinking") {
            thinkingBlocks.push(block);
        }
    }
    return {
        content: textParts.join("\n\n"),
        thinking: thinkingBlocks.map((b) => b.thinking).join("\n\n"),
        thinkingStartedAt: thinkingBlocks[0]?.startedAt,
        thinkingFinishedAt: thinkingBlocks.at(-1)?.finishedAt,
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
