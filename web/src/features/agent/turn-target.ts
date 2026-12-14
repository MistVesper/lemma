import type { RequestParams, WebSearchMode } from "@/gen/lemma/v1/agent_pb";

/**
 * The model one turn runs on, how it reaches the web, and the request
 * parameters its session choices produce.
 */
export interface TurnTarget {
    providerId: string;
    model: string;
    webSearchMode: WebSearchMode;
    params: RequestParams;
}
