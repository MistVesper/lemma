import type { ClientFailure } from "@/gen/surface/ClientFailure";
import { toFailure } from "@/rpc/errors";

/** How long a save runs before `saving` shows. */
export const SHOW_DELAY_MS = 150;
/** How long `saving` stays at least once it shows. */
export const MIN_SAVING_MS = 350;
/** How long `saved` stays after the last save. */
export const SAVED_HOLD_MS = 3000;

/** What a page tells about its saves; `causes` holds the error of each key. */
export type SaveStatus =
    | { state: "idle" }
    | { state: "saving" }
    | { state: "saved" }
    | { state: "failed"; causes: ReadonlyMap<string, unknown> };

/** Stores the latest values it reads once it runs. */
type Save = () => Promise<void>;

interface QueuedSave {
    key: string;
    save: Save;
    /** The edit the save was queued for. */
    draft: unknown;
    /** Set once the user gave up the save while it ran. */
    discarded: boolean;
}

interface FailedSave extends Pick<QueuedSave, "save" | "draft"> {
    cause: unknown;
}

/** Runs the saves of one page one at a time, in the order of their keys. */
export interface SaveQueue {
    subscribe: (onChange: () => void) => () => void;
    getStatus: () => SaveStatus;
    /**
     * Queues `save` in place of a waiting save of `key` and drops the recorded
     * failure of `key`. `draft` is the edit it stores, if it stores one.
     */
    commit: (key: string, save: Save, draft?: unknown) => void;
    /** Waits for every queued save; resolves whether no failure is left. */
    flush: () => Promise<boolean>;
    /** Runs the failed saves again whose cause names no refused field. */
    retry: () => void;
    /** Drops the waiting and failed saves of `key`, or of every key. */
    discard: (key?: string) => void;
    /** Whether a save runs or waits. */
    isBusy: () => boolean;
    /** Whether the last save of `key` failed. */
    hasFailed: (key: string) => boolean;
    /** Whether the last save of `key` failed for this very `draft`. */
    isRefused: (key: string, draft: unknown) => boolean;
    /** Whether a save runs, waits, or failed. */
    hasUnsaved: () => boolean;
}

const IDLE: SaveStatus = { state: "idle" };
const SAVING: SaveStatus = { state: "saving" };
const SAVED: SaveStatus = { state: "saved" };

/**
 * The failure of `cause` when it names refused fields, which the form shows
 * beside them and only an edit resolves.
 */
export function fieldFailure(cause: unknown): ClientFailure | undefined {
    const failure = toFailure(cause);
    if (failure?.case !== "answered") {
        return undefined;
    }
    const { reason } = failure.value;
    return typeof reason === "string" || reason.invalid_fields.length === 0
        ? undefined
        : failure;
}

export function createSaveQueue(): SaveQueue {
    const listeners = new Set<() => void>();
    const waiting = new Map<string, QueuedSave>();
    const failures = new Map<string, FailedSave>();
    let running: QueuedSave | null = null;
    let status: SaveStatus = IDLE;
    let savingSince = 0;
    let succeeded = false;
    let drained = Promise.withResolvers<null>();
    let timer: ReturnType<typeof setTimeout> | undefined;

    const present = (next: SaveStatus) => {
        if (status !== next && listeners.size > 0) {
            status = next;
            for (const notify of listeners) {
                notify();
            }
        }
    };

    const schedule = (action: () => void, delay: number) => {
        clearTimeout(timer);
        if (listeners.size > 0) {
            timer = setTimeout(action, delay);
        }
    };

    const settle = () => {
        clearTimeout(timer);
        if (failures.size > 0) {
            const causes = new Map(
                [...failures].map(([key, { cause }]) => [key, cause]),
            );
            present({ state: "failed", causes });
        } else if (succeeded) {
            present(SAVED);
            schedule(() => present(IDLE), SAVED_HOLD_MS);
        } else {
            present(IDLE);
        }
        succeeded = false;
    };

    const finish = () => {
        drained.resolve(null);
        drained = Promise.withResolvers();
        const shownFor = Date.now() - savingSince;
        if (status === SAVING && shownFor < MIN_SAVING_MS) {
            schedule(settle, MIN_SAVING_MS - shownFor);
        } else {
            settle();
        }
    };

    const attempt = async (entry: QueuedSave) => {
        try {
            await entry.save();
            succeeded = true;
        } catch (cause) {
            if (!entry.discarded && !waiting.has(entry.key)) {
                const { key, save, draft } = entry;
                failures.set(key, { cause, save, draft });
            }
        }
    };

    const runNext = async () => {
        const next = waiting.values().next().value;
        if (next === undefined) {
            running = null;
            finish();
            return;
        }
        waiting.delete(next.key);
        running = next;
        await attempt(next);
        await runNext();
    };

    const start = () => {
        if (running !== null || waiting.size === 0) {
            return;
        }
        if (status === SAVING) {
            clearTimeout(timer);
        } else {
            schedule(() => {
                savingSince = Date.now();
                present(SAVING);
            }, SHOW_DELAY_MS);
        }
        void runNext();
    };

    const enqueue = (key: string, save: Save, draft: unknown) => {
        failures.delete(key);
        waiting.set(key, { key, save, draft, discarded: false });
    };

    const isBusy = () => running !== null || waiting.size > 0;

    return {
        subscribe: (onChange) => {
            listeners.add(onChange);
            return () => {
                listeners.delete(onChange);
                if (listeners.size === 0) {
                    clearTimeout(timer);
                    status = IDLE;
                }
            };
        },
        getStatus: () => status,
        commit: (key, save, draft) => {
            enqueue(key, save, draft);
            start();
        },
        flush: async () => {
            if (isBusy()) {
                await drained.promise;
            }
            return failures.size === 0;
        },
        retry: () => {
            for (const [key, { cause, save, draft }] of failures) {
                if (fieldFailure(cause) === undefined) {
                    enqueue(key, save, draft);
                }
            }
            start();
        },
        discard: (key) => {
            if (key === undefined) {
                waiting.clear();
                failures.clear();
            } else {
                waiting.delete(key);
                failures.delete(key);
            }
            if (running !== null && (key ?? running.key) === running.key) {
                running.discarded = true;
            }
            if (!isBusy() && status.state === "failed") {
                settle();
            }
        },
        isBusy,
        hasFailed: (key) => failures.has(key),
        isRefused: (key, draft) => {
            const failed = failures.get(key);
            return failed !== undefined && failed.draft === draft;
        },
        hasUnsaved: () => isBusy() || failures.size > 0,
    };
}
