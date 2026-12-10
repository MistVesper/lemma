import { create } from "@bufbuild/protobuf";
import { afterEach, expect, it } from "vitest";

import { WebSearchMode } from "@/gen/lemma/v1/agent_pb";
import { OpenaiChatFeaturesSchema } from "@/gen/lemma/v1/openai_chat_pb";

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

const chatFeatures = (tools: boolean, deepseekWebSearch = false) => ({
    case: "openaiChat" as const,
    value: create(OpenaiChatFeaturesSchema, { tools, deepseekWebSearch }),
});

afterEach(() => {
    localStorage.clear();
});

it("keys the home draft apart from sessions", () => {
    expect(sessionRequestKey("")).toBe("lemma.request");
    expect(sessionRequestKey("s1")).toBe("lemma.request.s1");
});

it("keeps the chosen web search mode while the model supports it", () => {
    expect(webSearchModeFor(WebSearchMode.OFF, chatFeatures(true))).toBe(
        WebSearchMode.OFF,
    );
    expect(
        webSearchModeFor(WebSearchMode.BUILTIN, chatFeatures(false, true)),
    ).toBe(WebSearchMode.BUILTIN);
});

it("falls back to local web tools only for models that call tools", () => {
    expect(webSearchModeFor(undefined, chatFeatures(true))).toBe(
        WebSearchMode.TOOL,
    );
    expect(webSearchModeFor(undefined, chatFeatures(false))).toBe(
        WebSearchMode.OFF,
    );
    expect(webSearchModeFor(WebSearchMode.BUILTIN, chatFeatures(false))).toBe(
        WebSearchMode.OFF,
    );
    expect(webSearchModeFor(WebSearchMode.BUILTIN, undefined)).toBe(
        WebSearchMode.TOOL,
    );
});

it("round-trips stored choices of every parameter kind", () => {
    const request: SessionRequest = {
        webSearchMode: WebSearchMode.BUILTIN,
        params: {
            "p1/m1": {
                stream: { kind: "bool", on: true, value: false },
                temperature: { kind: "number", on: false, value: 0.7 },
                stop: { kind: "list", on: true, value: ["END"] },
                cacheControl: { kind: "cache", on: true, mode: 1, ttl: 2 },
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
                badList: { kind: "list", on: true, value: "END" },
                unknown: { kind: "color", on: true },
                looseNumber: { kind: "number", on: true, value: "7" },
                looseList: { kind: "list", on: false, value: ["a", 1] },
                looseCache: { kind: "cache", on: false, mode: "x" },
            },
            "p2/m2": "not states",
        },
    });

    expect(SESSION_REQUEST_CODEC.parse(raw)).toEqual({
        webSearchMode: undefined,
        params: {
            "p1/m1": {
                looseNumber: { kind: "number", on: true, value: undefined },
                looseList: { kind: "list", on: false, value: ["a"] },
                looseCache: {
                    kind: "cache",
                    on: false,
                    mode: undefined,
                    ttl: undefined,
                },
            },
            "p2/m2": {},
        },
    });
});

it("pins a model's effective states next to the other models", () => {
    const request: SessionRequest = {
        webSearchMode: undefined,
        params: { "p2/m2": { seed: { kind: "number", on: true, value: 1 } } },
    };

    const pinned = pinModelRequest(
        request,
        "p1/m1",
        [
            {
                name: "stream",
                spec: { kind: "bool", surface: "params", wire: "stream" },
                kind: "bool",
                config: { kind: "bool", defaultValue: true },
                state: { kind: "bool", on: true, value: true },
            },
        ],
        WebSearchMode.OFF,
    );

    expect(pinned).toEqual({
        webSearchMode: WebSearchMode.OFF,
        params: {
            "p2/m2": { seed: { kind: "number", on: true, value: 1 } },
            "p1/m1": { stream: { kind: "bool", on: true, value: true } },
        },
    });
    expect(
        pinModelRequest(
            { ...request, webSearchMode: WebSearchMode.BUILTIN },
            "p1/m1",
            [],
            WebSearchMode.TOOL,
        ).webSearchMode,
    ).toBe(WebSearchMode.BUILTIN);
});

it("moves the home draft to the created session and forgets deleted ones", () => {
    const draft: SessionRequest = {
        webSearchMode: WebSearchMode.OFF,
        params: {},
    };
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
