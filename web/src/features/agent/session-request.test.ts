import { afterEach, expect, it } from "vitest";

import type { ParamSpec } from "@/gen/wire/ParamSpec";
import { wireCapabilities, wireModel, wireParamItem } from "@/testing/wire";

import {
    adoptDraftRequest,
    forgetSessionRequest,
    pinModelRequest,
    SESSION_REQUEST_CODEC,
    sessionRequestKey,
    webSearchModeFor,
} from "./session-request";
import type { SessionRequest } from "./session-request";

const EMPTY: SessionRequest = { webSearchMode: undefined, params: {} };

const modelWith = (tools: boolean, deepseekWebSearch = false) =>
    wireModel({
        id: "m1",
        name: "m1",
        capabilities: wireCapabilities({
            tools,
            deepseek_web_search: deepseekWebSearch,
        }),
    });

afterEach(() => {
    localStorage.clear();
});

it("keys the home draft apart from sessions", () => {
    expect(sessionRequestKey("")).toBe("lemma.request");
    expect(sessionRequestKey("s1")).toBe("lemma.request.s1");
});

it("keeps the chosen web search mode while the model supports it", () => {
    const webParam: ParamSpec = {
        key: "web_search_max_uses",
        domain: { kind: "bool" },
    };
    const webCatalog = [wireParamItem({ template: webParam, surface: "web" })];
    expect(webSearchModeFor("off", modelWith(true), [])).toBe("off");
    expect(webSearchModeFor("builtin", modelWith(false, true), [])).toBe(
        "builtin",
    );
    expect(
        webSearchModeFor(
            "builtin",
            wireModel({ params: [webParam] }),
            webCatalog,
        ),
    ).toBe("builtin");
});

it("falls back to local web tools only for models that call tools", () => {
    expect(webSearchModeFor(undefined, modelWith(true), [])).toBe("tool");
    expect(webSearchModeFor(undefined, modelWith(false), [])).toBe("off");
    expect(webSearchModeFor("builtin", modelWith(false), [])).toBe("off");
    expect(webSearchModeFor("builtin", undefined, [])).toBe("tool");
});

it("round-trips stored choices of every parameter kind", () => {
    const request: SessionRequest = {
        webSearchMode: "builtin",
        params: {
            "p1/m1": {
                stream: { kind: "bool", on: true, value: false },
                reasoning_effort: { kind: "choice", on: true, value: "high" },
                seed: { kind: "int", on: true, value: 42 },
                temperature: { kind: "float", on: false, value: 0.7 },
                stop: { kind: "list", on: true, value: ["END"] },
            },
        },
    };

    expect(
        SESSION_REQUEST_CODEC.parse(SESSION_REQUEST_CODEC.serialize(request)),
    ).toEqual(request);
});

it.each([
    ["nothing stored", null],
    ["broken JSON", "{"],
    ["a non-object", "[1]"],
    [
        "an unknown mode and malformed models",
        '{"webSearchMode":9,"params":[1]}',
    ],
])("reads %s as no choices", (_label, raw) => {
    expect(SESSION_REQUEST_CODEC.parse(raw)).toEqual(EMPTY);
});

it("drops malformed parameter states and keeps the valid ones", () => {
    const raw = JSON.stringify({
        params: {
            "p1/m1": {
                missingOn: { kind: "bool", value: true },
                badBool: { kind: "bool", on: true, value: "yes" },
                badChoice: { kind: "choice", on: true, value: 123 },
                badInt: { kind: "int", on: true, value: "7" },
                badFloat: { kind: "float", on: true, value: "0.5" },
                badList: { kind: "list", on: true, value: "END" },
                unknown: { kind: "color", on: true },
                roundInt: { kind: "int", on: true, value: 7.4 },
                looseList: { kind: "list", on: false, value: ["a", 1] },
            },
            "p2/m2": "not states",
        },
    });

    expect(SESSION_REQUEST_CODEC.parse(raw)).toEqual({
        webSearchMode: undefined,
        params: {
            "p1/m1": {
                roundInt: { kind: "int", on: true, value: 7 },
                looseList: { kind: "list", on: false, value: ["a"] },
            },
            "p2/m2": {},
        },
    });
});

it("pins a model's effective states next to the other models", () => {
    const request: SessionRequest = {
        webSearchMode: undefined,
        params: { "p2/m2": { seed: { kind: "int", on: true, value: 1 } } },
    };

    const pinned = pinModelRequest(
        request,
        "p1/m1",
        [
            {
                name: "stream",
                meta: { surface: "params", wire: "stream", group: "" },
                kind: "bool",
                defaultValue: true,
                state: { kind: "bool", on: true, value: true },
            },
        ],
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
            { ...request, webSearchMode: "builtin" },
            "p1/m1",
            [],
            "tool",
        ).webSearchMode,
    ).toBe("builtin");
});

it("moves the home draft to the created session and forgets deleted ones", () => {
    const draft: SessionRequest = { webSearchMode: "off", params: {} };
    localStorage.setItem(
        sessionRequestKey(""),
        SESSION_REQUEST_CODEC.serialize(draft),
    );

    adoptDraftRequest("s1");

    expect(localStorage.getItem(sessionRequestKey(""))).toBeNull();
    expect(
        SESSION_REQUEST_CODEC.parse(
            localStorage.getItem(sessionRequestKey("s1")),
        ),
    ).toEqual(draft);
    forgetSessionRequest("s1");
    expect(localStorage.getItem(sessionRequestKey("s1"))).toBeNull();
});
