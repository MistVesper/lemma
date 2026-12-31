import { expect, it } from "vitest";

import type { SessionSettings } from "@/gen/wire/SessionSettings";

import {
    EMPTY_SESSION_SETTINGS,
    isEmptySessionSettings,
    pinModelRequest,
    requestModelKey,
    sessionSettingsEqual,
    withModelParamState,
    withSessionSettings,
    withWebSearchMode,
} from "./session-request";

it("builds stable model keys and detects empty settings", () => {
    expect(requestModelKey({ endpointId: "p1:chat", model: "m1" })).toBe(
        "p1:chat/m1",
    );
    expect(isEmptySessionSettings(EMPTY_SESSION_SETTINGS)).toBe(true);
    expect(isEmptySessionSettings({ params: { "p1/m1": {} } })).toBe(true);
    expect(isEmptySessionSettings({ webSearchMode: "off", params: {} })).toBe(
        false,
    );
});

it("pins a model's effective states next to other models without overriding chosen mode", () => {
    const base: SessionSettings = {
        params: { "p2/m2": { seed: { kind: "int", on: true, value: 1 } } },
    };

    const pinned = pinModelRequest(
        base,
        "p1/m1",
        [{ name: "stream", state: { kind: "bool", on: true, value: true } }],
        "off",
    );
    expect(pinned).toEqual({
        webSearchMode: "off",
        params: {
            "p2/m2": { seed: { kind: "int", on: true, value: 1 } },
            "p1/m1": { stream: { kind: "bool", on: true, value: true } },
        },
    });
    expect(
        pinModelRequest(
            { ...base, webSearchMode: "builtin" },
            "p1/m1",
            [],
            "tool",
        ).webSearchMode,
    ).toBe("builtin");
});

it("updates parameter states, web search mode, map entries, and equality", () => {
    const next = withModelParamState(
        withWebSearchMode(EMPTY_SESSION_SETTINGS, "tool"),
        "p1/m1",
        "temperature",
        { kind: "float", on: true, value: 0.7 },
    );
    expect(
        sessionSettingsEqual(next, {
            webSearchMode: "tool",
            params: {
                "p1/m1": {
                    temperature: { kind: "float", on: true, value: 0.7 },
                },
                "empty/m": {},
            },
        }),
    ).toBe(true);
    const stored = withSessionSettings({}, "s1", next);
    expect(stored["s1"]).toEqual(next);
    expect(withSessionSettings(stored, "s1", EMPTY_SESSION_SETTINGS)).toEqual(
        {},
    );
});
