import type { ClientFailure } from "@/gen/surface/ClientFailure";
import { toFailure } from "@/rpc/errors";

import { clearTimers, IDLE_STATUS, statusOf } from "./save-status";
import type { PillPhase, SaveStatus } from "./save-status";

/** How long a save runs before `saving` shows. */
export const SHOW_DELAY_MS = 150;
/** How long `saving` stays at least once it shows. */
export const MIN_SAVING_MS = 350;
/** How long `saved` stays after the last save. */
export const SAVED_HOLD_MS = 3000;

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

type Execution =
    | { case: "idle" }
    | {
          case: "running";
          current: QueuedSave;
          drained: PromiseWithResolvers<null>;
      };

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
    /** The keys whose save runs, waits, or failed. */
    unsavedKeys: () => ReadonlySet<string>;
    /** Whether the last save of `key` failed. */
    hasFailed: (key: string) => boolean;
    /** Whether the last save of `key` failed for this very `draft`. */
    isRefused: (key: string, draft: unknown) => boolean;
    /** Whether a save runs, waits, or failed. */
    hasUnsaved: () => boolean;
}

/** Whether `failure` names refused fields, which only an edit resolves. */
export function namesFields(failure: ClientFailure): boolean {
    return (
        failure.case === "answered" && typeof failure.value.reason !== "string"
    );
}

/** The failure of `cause` when it names refused fields. */
export function fieldFailure(cause: unknown): ClientFailure | undefined {
    const failure = toFailure(cause);
    return failure !== undefined && namesFields(failure) ? failure : undefined;
}

export function createSaveQueue(): SaveQueue {
    const listeners = new Set<() => void>();
    const waiting = new Map<string, QueuedSave>();
    const failures = new Map<string, FailedSave>();
    let execution: Execution = { case: "idle" };
    let pill: PillPhase = { case: "none" };
    let status: SaveStatus = IDLE_STATUS;

    const refresh = () => {
        const next = statusOf(pill, failures, status);
        if (status === next) {
            return;
        }
        status = next;
        for (const notify of listeners) {
            notify();
        }
    };

    const showPill = (next: PillPhase) => {
        clearTimers(pill);
        pill = next;
        refresh();
    };

    const showSaving = () => showPill({ case: "saving", since: Date.now() });

    const settle = (succeeded: boolean) => {
        if (succeeded && failures.size === 0 && listeners.size > 0) {
            const timer = setTimeout(
                () => showPill({ case: "none" }),
                SAVED_HOLD_MS,
            );
            showPill({ case: "saved", timer });
        } else {
            showPill({ case: "none" });
        }
    };

    const settleAfterMinimum = (succeeded: boolean) => {
        const remaining =
            pill.case === "saving"
                ? pill.since + MIN_SAVING_MS - Date.now()
                : 0;
        if (pill.case === "saving" && remaining > 0) {
            const settleTimer = setTimeout(() => settle(succeeded), remaining);
            showPill({ ...pill, settleTimer });
        } else {
            settle(succeeded);
        }
    };

    /** Resolves whether `entry` was stored. */
    const attempt = async (entry: QueuedSave) => {
        try {
            await entry.save();
            return true;
        } catch (cause) {
            if (!entry.discarded && !waiting.has(entry.key)) {
                const { key, save, draft } = entry;
                failures.set(key, { cause, save, draft });
                refresh();
            }
            return false;
        }
    };

    const drain = async (first: QueuedSave) => {
        const drained = Promise.withResolvers<null>();
        let next: QueuedSave | undefined = first;
        let succeeded = false;
        while (next !== undefined) {
            waiting.delete(next.key);
            execution = { case: "running", current: next, drained };
            // oxlint-disable-next-line no-await-in-loop -- saves run one at a time
            const stored = await attempt(next);
            succeeded ||= stored;
            next = waiting.values().next().value;
        }
        execution = { case: "idle" };
        drained.resolve(null);
        settleAfterMinimum(succeeded);
    };

    const announceRun = () => {
        switch (pill.case) {
            case "saving":
                showPill({ case: "saving", since: pill.since });
                break;
            case "saved":
                showPill({
                    case: "saved",
                    timer: setTimeout(showSaving, SHOW_DELAY_MS),
                });
                break;
            case "none":
            case "delaySaving":
                if (listeners.size > 0) {
                    showPill({
                        case: "delaySaving",
                        timer: setTimeout(showSaving, SHOW_DELAY_MS),
                    });
                }
                break;
        }
    };

    const start = () => {
        const first = waiting.values().next().value;
        if (execution.case === "running" || first === undefined) {
            return;
        }
        announceRun();
        void drain(first);
    };

    const enqueue = (key: string, save: Save, draft: unknown) => {
        failures.delete(key);
        waiting.set(key, { key, save, draft, discarded: false });
    };

    const isBusy = () => execution.case === "running";

    return {
        subscribe: (onChange) => {
            listeners.add(onChange);
            return () => {
                listeners.delete(onChange);
                if (listeners.size === 0) {
                    showPill({ case: "none" });
                }
            };
        },
        getStatus: () => status,
        commit: (key, save, draft) => {
            enqueue(key, save, draft);
            start();
            refresh();
        },
        flush: async () => {
            if (execution.case === "running") {
                await execution.drained.promise;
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
            refresh();
        },
        discard: (key) => {
            if (key === undefined) {
                waiting.clear();
                failures.clear();
            } else {
                waiting.delete(key);
                failures.delete(key);
            }
            if (
                execution.case === "running" &&
                (key ?? execution.current.key) === execution.current.key
            ) {
                execution.current.discarded = true;
            }
            refresh();
        },
        isBusy,
        unsavedKeys: () =>
            new Set([
                ...(execution.case === "running"
                    ? [execution.current.key]
                    : []),
                ...waiting.keys(),
                ...failures.keys(),
            ]),
        hasFailed: (key) => failures.has(key),
        isRefused: (key, draft) => {
            const failed = failures.get(key);
            return failed !== undefined && failed.draft === draft;
        },
        hasUnsaved: () => isBusy() || failures.size > 0,
    };
}
