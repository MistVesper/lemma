import { expect, it } from "vitest";

import { RpcError, toFailure } from "./errors";

it("returns the failure a request was answered with", () => {
    const failure = { reason: "session_not_found", detail: "gone" } as const;

    expect(toFailure(new RpcError(failure))).toBe(failure);
});

it("returns no failure for a request the client cancelled", () => {
    const controller = new AbortController();
    controller.abort();

    expect(toFailure(controller.signal.reason)).toBeUndefined();
});

it("reads an expired deadline as a request timeout", () => {
    expect(toFailure(new DOMException("late", "TimeoutError"))).toEqual({
        reason: "requestTimeout",
        detail: "",
    });
});

it("reads anything else as an internal failure", () => {
    expect(toFailure(new TypeError("boom"))).toEqual({
        reason: "internal",
        detail: "boom",
    });
    expect(toFailure("boom")).toEqual({ reason: "internal", detail: "boom" });
});
