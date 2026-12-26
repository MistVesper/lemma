/** One scripted turn of the fake vendor, stored in `e2e/replies/`. */
export interface ReplyScript {
    /** User message this script answers. */
    readonly prompt: string;
    /** Streamed in order; a chunk either sends `text` or waits at `gate`. */
    readonly chunks: readonly {
        readonly text?: string | undefined;
        readonly gate?: string | undefined;
    }[];
    readonly usage: {
        readonly inputTokens: number;
        readonly outputTokens: number;
    };
}

/** The whole reply text of `script`. */
export function fullText({ chunks }: ReplyScript): string {
    return chunks.map(({ text }) => text ?? "").join("");
}

/** The reply text `script` sends before its first gate. */
export function textBeforeGate({ chunks, ...rest }: ReplyScript): string {
    const gate = chunks.findIndex((chunk) => chunk.gate !== undefined);
    return fullText({ ...rest, chunks: chunks.slice(0, gate) });
}

/** The reply text `script` sends after its first gate. */
export function textAfterGate(script: ReplyScript): string {
    return fullText(script).slice(textBeforeGate(script).length);
}
