import { beforeAll, describe, expect, it } from "vitest";

import type { ListedSession } from "@/gen/surface/ListedSession";
import type { SurfaceEffect } from "@/gen/surface/SurfaceEffect";
import type { SurfaceOutput } from "@/gen/surface/SurfaceOutput";
import type { TurnTarget } from "@/gen/surface/TurnTarget";
import type { CapabilityKey } from "@/gen/wire/CapabilityKey";
import type { ContentBlock } from "@/gen/wire/ContentBlock";
import type { ParamSpec } from "@/gen/wire/ParamSpec";
import type { Reply } from "@/gen/wire/Reply";
import type { SessionEventKind } from "@/gen/wire/SessionEventKind";
import {
    wireEvent,
    wireFrame,
    wireMessage,
    wireModel,
    wireMessages,
    wireProvider,
    wireSession,
    wireSessionListFrame,
} from "@/testing/wire";

import {
    capabilityEnabled,
    createSessionList,
    SessionSurfaceHandle,
    modelCapabilityBadges,
    offersBuiltinWebSearch,
    paramControls,
    pickModel,
    reconnectDelayMs,
    turnParams,
    webSearchModeFor,
    withCapability,
    withModelParam,
} from "./surface";
import { loadSurface } from "./surface-module";

const NOW = 1_700_000_000_000;

const target: TurnTarget = {
    choice: { endpointId: "p1:openai-chat-completions", model: "m1" },
    webSearchMode: "tool",
    params: { case: "explicit", value: { seed: { case: "int", value: 7 } } },
};

const text = (value: string): ContentBlock => ({ case: "text", value });

/** The only effect of `output` called `name`. */
function effect<Name extends SurfaceEffect["case"]>(
    output: SurfaceOutput,
    name: Name,
): Extract<SurfaceEffect, { case: Name }> {
    const found = output.effects.filter(
        (candidate): candidate is Extract<SurfaceEffect, { case: Name }> =>
            candidate.case === name,
    );
    expect(found).toHaveLength(1);
    return found[0]!;
}

/** Answers the call with this ticket. */
const answer = (
    surface: SessionSurfaceHandle,
    ticket: number,
    reply: Reply,
): SurfaceOutput =>
    surface.apply({ case: "callReplied", value: { ticket, reply } }, NOW);

/** A surface of session `s1` showing `question` answered with `r1`. */
function openSession(question: string): {
    surface: SessionSurfaceHandle;
    opened: SurfaceOutput;
} {
    const surface = new SessionSurfaceHandle("s1");
    const load = effect(surface.apply({ case: "load" }, NOW), "call").value;
    expect(load.request).toEqual({
        method: "listMessages",
        params: { sessionId: "s1" },
    });
    const messages = [
        wireMessage({ id: "u1", role: "user", blocks: [text(question)] }),
        wireMessage({
            id: "a1",
            parentId: "u1",
            role: "assistant",
            blocks: [text("r1")],
            endpointId: "p1:openai-chat-completions",
            model: "m1",
        }),
    ];
    const opened = answer(surface, load.ticket, {
        case: "listMessages",
        value: wireMessages({ messages, leafId: "a1" }),
    });
    return { surface, opened };
}

/** Asks `q2` as message `u2` and returns the ticket of the watch on its turn. */
function startTurn(surface: SessionSurfaceHandle): number {
    const submitted = surface.apply(
        { case: "submit", value: { text: "q2", target } },
        NOW,
    );
    expect(submitted.turns).toMatchObject({
        keep: 1,
        tail: [{ question: "q2", askedAt: NOW, state: { case: "open" } }],
    });
    const sent = effect(submitted, "call").value;
    expect(sent.request).toEqual({
        method: "sendInput",
        params: {
            sessionId: "s1",
            content: "q2",
            endpointId: "p1:openai-chat-completions",
            model: "m1",
            delivery: "start",
            branch: { case: "activeLeaf" },
            webSearchMode: "tool",
            params: target.params,
        },
    });
    const accepted = answer(surface, sent.ticket, {
        case: "sendInput",
        value: { messageId: "u2", disposition: "started" },
    });
    return effect(accepted, "watch").value.ticket;
}

/** Delivers `kinds` as the events of one frame, numbered from `seq`. */
function deliver(
    surface: SessionSurfaceHandle,
    ticket: number,
    seq: number,
    kinds: SessionEventKind[],
): SurfaceOutput {
    const events = kinds.map((kind, index) =>
        wireEvent(seq + index, kind, NOW),
    );
    return surface.apply(
        { case: "frameArrived", value: { ticket, frame: wireFrame(events) } },
        NOW,
    );
}

const replyStarted: SessionEventKind[] = [
    {
        case: "turnStarted",
        value: {
            messageId: "u2",
            parentId: "a1",
            content: "q2",
            endpointId: "p1:openai-chat-completions",
            model: "m1",
        },
    },
    {
        case: "messageSettled",
        value: wireMessage({
            id: "u2",
            parentId: "a1",
            role: "user",
            blocks: [text("q2")],
        }),
    },
    {
        case: "stepStarted",
        value: {
            messageId: "a2",
            parentId: "u2",
            endpointId: "p1:openai-chat-completions",
            model: "m1",
        },
    },
];

const textDelta = (content: string): SessionEventKind => ({
    case: "textDelta",
    value: { blockIndex: 0, content },
});

beforeAll(async () => {
    await loadSurface();
});

describe("SessionSurfaceHandle", () => {
    it("carries a session from loading through a streamed turn to its tree", () => {
        const { surface, opened } = openSession("q1");
        expect(opened.status.phase).toEqual({ case: "ready" });
        expect(opened.turns).toMatchObject({
            keep: 0,
            tail: [
                {
                    questionId: "u1",
                    question: "q1",
                    state: { case: "done" },
                    reply: { messageId: "a1", text: "r1" },
                },
            ],
        });

        const ticket = startTurn(surface);
        deliver(surface, ticket, 1, [...replyStarted, textDelta("r")]);
        const streamed = deliver(surface, ticket, 5, [textDelta("2")]);
        expect(streamed.turns).toMatchObject({
            keep: 1,
            tail: [
                {
                    questionId: "u2",
                    state: { case: "open" },
                    reply: { messageId: "a2", text: "r2" },
                },
            ],
        });

        const ended = deliver(surface, ticket, 6, [
            {
                case: "messageSettled",
                value: wireMessage({
                    id: "a2",
                    parentId: "u2",
                    role: "assistant",
                    blocks: [text("r2")],
                    endpointId: "p1:openai-chat-completions",
                    model: "m1",
                }),
            },
            { case: "turnDone" },
        ]);
        expect(effect(ended, "stopWatch").value).toBe(ticket);
        expect(ended.status.run).toBeUndefined();
        expect(ended.status.lastModel).toEqual(target.choice);
        expect(
            surface.tree().map(({ id, kind, title }) => [id, kind, title]),
        ).toEqual([
            ["u1", "question", text("q1")],
            ["a1", "answer", text("r1")],
            ["u2", "question", text("q2")],
            ["a2", "answer", text("r2")],
        ]);

        surface.destroy();
        expect(() => surface.tree()).toThrow("tree");
        expect(() => surface.apply({ case: "load" }, NOW)).toThrow("apply");
    });

    it("keeps reading and writing after its memory has grown", () => {
        // `surface.wasm` starts with 1.1 MiB of memory.
        const long = "中🦀".repeat(512 * 1024);
        const { surface, opened } = openSession(long);
        expect(opened.turns?.tail[0]?.question === long).toBe(true);

        const ticket = startTurn(surface);
        const streamed = deliver(surface, ticket, 1, [
            ...replyStarted,
            textDelta(long),
        ]);
        expect(streamed.turns?.tail[0]?.reply?.text === long).toBe(true);

        const appended = deliver(surface, ticket, 5, [textDelta("!")]);
        expect(appended.turns?.tail[0]?.reply?.text === `${long}!`).toBe(true);
        expect(surface.tree().map(({ id }) => id)).toEqual(["u1", "a1", "u2"]);
        surface.destroy();
    });

    it("keeps sessions apart", () => {
        const first = openSession("first").surface;
        const second = openSession("second").surface;

        first.destroy();

        expect(second.tree()[0]?.title).toEqual(text("second"));
        second.destroy();
    });
});

const markers = (rows: ListedSession[]) =>
    rows.map(({ session, marker }) => [session.id, marker]);

describe("createSessionList", () => {
    it("marks a run that ended until its session is opened", () => {
        const list = createSessionList();
        const s1 = wireSession({ id: "s1", updatedAt: 1 });
        const s2 = wireSession({ id: "s2", updatedAt: 2 });

        const listed = list.apply(
            wireSessionListFrame([{ ...s1, activeMessageId: "u1" }, s2], {
                reset: true,
            }),
        );
        expect(markers(listed)).toEqual([
            ["s2", undefined],
            ["s1", "running"],
        ]);
        const lastRun = { outcome: { case: "done" }, endedAt: 3 } as const;
        const ended = list.apply(
            wireSessionListFrame([{ ...s1, updatedAt: 3, lastRun }], {
                deleted: ["s2"],
            }),
        );
        expect(markers(ended)).toEqual([["s1", "finished"]]);
        expect(markers(list.select("s1"))).toEqual([["s1", undefined]]);
        expect(markers(list.select(null))).toEqual([["s1", undefined]]);

        list.destroy();
        expect(() => list.select(null)).toThrow("select_list");
    });
});

describe("stateless functions", () => {
    const temperature: ParamSpec = {
        key: "temperature",
        domain: { kind: "float_range", min: 0, max: 2 },
    };
    const contextSize: ParamSpec = {
        key: "web_search_context_size",
        domain: {
            kind: "enum",
            values: ["low", "medium"],
            default_value: "medium",
        },
    };

    it("picks the last used, then the stored, then the first offered model", () => {
        const providers = [
            wireProvider({
                id: "p1",
                models: [
                    wireModel({ id: "off", enabled: false }),
                    wireModel({ id: "m1" }),
                ],
            }),
            wireProvider({ id: "p2", models: [wireModel({ id: "m2" })] }),
        ];
        const first = { endpointId: "p1:openai-chat-completions", model: "m1" };
        const second = {
            endpointId: "p2:openai-chat-completions",
            model: "m2",
        };
        const disabled = {
            endpointId: "p1:openai-chat-completions",
            model: "off",
        };

        expect(pickModel(providers, second, first)).toEqual(second);
        expect(pickModel(providers, disabled, second)).toEqual(second);
        expect(pickModel(providers, undefined, undefined)).toEqual(first);
        expect(pickModel([], first, second)).toBeNull();
    });

    it("doubles the reconnect delay up to its cap", () => {
        const delays = [1, 2, 3, 20].map((attempt) =>
            reconnectDelayMs(attempt),
        );

        expect(delays).toEqual([500, 1000, 2000, 10_000]);
    });

    it("resolves built-in web search by API format", () => {
        const glm: CapabilityKey[] = ["tools", "glm_web_search"];

        expect(offersBuiltinWebSearch("openai-chat-completions", glm, [])).toBe(
            true,
        );
        expect(offersBuiltinWebSearch("google-generative-ai", glm, [])).toBe(
            false,
        );
        expect(
            offersBuiltinWebSearch(
                "openai-chat-completions",
                [],
                [contextSize],
            ),
        ).toBe(true);
        expect(
            webSearchModeFor("builtin", "openai-chat-completions", glm, []),
        ).toBe("builtin");
        expect(
            webSearchModeFor("builtin", "google-generative-ai", glm, []),
        ).toBe("tool");
        expect(
            webSearchModeFor(undefined, "openai-chat-completions", [], []),
        ).toBe("off");
    });

    it("fits stored parameter states and encodes the switched-on ones", () => {
        const controls = paramControls(
            "openai-chat-completions",
            [temperature, contextSize],
            { temperature: { kind: "float", on: true, value: 5 } },
        );

        expect(controls).toMatchObject([
            {
                name: "temperature",
                meta: { surface: "params", wire: "temperature" },
                kind: "float",
                min: 0,
                max: 2,
                state: { kind: "float", on: true, value: 2 },
            },
            {
                name: "web_search_context_size",
                meta: { surface: "web" },
                kind: "choice",
                defaultValue: "medium",
                state: { kind: "choice", on: true, value: "medium" },
            },
        ]);
        expect(turnParams(controls, "tool")).toEqual({
            case: "explicit",
            value: { temperature: { case: "float", value: 2 } },
        });
        expect(turnParams(controls, "builtin")).toEqual({
            case: "explicit",
            value: {
                temperature: { case: "float", value: 2 },
                web_search_context_size: { case: "str", value: "medium" },
            },
        });
    });

    it("checks and updates model capabilities, badges, and parameter specs", () => {
        expect(capabilityEnabled(["tools"], "tools")).toBe(true);
        expect(capabilityEnabled(["tools"], "unknown")).toBe(false);

        const toggled = withCapability(
            "openai-chat-completions",
            [],
            "tools",
            true,
        );
        expect(toggled).toEqual(["tools"]);
        expect(
            modelCapabilityBadges("openai-chat-completions", toggled, []),
        ).toEqual(["tools"]);

        const updated = withModelParam(
            "openai-chat-completions",
            [],
            "temperature",
            temperature,
        );
        expect(updated).toEqual([temperature]);
        expect(
            withModelParam(
                "openai-chat-completions",
                updated,
                "temperature",
                undefined,
            ),
        ).toEqual([]);
    });
});
