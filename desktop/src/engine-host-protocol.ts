/** Messages the main process posts to the engine process. */
export interface HostCommand {
    type: "stop";
}

/** Messages the engine process posts to the main process. */
export type HostEvent =
    | { type: "ready"; port: number; token: string }
    | { type: "failed"; reason: string };

export const isHostCommand = (value: unknown): value is HostCommand =>
    typeof value === "object" &&
    value !== null &&
    "type" in value &&
    value.type === "stop";

export const isHostEvent = (value: unknown): value is HostEvent => {
    if (typeof value !== "object" || value === null || !("type" in value)) {
        return false;
    }
    if (value.type === "failed") {
        return "reason" in value && typeof value.reason === "string";
    }
    if (value.type === "ready") {
        return (
            "port" in value &&
            typeof value.port === "number" &&
            Number.isInteger(value.port) &&
            value.port > 0 &&
            value.port <= 65_535 &&
            "token" in value &&
            typeof value.token === "string" &&
            value.token.length > 0
        );
    }
    return false;
};
