import { create } from "@bufbuild/protobuf";
import type { MessageInitShape } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { afterEach, expect, it, vi } from "vitest";
import type { Mock } from "vitest";

import {
    SessionEventSchema,
    TurnOutcomeSchema,
    WatchSessionResponseSchema,
} from "@/gen/lemma/v1/agent_pb";
import type {
    SessionEvent,
    TurnOutcome,
    WatchSessionResponse,
} from "@/gen/lemma/v1/agent_pb";
import { FailureSchema } from "@/gen/lemma/v1/errors_pb";

import { consumeWatchWithReconnect } from "./watch-reconnect";
import type { WatchReconnectHandlers } from "./watch-reconnect";

const DONE = create(TurnOutcomeSchema, { kind: { case: "done", value: {} } });

const refused = (
    code: Code,
    value: MessageInitShape<typeof FailureSchema>,
): ConnectError =>
    new ConnectError("refused", code, undefined, [
        { desc: FailureSchema, value },
    ]);

const textDelta = (seq: bigint): SessionEvent =>
    create(SessionEventSchema, {
        seq,
        kind: {
            case: "blockDelta",
            value: {
                blockIndex: 0,
                part: { case: "text", value: { content: "hi" } },
            },
        },
    });

const frame = (
    events: readonly SessionEvent[],
    extra: { epoch?: bigint; reset?: boolean; lastOutcome?: TurnOutcome } = {},
): WatchSessionResponse =>
    create(WatchSessionResponseSchema, { events: [...events], ...extra });

async function* stream(
    items: readonly WatchSessionResponse[],
    failure?: Error,
): AsyncGenerator<WatchSessionResponse> {
    await Promise.resolve();
    yield* items;
    if (failure !== undefined) {
        throw failure;
    }
}

const rejected = (cause: Error): AsyncIterable<WatchSessionResponse> => ({
    [Symbol.asyncIterator]: () => ({ next: () => Promise.reject(cause) }),
});

function makeWatch() {
    const controller = new AbortController();
    const openStream = vi.fn<WatchReconnectHandlers["openStream"]>();
    const applyBatch = vi.fn<WatchReconnectHandlers["applyBatch"]>();
    const onRestart = vi.fn<WatchReconnectHandlers["onRestart"]>(() =>
        Promise.resolve(true),
    );
    const onEnd = vi.fn<WatchReconnectHandlers["onEnd"]>();
    const onAborted = vi.fn<WatchReconnectHandlers["onAborted"]>();
    const onFailed = vi.fn<WatchReconnectHandlers["onFailed"]>();
    const onReconnecting = vi.fn<WatchReconnectHandlers["onReconnecting"]>();
    const handlers: WatchReconnectHandlers = {
        signal: controller.signal,
        openStream,
        applyBatch,
        onRestart,
        onEnd,
        onAborted,
        onFailed,
        onReconnecting,
    };
    return {
        controller,
        openStream,
        applyBatch,
        onRestart,
        onEnd,
        onAborted,
        onFailed,
        onReconnecting,
        run: () => consumeWatchWithReconnect(handlers),
    };
}

const cursors = (openStream: Mock<WatchReconnectHandlers["openStream"]>) =>
    openStream.mock.calls.map(([afterSeq, epoch]) => [afterSeq, epoch]);

afterEach(() => {
    vi.useRealTimers();
});

it("retries without an attempt limit, doubling the wait from 500 ms up to 10 s", async () => {
    vi.useFakeTimers();
    const { controller, openStream, onEnd, onAborted, onReconnecting, run } =
        makeWatch();
    openStream.mockImplementation(() => rejected(new Error("offline")));

    const advance = async (wait: number, calls: number) => {
        await vi.advanceTimersByTimeAsync(wait);
        expect(openStream).toHaveBeenCalledTimes(calls);
    };

    const running = run();
    await advance(500, 2);
    await advance(1000, 3);
    await advance(2000, 4);
    await advance(4000, 5);
    await advance(8000, 6);
    await advance(10_000, 7);
    await advance(10_000, 8);
    expect(onEnd).not.toHaveBeenCalled();
    expect(onReconnecting).toHaveBeenLastCalledWith(true);

    controller.abort();
    await running;
    expect(onAborted).toHaveBeenCalledOnce();
    expect(openStream).toHaveBeenCalledTimes(8);
});

it("starts the wait over at 500 ms once a frame arrives", async () => {
    vi.useFakeTimers();
    const { openStream, applyBatch, onEnd, onReconnecting, run } = makeWatch();
    openStream
        .mockReturnValueOnce(
            stream([frame([textDelta(1n)])], new Error("dropped")),
        )
        .mockReturnValueOnce(rejected(new Error("dropped")))
        .mockReturnValueOnce(
            stream([frame([textDelta(2n)])], new Error("dropped")),
        )
        .mockReturnValueOnce(
            stream([frame([textDelta(3n)], { lastOutcome: DONE })]),
        );

    const running = run();
    await vi.advanceTimersByTimeAsync(500);
    expect(openStream).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(1000);
    expect(openStream).toHaveBeenCalledTimes(3);
    await vi.advanceTimersByTimeAsync(500);
    await running;

    expect(cursors(openStream)).toEqual([
        [0n, 0n],
        [1n, 0n],
        [1n, 0n],
        [2n, 0n],
    ]);
    expect(applyBatch).toHaveBeenCalledTimes(3);
    expect(onEnd).toHaveBeenCalledWith(DONE);
    expect(onReconnecting.mock.calls).toEqual([
        [true],
        [false],
        [true],
        [false],
    ]);
});

it("counts a stream that ended without any frame and watches the run again from its first event", async () => {
    vi.useFakeTimers();
    const { openStream, onRestart, onEnd, onReconnecting, run } = makeWatch();
    openStream
        .mockReturnValueOnce(stream([]))
        .mockReturnValueOnce(stream([]))
        .mockReturnValueOnce(stream([frame([textDelta(1n)], { epoch: 4n })]));

    const running = run();
    await vi.advanceTimersByTimeAsync(500);
    expect(openStream).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(1000);
    await running;

    expect(onRestart).toHaveBeenCalledTimes(2);
    expect(cursors(openStream)).toEqual([
        [0n, 0n],
        [0n, 0n],
        [0n, 0n],
    ]);
    expect(onEnd).toHaveBeenCalledWith(undefined);
    expect(onReconnecting.mock.calls).toEqual([[true], [false]]);
});

it("restarts at once on a reset frame without counting a failure", async () => {
    const { openStream, onRestart, onEnd, onReconnecting, run } = makeWatch();
    openStream
        .mockReturnValueOnce(
            stream([frame([textDelta(1n)], { epoch: 2n, reset: true })]),
        )
        .mockReturnValueOnce(stream([frame([textDelta(2n)])]));

    await run();

    expect(onRestart).toHaveBeenCalledOnce();
    expect(cursors(openStream)).toEqual([
        [0n, 0n],
        [0n, 0n],
    ]);
    expect(onReconnecting).not.toHaveBeenCalled();
    expect(onEnd).toHaveBeenCalledWith(undefined);
});

it("stops retrying once the signal aborts", async () => {
    vi.useFakeTimers();
    const { controller, openStream, onEnd, onAborted, onReconnecting, run } =
        makeWatch();
    openStream.mockImplementation(() => rejected(new Error("offline")));

    const running = run();
    await vi.advanceTimersByTimeAsync(500);
    expect(openStream).toHaveBeenCalledTimes(2);

    controller.abort();
    await running;
    await vi.advanceTimersByTimeAsync(60_000);

    expect(openStream).toHaveBeenCalledTimes(2);
    expect(onAborted).toHaveBeenCalledOnce();
    expect(onEnd).not.toHaveBeenCalled();
    expect(onReconnecting).toHaveBeenLastCalledWith(false);
});

it("does not retry an error the abort caused", async () => {
    const { controller, openStream, onAborted, onReconnecting, run } =
        makeWatch();
    openStream.mockImplementation(() => ({
        [Symbol.asyncIterator]: () => ({
            next: () => {
                controller.abort();
                return Promise.reject(new Error("canceled"));
            },
        }),
    }));

    await run();

    expect(openStream).toHaveBeenCalledOnce();
    expect(onAborted).toHaveBeenCalledOnce();
    expect(onReconnecting).not.toHaveBeenCalled();
});

it.each([
    [Code.NotFound, { kind: { case: "notFound", value: {} }, detail: "gone" }],
    [
        Code.InvalidArgument,
        { kind: { case: "invalidArgument", value: {} }, detail: "bad request" },
    ],
] as const)(
    "ends the watch on a %s failure without retrying",
    async (code, value) => {
        const { openStream, onEnd, onAborted, onFailed, onReconnecting, run } =
            makeWatch();
        openStream.mockImplementation(() => rejected(refused(code, value)));

        await run();

        expect(openStream).toHaveBeenCalledOnce();
        expect(onFailed).toHaveBeenCalledOnce();
        expect(onFailed.mock.calls[0]?.[0].detail).toBe(value.detail);
        expect(onAborted).not.toHaveBeenCalled();
        expect(onEnd).not.toHaveBeenCalled();
        expect(onReconnecting).not.toHaveBeenCalled();
    },
);

it("ends the watch without text when the request was canceled", async () => {
    const { openStream, onEnd, onAborted, onFailed, onReconnecting, run } =
        makeWatch();
    openStream.mockImplementation(() =>
        rejected(new ConnectError("canceled", Code.Canceled)),
    );

    await run();

    expect(openStream).toHaveBeenCalledOnce();
    expect(onAborted).toHaveBeenCalledOnce();
    expect(onFailed).not.toHaveBeenCalled();
    expect(onEnd).not.toHaveBeenCalled();
    expect(onReconnecting).not.toHaveBeenCalled();
});

it("clears the reconnect indicator when a refused stream ends the watch", async () => {
    vi.useFakeTimers();
    const { openStream, onFailed, onReconnecting, run } = makeWatch();
    openStream
        .mockReturnValueOnce(
            rejected(new ConnectError("down", Code.Unavailable)),
        )
        .mockReturnValueOnce(
            rejected(
                refused(Code.NotFound, {
                    kind: { case: "notFound", value: {} },
                    detail: "gone",
                }),
            ),
        );

    const running = run();
    await vi.advanceTimersByTimeAsync(500);
    await running;

    expect(openStream).toHaveBeenCalledTimes(2);
    expect(onReconnecting.mock.calls).toEqual([[true], [false]]);
    expect(onFailed.mock.calls[0]?.[0].detail).toBe("gone");
});

it("keeps retrying unavailable and internal failures", async () => {
    vi.useFakeTimers();
    const { controller, openStream, onFailed, run } = makeWatch();
    openStream
        .mockReturnValueOnce(
            rejected(new ConnectError("down", Code.Unavailable)),
        )
        .mockReturnValueOnce(rejected(new ConnectError("boom", Code.Internal)))
        .mockReturnValueOnce(rejected(new Error("offline")));

    const running = run();
    await vi.advanceTimersByTimeAsync(500);
    expect(openStream).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(1000);
    expect(openStream).toHaveBeenCalledTimes(3);

    controller.abort();
    await running;
    expect(onFailed).not.toHaveBeenCalled();
});
