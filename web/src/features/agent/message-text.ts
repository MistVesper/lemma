import { timestampMs } from "@bufbuild/protobuf/wkt";
import type { Timestamp } from "@bufbuild/protobuf/wkt";

import { MessageStatus } from "@/gen/lemma/v1/session_pb";
import type { Message } from "@/gen/lemma/v1/session_pb";

const texts = new WeakMap<Message, string>();

/**
 * The text blocks of `message` joined by blank lines, joined once per message
 * object.
 */
export function messageText(message: Message): string {
    const cached = texts.get(message);
    if (cached !== undefined) {
        return cached;
    }
    const text = message.blocks
        .flatMap((block) =>
            block.kind.case === "text" ? [block.kind.value.text] : [],
        )
        .join("\n\n");
    texts.set(message, text);
    return text;
}

/** `value` in epoch milliseconds. */
export function epochMs(value: Timestamp | undefined): number | undefined {
    return value === undefined ? undefined : timestampMs(value);
}

/**
 * True once the engine settled `message`; the partial messages of a live run
 * carry `MESSAGE_STATUS_UNSPECIFIED`.
 */
export function isSettled(message: Message): boolean {
    return message.status !== MessageStatus.UNSPECIFIED;
}
