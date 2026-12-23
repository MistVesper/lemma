import type { ClientMessage } from "./client-message";

const texts = new WeakMap<ClientMessage, string>();

/**
 * The text blocks of `message` joined by blank lines, joined once per message
 * object.
 */
export function messageText(message: ClientMessage): string {
    const cached = texts.get(message);
    if (cached !== undefined) {
        return cached;
    }
    const text = message.blocks
        .flatMap((block) => (block.case === "text" ? [block.value] : []))
        .join("\n\n");
    texts.set(message, text);
    return text;
}

/**
 * True once the engine settled `message`; the partial messages of a live run
 * have the status `unspecified`.
 */
export function isSettled(message: ClientMessage): boolean {
    return message.status !== "unspecified";
}
