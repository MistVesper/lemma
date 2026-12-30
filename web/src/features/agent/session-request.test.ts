import { afterEach, expect, it } from "vitest";

import {
    forgetSessionRequest,
    pinModelRequest,
    SESSION_REQUEST_CODEC,
    sessionRequestKey,
    takeDraftRequest,
} from "./session-request";

type SessionRequest = Parameters<typeof SESSION_REQUEST_CODEC.serialize>[0];

const EMPTY: SessionRequest = { webSearchMode: undefined, params: {} };

afterEach(() => {
    localStorage.clear();
});

it("keys the home draft apart from sessions", () => {
    expect(sessionRequestKey("")).toBe("lemma.request");
    expect(sessionRequestKey("s1")).toBe("lemma.request.s1");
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
                noInt: { kind: "int", on: true, value: null },
                badFloat: { kind: "float", on: true, value: "0.5" },
                badList: { kind: "list", on: true, value: "END" },
                unknown: { kind: "color", on: true },
                roundInt: { kind: "int", on: true, value: 7.4 },
                hugeInt: { kind: "int", on: true, value: 1e300 },
                lowInt: { kind: "int", on: true, value: -1e19 },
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
                hugeInt: {
                    kind: "int",
                    on: true,
                    value: Number.MAX_SAFE_INTEGER,
                },
                lowInt: {
                    kind: "int",
                    on: true,
                    value: Number.MIN_SAFE_INTEGER,
                },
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
            { ...request, webSearchMode: "builtin" },
            "p1/m1",
            [],
            "tool",
        ).webSearchMode,
    ).toBe("builtin");
});

it("moves the snapshotted home draft to the created session and preserves newer choices", () => {
    const draft: SessionRequest = { webSearchMode: "off", params: {} };
    localStorage.setItem(
        sessionRequestKey(""),
        SESSION_REQUEST_CODEC.serialize(draft),
    );

    const adopt = takeDraftRequest();
    adopt("s1", false);

    expect(localStorage.getItem(sessionRequestKey(""))).toBeNull();
    expect(
        SESSION_REQUEST_CODEC.parse(
            localStorage.getItem(sessionRequestKey("s1")),
        ),
    ).toEqual(draft);
    forgetSessionRequest("s1");
    expect(localStorage.getItem(sessionRequestKey("s1"))).toBeNull();

    localStorage.setItem(
        sessionRequestKey(""),
        SESSION_REQUEST_CODEC.serialize(draft),
    );
    const keepForNewerDraft = takeDraftRequest();
    keepForNewerDraft("s2", true);
    expect(
        SESSION_REQUEST_CODEC.parse(
            localStorage.getItem(sessionRequestKey("s2")),
        ),
    ).toEqual(draft);
    expect(
        SESSION_REQUEST_CODEC.parse(
            localStorage.getItem(sessionRequestKey("")),
        ),
    ).toEqual(draft);

    const replaced: SessionRequest = { webSearchMode: "builtin", params: {} };
    const adoptBeforeEdit = takeDraftRequest();
    localStorage.setItem(
        sessionRequestKey(""),
        SESSION_REQUEST_CODEC.serialize(replaced),
    );
    adoptBeforeEdit("s3", false);
    expect(
        SESSION_REQUEST_CODEC.parse(
            localStorage.getItem(sessionRequestKey("s3")),
        ),
    ).toEqual(draft);
    expect(
        SESSION_REQUEST_CODEC.parse(
            localStorage.getItem(sessionRequestKey("")),
        ),
    ).toEqual(replaced);
});
