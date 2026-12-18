import { describe, expect, it } from "vitest";

import { isHostCommand, isHostEvent } from "./engine-host-protocol";

describe("isHostCommand", () => {
    it("accepts stop commands", () => {
        expect(isHostCommand({ type: "stop" })).toBe(true);
    });

    it("rejects non-objects, missing types, and unknown commands", () => {
        expect(isHostCommand(null)).toBe(false);
        expect(isHostCommand("stop")).toBe(false);
        expect(isHostCommand({})).toBe(false);
        expect(isHostCommand({ type: "connect" })).toBe(false);
    });
});

describe("isHostEvent", () => {
    it("accepts ready events with port and token and failed events with string reasons", () => {
        expect(
            isHostEvent({ type: "ready", port: 43123, token: "abc123" }),
        ).toBe(true);
        expect(isHostEvent({ type: "failed", reason: "locked" })).toBe(true);
    });

    it("rejects non-objects, malformed payloads, and unknown events", () => {
        expect(isHostEvent(null)).toBe(false);
        expect(isHostEvent("ready")).toBe(false);
        expect(isHostEvent({})).toBe(false);
        expect(isHostEvent({ type: "ready" })).toBe(false);
        expect(isHostEvent({ type: "ready", port: 0, token: "abc" })).toBe(
            false,
        );
        expect(isHostEvent({ type: "ready", port: 70000, token: "abc" })).toBe(
            false,
        );
        expect(isHostEvent({ type: "ready", port: 8080, token: "" })).toBe(
            false,
        );
        expect(isHostEvent({ type: "failed" })).toBe(false);
        expect(isHostEvent({ type: "failed", reason: 1 })).toBe(false);
        expect(isHostEvent({ type: "other" })).toBe(false);
    });
});
