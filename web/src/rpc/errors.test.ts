import { expect, it } from "vitest";

import type { ClientFailure } from "@/gen/surface/ClientFailure";

import { RpcError, toFailure } from "./errors";

it("returns the failure a request was answered with", () => {
    const failure: ClientFailure = {
        case: "answered",
        value: { reason: "session_not_found", detail: "gone" },
    };

    expect(toFailure(new RpcError(failure))).toBe(failure);
});

it("returns no failure for a request the client cancelled", () => {
    const controller = new AbortController();
    controller.abort();

    expect(toFailure(controller.signal.reason)).toBeUndefined();
});

it("reads an expired deadline as a request timeout", () => {
    expect(toFailure(new DOMException("late", "TimeoutError"))).toEqual({
        case: "requestTimeout",
    });
});

it("reads anything else as an internal failure", () => {
    const boom = {
        case: "answered",
        value: { reason: "internal", detail: "boom" },
    };

    expect(toFailure(new TypeError("boom"))).toEqual(boom);
    expect(toFailure("boom")).toEqual(boom);
});
