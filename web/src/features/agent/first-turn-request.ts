import type { TurnTarget } from "@/gen/surface/TurnTarget";
import type { Request } from "@/gen/wire/Request";

/** The request that asks the first question of the created session. */
export function firstTurnRequest(
    sessionId: string,
    content: string,
    { choice, webSearchMode, params }: TurnTarget,
): Request {
    return {
        method: "sendInput",
        params: {
            sessionId,
            content,
            ...choice,
            webSearchMode,
            params,
            delivery: "start",
            branch: { case: "activeLeaf" },
        },
    };
}
