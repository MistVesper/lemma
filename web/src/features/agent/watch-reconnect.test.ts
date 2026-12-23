import { afterEach, expect, it, vi } from "vitest";
import type { Mock } from "vitest";

import type { SessionEvent } from "@/gen/wire/SessionEvent";
import type { SessionFrame } from "@/gen/wire/SessionFrame";
import type { TurnOutcome } from "@/gen/wire/TurnOutcome";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import type { ClientFailureReason } from "@/rpc/errors";
import { wireEvent, wireFrame } from "@/testing/wire";

import { consumeWatchWithReconnect } from "./watch-reconnect";
import type { WatchReconnectHandlers } from "./watch-reconnect";

const DONE: TurnOutcome = { case: "done" };

const textDelta = (seq: number): SessionEvent =>
    wireEvent(seq, {
        case: "textDelta",
        value: { blockIndex: 0, content: "hi" },
    });

const frame = (
    events: readonly SessionEvent[],
    extra: Partial<SessionFrame> = {},
): SessionFrame => wireFrame([...events], extra);

async function* stream(
    items: readonly SessionFrame[],
    failure?: Error,
): AsyncGenerator<SessionFrame> {
    await Promise.resolve();
    yield* items;
    if (failure !== undefined) {
        throw failure;
    }
}

const rejected = (cause: Error): AsyncIterable<SessionFrame> => ({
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
            stream([frame([textDelta(1)])], new Error("dropped")),
        )
        .mockReturnValueOnce(rejected(new Error("dropped")))
        .mockReturnValueOnce(
            stream([frame([textDelta(2)])], new Error("dropped")),
        )
        .mockReturnValueOnce(
            stream([frame([textDelta(3)], { lastOutcome: DONE })]),
        );

    const running = run();
    await vi.advanceTimersByTimeAsync(500);
    expect(openStream).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(1000);
    expect(openStream).toHaveBeenCalledTimes(3);
    await vi.advanceTimersByTimeAsync(500);
    await running;

    expect(cursors(openStream)).toEqual([
        [0, 0],
        [1, 1],
        [1, 1],
        [2, 1],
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
        .mockReturnValueOnce(stream([frame([textDelta(1)], { epoch: 4 })]));

    const running = run();
    await vi.advanceTimersByTimeAsync(500);
    expect(openStream).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(1000);
    await running;

    expect(onRestart).toHaveBeenCalledTimes(2);
    expect(cursors(openStream)).toEqual([
        [0, 0],
        [0, 0],
        [0, 0],
    ]);
    expect(onEnd).toHaveBeenCalledWith(undefined);
    expect(onReconnecting.mock.calls).toEqual([[true], [false]]);
});

it("restarts at once on a reset frame without counting a failure", async () => {
    const { openStream, onRestart, onEnd, onReconnecting, run } = makeWatch();
    openStream
        .mockReturnValueOnce(
            stream([frame([textDelta(1)], { epoch: 2, reset: true })]),
        )
        .mockReturnValueOnce(stream([frame([textDelta(2)])]));

    await run();

    expect(onRestart).toHaveBeenCalledOnce();
    expect(cursors(openStream)).toEqual([
        [0, 0],
        [0, 0],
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

it.each<ClientFailureReason>(["session_not_found", { invalid_fields: [] }])(
    "ends the watch on the failure %j without retrying",
    async (reason) => {
        const { openStream, onEnd, onAborted, onFailed, onReconnecting, run } =
            makeWatch();
        openStream.mockImplementation(() =>
            rejected(new RpcError({ reason, detail: "gone" })),
        );

        await run();

        expect(openStream).toHaveBeenCalledOnce();
        expect(onFailed).toHaveBeenCalledOnce();
        expect(onFailed.mock.calls[0]?.[0].detail).toBe("gone");
        expect(onAborted).not.toHaveBeenCalled();
        expect(onEnd).not.toHaveBeenCalled();
        expect(onReconnecting).not.toHaveBeenCalled();
    },
);

it("ends the watch without text when the request was canceled", async () => {
    const { openStream, onEnd, onAborted, onFailed, onReconnecting, run } =
        makeWatch();
    openStream.mockImplementation(() =>
        rejected(new DOMException("canceled", "AbortError")),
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
        .mockReturnValueOnce(rejected(new RpcError(ENGINE_DISCONNECTED)))
        .mockReturnValueOnce(
            rejected(
                new RpcError({ reason: "session_not_found", detail: "gone" }),
            ),
        );

    const running = run();
    await vi.advanceTimersByTimeAsync(500);
    await running;

    expect(openStream).toHaveBeenCalledTimes(2);
    expect(onReconnecting.mock.calls).toEqual([[true], [false]]);
    expect(onFailed.mock.calls[0]?.[0].detail).toBe("gone");
});

it("keeps retrying dropped connections and internal failures", async () => {
    vi.useFakeTimers();
    const { controller, openStream, onFailed, run } = makeWatch();
    openStream
        .mockReturnValueOnce(rejected(new RpcError(ENGINE_DISCONNECTED)))
        .mockReturnValueOnce(
            rejected(new RpcError({ reason: "internal", detail: "boom" })),
        )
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
