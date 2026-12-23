import type { Message } from "@/gen/wire/Message";
import type { MessageStatus } from "@/gen/wire/MessageStatus";
import type { ClientFailure } from "@/rpc/errors";

/**
 * A message the engine settled, or one the client builds from the events of a
 * run, whose status stays `unspecified` until its turn ends.
 */
export interface ClientMessage extends Omit<
    Message,
    "parentId" | "status" | "failure" | "label"
> {
    parentId?: string | undefined;
    status: MessageStatus | "unspecified";
    failure?: ClientFailure | undefined;
    label?: string | undefined;
}
