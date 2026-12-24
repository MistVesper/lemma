import { expect, it } from "vitest";

import type { ServerFrame } from "@/gen/wire/ServerFrame";
import type { SessionStatus } from "@/gen/wire/SessionStatus";
import type { EngineChannelListener } from "@/platform/types";

import { toFailure } from "./errors";
import { createTransport } from "./transport";

interface FakeChannel {
    sent: unknown[];
    open: () => void;
    answer: (frame: ServerFrame) => void;
    close: () => void;
}

const DISCONNECTED = { case: "engineDisconnected" };

const settle = () =>
    new Promise((resolve) => {
        setTimeout(resolve);
    });

const status = (sessionId: string): SessionStatus => ({
    sessionId,
    updatedAt: 1,
});

/** A transport whose channels open at once unless `manual`. */
const setUp = (manual = false) => {
    const channels: FakeChannel[] = [];
    const transport = createTransport((listener: EngineChannelListener) => {
        const sent: unknown[] = [];
        const opening = Promise.withResolvers<{
            send: (line: string) => void;
        }>();
        const open = () =>
            opening.resolve({
                send: (line) => {
                    sent.push(JSON.parse(line));
                },
            });
        channels.push({
            sent,
            open,
            answer: (frame) => listener.onLine(JSON.stringify(frame)),
            close: listener.onClose,
        });
        if (!manual) {
            open();
        }
        return opening.promise;
    });
    const channel = (index = 0): FakeChannel => {
        const found = channels[index];
        if (found === undefined) {
            throw new Error(`channel ${index} is not open`);
        }
        return found;
    };
    return { transport, channels, channel };
};

const failureOf = async (request: Promise<unknown>) => {
    try {
        await request;
    } catch (error) {
        return toFailure(error);
    }
    throw new Error("the request succeeded");
};

it("answers concurrent calls over one channel by their id", async () => {
    const { transport, channels, channel } = setUp();
    const sessions = transport.call({ method: "listSessions" });
    const draft = transport.call({ method: "getDraft", params: {} });
    await settle();

    channel().answer({ id: 2, result: { case: "getDraft", value: "hello" } });
    channel().answer({ id: 1, result: { case: "listSessions", value: [] } });

    expect(await draft).toBe("hello");
    expect(await sessions).toEqual([]);
    expect(channels).toHaveLength(1);
    expect(channel().sent).toEqual([
        { id: 1, method: "listSessions" },
        { id: 2, method: "getDraft", params: {} },
    ]);
});

it("returns the value of a reply from a call and the whole reply from execute", async () => {
    const { transport, channel } = setUp();
    const request = { method: "deleteSession", params: { id: "s1" } } as const;
    const value = transport.call(request);
    const reply = transport.execute(request);
    await settle();

    const result = { case: "deleteSession" } as const;
    channel().answer({ id: 1, result });
    channel().answer({ id: 2, result });

    await expect(value).resolves.toBeUndefined();
    await expect(reply).resolves.toEqual(result);
});

it("rejects a call with the failure of the engine", async () => {
    const { transport, channel } = setUp();
    const listed = failureOf(transport.call({ method: "listSessions" }));
    await settle();

    const error = { reason: "internal", detail: "disk" } as const;
    channel().answer({ id: 1, error });

    expect(await listed).toEqual({ case: "answered", value: error });
});

it("sends requests in order once the channel opens", async () => {
    const { transport, channel } = setUp(true);
    const listed = failureOf(transport.call({ method: "listSessions" }));
    const providers = failureOf(transport.call({ method: "listProviders" }));
    await settle();
    expect(channel().sent).toEqual([]);

    channel().open();
    await settle();

    expect(channel().sent).toEqual([
        { id: 1, method: "listSessions" },
        { id: 2, method: "listProviders" },
    ]);
    channel().close();
    await Promise.all([listed, providers]);
});

it("fails the requests of a channel that never opened", async () => {
    const { transport, channel } = setUp(true);
    const listed = failureOf(transport.call({ method: "listSessions" }));

    channel().close();

    expect(await listed).toEqual(DISCONNECTED);
});

it("fails everything in flight on a closed channel and sends only new requests on the next", async () => {
    const { transport, channel } = setUp();
    const call = failureOf(transport.call({ method: "listSessions" }));
    const statuses = transport.watch(
        { method: "watchSessionStatuses" },
        new AbortController().signal,
    );
    const batch = failureOf(statuses.next());
    await settle();

    channel().close();

    expect(await call).toEqual(DISCONNECTED);
    expect(await batch).toEqual(DISCONNECTED);
    const retried = transport.call({ method: "listSessions" });
    await settle();
    expect(channel(1).sent).toEqual([{ id: 3, method: "listSessions" }]);
    channel(1).answer({ id: 3, result: { case: "listSessions", value: [] } });
    expect(await retried).toEqual([]);
});

it("cancels an aborted call and ignores its late reply", async () => {
    const { transport, channel } = setUp();
    const controller = new AbortController();
    const listed = failureOf(
        transport.call({ method: "listSessions" }, controller.signal),
    );
    await settle();

    controller.abort();

    expect(await listed).toBeUndefined();
    channel().answer({ id: 1, result: { case: "listSessions", value: [] } });
    expect(channel().sent).toEqual([
        { id: 1, method: "listSessions" },
        { id: 1, cancel: true },
    ]);
});

it("sends nothing for a signal that has already aborted", async () => {
    const { transport, channels } = setUp();

    const listed = transport.call(
        { method: "listSessions" },
        AbortSignal.abort(),
    );

    expect(await failureOf(listed)).toBeUndefined();
    expect(channels).toEqual([]);
});

it("leaves an answered call alone when its signal aborts later", async () => {
    const { transport, channel } = setUp();
    const controller = new AbortController();
    const listed = transport.call(
        { method: "listSessions" },
        controller.signal,
    );
    await settle();
    channel().answer({ id: 1, result: { case: "listSessions", value: [] } });
    await listed;

    controller.abort();
    await settle();

    expect(channel().sent).toEqual([{ id: 1, method: "listSessions" }]);
});

it("pulls a further batch only when the consumer asks for one", async () => {
    const { transport, channel } = setUp();
    const statuses = transport.watch(
        { method: "watchSessionStatuses" },
        new AbortController().signal,
    );
    const first = statuses.next();
    await settle();
    channel().answer({
        id: 1,
        batch: { case: "watchSessionStatuses", value: [status("s1")] },
    });

    expect(await first).toEqual({ done: false, value: [status("s1")] });
    await settle();
    expect(channel().sent).toEqual([{ id: 1, method: "watchSessionStatuses" }]);

    const second = statuses.next();
    await settle();
    expect(channel().sent.slice(1)).toEqual([{ id: 1, pull: true }]);
    channel().answer({ id: 1, end: true });
    expect(await second).toEqual({ done: true, value: undefined });
    expect(channel().sent).toHaveLength(2);
});

it("cancels a watch whose consumer leaves the loop", async () => {
    const { transport, channel } = setUp();
    const consumed = (async () => {
        for await (const batch of transport.watch(
            { method: "watchSessionStatuses" },
            new AbortController().signal,
        )) {
            return batch;
        }
        return [];
    })();
    await settle();

    channel().answer({
        id: 1,
        batch: { case: "watchSessionStatuses", value: [status("s1")] },
    });

    expect(await consumed).toEqual([status("s1")]);
    await settle();
    expect(channel().sent.slice(1)).toEqual([{ id: 1, cancel: true }]);
});

it("ends an aborted watch, whether it waits for a batch or its consumer is busy", async () => {
    const { transport, channel } = setUp();
    const waiting = new AbortController();
    const busy = new AbortController();
    const waitingWatch = transport.watch(
        { method: "watchSessionStatuses" },
        waiting.signal,
    );
    const busyWatch = transport.watch(
        { method: "watchSessionStatuses" },
        busy.signal,
    );
    const pending = failureOf(waitingWatch.next());
    const first = busyWatch.next();
    await settle();
    const batch = { case: "watchSessionStatuses", value: [] } as const;
    channel().answer({ id: 2, batch: { ...batch, value: [] } });
    await first;

    waiting.abort();
    busy.abort();

    expect(await pending).toBeUndefined();
    expect(await failureOf(busyWatch.next())).toBeUndefined();
    channel().answer({ id: 2, batch: { ...batch, value: [] } });
    await settle();
    expect(channel().sent.slice(2)).toEqual([
        { id: 1, cancel: true },
        { id: 2, cancel: true },
    ]);
});

it("reports a channel that closes while the consumer handles a batch", async () => {
    const { transport, channel } = setUp();
    const statuses = transport.watch(
        { method: "watchSessionStatuses" },
        new AbortController().signal,
    );
    const first = statuses.next();
    await settle();
    channel().answer({
        id: 1,
        batch: { case: "watchSessionStatuses", value: [] },
    });
    await first;

    channel().close();

    expect(await failureOf(statuses.next())).toEqual(DISCONNECTED);
    expect(channel().sent).toHaveLength(1);
});

it("delivers a batch before the failure of a channel that closes right after it", async () => {
    const { transport, channel } = setUp();
    const statuses = transport.watch(
        { method: "watchSessionStatuses" },
        new AbortController().signal,
    );
    const first = statuses.next();
    await settle();

    channel().answer({
        id: 1,
        batch: { case: "watchSessionStatuses", value: [status("s1")] },
    });
    channel().close();

    expect(await first).toEqual({ done: false, value: [status("s1")] });
    expect(await failureOf(statuses.next())).toEqual(DISCONNECTED);
    expect(channel().sent).toHaveLength(1);
});
