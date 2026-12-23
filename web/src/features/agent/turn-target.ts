import type { SendInputRequest } from "@/gen/wire/SendInputRequest";

/**
 * The model one turn runs on, how it reaches the web, and the request
 * parameters its session choices produce.
 */
export type TurnTarget = Pick<
    SendInputRequest,
    "providerId" | "model" | "webSearchMode" | "params"
>;
