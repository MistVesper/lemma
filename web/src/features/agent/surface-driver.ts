import type { CallEffect } from "@/gen/surface/CallEffect";
import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { RetryEffect } from "@/gen/surface/RetryEffect";
import type { SurfaceEffect } from "@/gen/surface/SurfaceEffect";
import type { SurfaceInput } from "@/gen/surface/SurfaceInput";
import type { SurfaceOutput } from "@/gen/surface/SurfaceOutput";
import type { SurfacePhase } from "@/gen/surface/SurfacePhase";
import type { TreeRow } from "@/gen/surface/TreeRow";
import type { WatchEffect } from "@/gen/surface/WatchEffect";
import type { Reply } from "@/gen/wire/Reply";
import type { Request } from "@/gen/wire/Request";
import type { SessionFrame } from "@/gen/wire/SessionFrame";
import type { WatchSessionRequest } from "@/gen/wire/WatchSessionRequest";
import { toFailure } from "@/rpc/errors";
import { abortableDelay } from "@/store/abortable-delay";
import { SessionSurfaceHandle } from "@/surface/surface";

/** What the driver of a surface reaches outside it. */
interface SurfacePorts {
    execute: (
        request: Request,
        signal: AbortSignal | undefined,
    ) => Promise<Reply>;
    watchSession: (
        request: WatchSessionRequest,
        signal: AbortSignal,
    ) => AsyncIterable<SessionFrame>;
    /** Shows what an input changed, before its effects are performed. */
    show: (output: SurfaceOutput) => void;
    replaceDraft: (text: string) => void;
    restoreDraft: (text: string) => void;
    notify: (failure: ClientFailure) => void;
}

/** The surface of one open session together with its effects under way. */
export interface SurfaceDriver {
    apply: (input: SurfaceInput) => void;
    /** The session tree; the same rows until its revision grows. */
    tree: () => readonly TreeRow[];
    /**
     * Leaves the session and frees its surface. Watches and delays end with it;
     * a change the user made still reaches the engine. The answer to a first
     * load still under way tells whether the session has to be freed, so the
     * surface stays until it arrives.
     */
    close: () => void;
}

/**
 * Creates the surface of session `sessionId`, performs the effects of every
 * input in order, and applies the result of each under its ticket.
 */
export function createSurfaceDriver(
    sessionId: string,
    ports: SurfacePorts,
): SurfaceDriver {
    const surface = new SessionSurfaceHandle(sessionId);
    const closing = new AbortController();
    const watches = new Map<number, AbortController>();
    let firstLoads = 0;
    let phase: SurfacePhase["case"] = "loading";
    let treeRevision = 0;
    let treeRows: readonly TreeRow[] | null = null;

    const answer = async (
        { ticket, request }: CallEffect,
        signal?: AbortSignal,
    ): Promise<SurfaceInput | undefined> => {
        try {
            const reply = await ports.execute(request, signal);
            return { case: "callReplied", value: { ticket, reply } };
        } catch (error) {
            const failure = toFailure(error);
            return failure === undefined
                ? undefined
                : { case: "callFailed", value: { ticket, failure } };
        }
    };

    const call = async (effect: CallEffect) => {
        const isLoad = effect.request.method === "listMessages";
        if (isLoad && phase !== "ready") {
            await firstLoad(effect);
            return;
        }
        const input = await answer(effect, isLoad ? closing.signal : undefined);
        if (input !== undefined) {
            apply(input);
        }
    };

    const firstLoad = async (effect: CallEffect) => {
        firstLoads += 1;
        const input = await answer(effect);
        firstLoads -= 1;
        if (!closing.signal.aborted) {
            if (input !== undefined) {
                apply(input);
            }
            return;
        }
        if (input !== undefined) {
            performAll(surface.apply(input, Date.now()));
        }
        freeSurface();
    };

    const freeSurface = () => {
        if (firstLoads === 0) {
            surface.destroy();
        }
    };

    const watch = async ({ ticket, request }: WatchEffect) => {
        const stopping = new AbortController();
        watches.set(ticket, stopping);
        try {
            for await (const frame of ports.watchSession(
                request,
                stopping.signal,
            )) {
                apply({ case: "frameArrived", value: { ticket, frame } });
            }
            apply({ case: "watchEnded", value: ticket });
        } catch (error) {
            const failure = toFailure(error);
            if (failure !== undefined) {
                apply({ case: "watchFailed", value: { ticket, failure } });
            }
        } finally {
            watches.delete(ticket);
        }
    };

    const retryAfter = async ({ ticket, delayMs }: RetryEffect) => {
        if (await abortableDelay(delayMs, closing.signal)) {
            apply({ case: "retryElapsed", value: ticket });
        }
    };

    const perform = (effect: SurfaceEffect) => {
        switch (effect.case) {
            case "call":
                void call(effect.value);
                break;
            case "watch":
                void watch(effect.value);
                break;
            case "stopWatch":
                watches.get(effect.value)?.abort();
                break;
            case "retryAfter":
                void retryAfter(effect.value);
                break;
            case "replaceDraft":
                ports.replaceDraft(effect.value);
                break;
            case "restoreDraft":
                ports.restoreDraft(effect.value);
                break;
            case "notify":
                ports.notify(effect.value);
                break;
        }
    };

    const performAll = ({ effects }: SurfaceOutput) => {
        for (const effect of effects) {
            perform(effect);
        }
    };

    const apply = (input: SurfaceInput) => {
        if (closing.signal.aborted) {
            return;
        }
        const output = surface.apply(input, Date.now());
        if (output.status.treeRevision !== treeRevision) {
            treeRevision = output.status.treeRevision;
            treeRows = null;
        }
        phase = output.status.phase.case;
        ports.show(output);
        performAll(output);
    };

    return {
        apply,
        tree: () => {
            treeRows ??= surface.tree();
            return treeRows;
        },
        close: () => {
            apply({ case: "close" });
            closing.abort();
            freeSurface();
        },
    };
}
