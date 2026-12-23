import { expect, it } from "vitest";

import type { ClientFailureReason } from "@/rpc/errors";

import { failureActions } from "./failure-actions";

it.each([
    ["api_key_invalid", ["openProviderSettings"]],
    ["provider_denied", ["openProviderSettings"]],
    ["endpoint_mismatch", ["openProviderSettings"]],
    ["provider_unreachable", ["retry", "openProviderSettings"]],
    ["provider_failure", ["retry", "switchModel"]],
    ["provider_timeout", ["retry"]],
    ["reply_interrupted", ["retry"]],
    ["rate_limited", ["retry"]],
    ["rate_or_quota", ["retry"]],
    ["quota_exhausted", ["switchModel"]],
    ["model_not_found", ["switchModel"]],
    ["context_limit", ["newSession", "switchModel"]],
] as const)("offers the actions of the table row %s", (reason, actions) => {
    expect(failureActions({ reason, detail: "" })).toEqual(actions);
});

const unnamed: ClientFailureReason[] = [
    "provider_rejected",
    "session_not_found",
    "session_busy",
    "internal",
    "engineDisconnected",
    "requestTimeout",
    { invalid_fields: [] },
];

it.each(unnamed)("offers none for %j, which no row names", (reason) => {
    expect(failureActions({ reason, detail: "" })).toEqual([]);
});

it("offers none for an absent failure", () => {
    expect(failureActions(undefined)).toEqual([]);
});
