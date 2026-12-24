/** Quiet period after the last change before a non-empty draft is saved. */
export const DRAFT_SAVE_DELAY_MS = 300;

export interface DraftSyncPorts {
    read: (sessionKey: string) => Promise<string>;
    save: (sessionKey: string, text: string) => Promise<unknown>;
    onSaveFailed: (error: unknown) => void;
}

export interface DraftSync {
    /**
     * Saves each key whose draft differs between `previous` and `next`: empty
     * text at once, other text after `DRAFT_SAVE_DELAY_MS` without a further
     * change of that key.
     */
    follow: (
        previous: Readonly<Record<string, string>>,
        next: Readonly<Record<string, string>>,
    ) => void;
    /**
     * Reads the stored draft of `sessionKey` after saving its last change; null
     * when the local text is newer, because that save failed or the key changed
     * during the read.
     */
    load: (sessionKey: string) => Promise<string | null>;
    /**
     * Takes `text`, which the engine reported, as the stored draft of
     * `sessionKey`; a change still waiting for its quiet period is dropped.
     */
    adopt: (sessionKey: string, text: string) => void;
    /** Drops the change of `sessionKey` still waiting for its quiet period. */
    cancel: (sessionKey: string) => void;
    /** Saves every draft still waiting for its quiet period. */
    flush: () => void;
    /** Resolves once the queued reads and saves of `sessionKey` have ended. */
    settled: (sessionKey: string) => Promise<unknown>;
}

/**
 * Engine persistence of composer drafts keyed by session (`""` for the session
 * not created yet), running each key's reads and saves in order and reporting
 * the first failure of a key until one of its saves succeeds.
 */
export function createDraftSync(ports: DraftSyncPorts): DraftSync {
    const waiting = new Map<
        string,
        { text: string; timer: ReturnType<typeof setTimeout> }
    >();
    const stored = new Map<string, string>();
    const revisions = new Map<string, number>();
    const queues = new Map<string, Promise<unknown>>();
    const failing = new Set<string>();

    const settled = (sessionKey: string) =>
        queues.get(sessionKey) ?? Promise.resolve();

    const enqueue = <T>(sessionKey: string, task: () => Promise<T>) => {
        const run = settled(sessionKey).then(task);
        queues.set(
            sessionKey,
            run.catch(() => null),
        );
        return run;
    };

    const save = (sessionKey: string, text: string) => {
        stored.set(sessionKey, text);
        void enqueue(sessionKey, () => ports.save(sessionKey, text)).then(
            () => failing.delete(sessionKey),
            (error: unknown) => {
                if (stored.get(sessionKey) === text) {
                    stored.delete(sessionKey);
                }
                if (!failing.has(sessionKey)) {
                    failing.add(sessionKey);
                    ports.onSaveFailed(error);
                }
            },
        );
    };

    const cancel = (sessionKey: string) => {
        clearTimeout(waiting.get(sessionKey)?.timer);
        waiting.delete(sessionKey);
    };

    const saveWaiting = (sessionKey: string) => {
        const pending = waiting.get(sessionKey);
        if (pending !== undefined) {
            cancel(sessionKey);
            save(sessionKey, pending.text);
        }
    };

    const revise = (sessionKey: string) => {
        revisions.set(sessionKey, (revisions.get(sessionKey) ?? 0) + 1);
        cancel(sessionKey);
    };

    const change = (sessionKey: string, text: string) => {
        revise(sessionKey);
        if (stored.get(sessionKey) === text) {
            return;
        }
        if (text === "") {
            save(sessionKey, text);
            return;
        }
        const timer = setTimeout(
            () => saveWaiting(sessionKey),
            DRAFT_SAVE_DELAY_MS,
        );
        waiting.set(sessionKey, { text, timer });
    };

    return {
        follow: (previous, next) => {
            if (previous === next) {
                return;
            }
            for (const sessionKey of new Set([
                ...Object.keys(previous),
                ...Object.keys(next),
            ])) {
                const text = next[sessionKey] ?? "";
                if (text !== (previous[sessionKey] ?? "")) {
                    change(sessionKey, text);
                }
            }
        },
        load: async (sessionKey) => {
            saveWaiting(sessionKey);
            const revision = revisions.get(sessionKey);
            const text = await enqueue(sessionKey, () =>
                ports.read(sessionKey),
            );
            if (
                revisions.get(sessionKey) !== revision ||
                failing.has(sessionKey)
            ) {
                return null;
            }
            stored.set(sessionKey, text);
            return text;
        },
        adopt: (sessionKey, text) => {
            revise(sessionKey);
            stored.set(sessionKey, text);
        },
        cancel,
        flush: () => {
            for (const sessionKey of waiting.keys()) {
                saveWaiting(sessionKey);
            }
        },
        settled,
    };
}
