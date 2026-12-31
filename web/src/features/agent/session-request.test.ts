import { expect, it } from "vitest";

import type { ModelChoice } from "@/gen/wire/ModelChoice";
import type { SessionSettings } from "@/gen/wire/SessionSettings";

import {
    EMPTY_SESSION_SETTINGS,
    isEmptySessionSettings,
    pinModelRequest,
    requestModelKey,
    sessionSettingsEqual,
    withModelParamState,
    withSessionModel,
    withSessionSettings,
    withWebSearchMode,
} from "./session-request";

const M1: ModelChoice = { endpointId: "p1", model: "m1" };

it("builds stable model keys and detects empty settings", () => {
    expect(requestModelKey({ endpointId: "p1:chat", model: "m1" })).toBe(
        "p1:chat/m1",
    );
    expect(isEmptySessionSettings(EMPTY_SESSION_SETTINGS)).toBe(true);
    expect(isEmptySessionSettings({ params: { "p1/m1": {} } })).toBe(true);
    expect(isEmptySessionSettings({ webSearchMode: "off", params: {} })).toBe(
        false,
    );
    expect(isEmptySessionSettings({ model: M1, params: {} })).toBe(false);
});

it("pins a model's effective states next to other models without overriding chosen mode", () => {
    const base: SessionSettings = {
        params: { "p2/m2": { seed: { kind: "int", on: true, value: 1 } } },
    };

    const pinned = pinModelRequest(
        base,
        M1,
        [{ name: "stream", state: { kind: "bool", on: true, value: true } }],
        "off",
    );
    expect(pinned).toEqual({
        model: M1,
        webSearchMode: "off",
        params: {
            "p2/m2": { seed: { kind: "int", on: true, value: 1 } },
            "p1/m1": { stream: { kind: "bool", on: true, value: true } },
        },
    });
    expect(
        pinModelRequest({ ...base, webSearchMode: "builtin" }, M1, [], "tool")
            .webSearchMode,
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

it("replaces the selected model and tells settings apart by it", () => {
    const chosen = withSessionModel(
        { webSearchMode: "off", params: {} },
        { endpointId: "p2", model: "m2" },
    );
    const switched = withSessionModel(chosen, M1);
    expect(switched).toEqual({ model: M1, webSearchMode: "off", params: {} });
    expect(sessionSettingsEqual(switched, { ...switched })).toBe(true);
    expect(sessionSettingsEqual(switched, chosen)).toBe(false);
    expect(
        sessionSettingsEqual(switched, {
            ...switched,
            model: { ...M1, endpointId: "p2" },
        }),
    ).toBe(false);
    expect(
        sessionSettingsEqual(switched, { webSearchMode: "off", params: {} }),
    ).toBe(false);
});
