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
     * Reads the stored draft of `sessionKey` after its queued saves; null when
     * the key changed during the read, so the local text wins.
     */
    load: (sessionKey: string) => Promise<string | null>;
    /** Saves every draft still waiting for its quiet period. */
    flush: () => void;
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

    const enqueue = <T>(sessionKey: string, task: () => Promise<T>) => {
        const run = (queues.get(sessionKey) ?? Promise.resolve()).then(task);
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

    const change = (sessionKey: string, text: string) => {
        revisions.set(sessionKey, (revisions.get(sessionKey) ?? 0) + 1);
        const pending = waiting.get(sessionKey);
        if (pending !== undefined) {
            clearTimeout(pending.timer);
            waiting.delete(sessionKey);
        }
        if (stored.get(sessionKey) === text) {
            return;
        }
        if (text === "") {
            save(sessionKey, text);
            return;
        }
        const timer = setTimeout(() => {
            waiting.delete(sessionKey);
            save(sessionKey, text);
        }, DRAFT_SAVE_DELAY_MS);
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
            const revision = revisions.get(sessionKey);
            const text = await enqueue(sessionKey, () =>
                ports.read(sessionKey),
            );
            if (revisions.get(sessionKey) !== revision) {
                return null;
            }
            stored.set(sessionKey, text);
            return text;
        },
        flush: () => {
            for (const [sessionKey, { text, timer }] of waiting) {
                clearTimeout(timer);
                save(sessionKey, text);
            }
            waiting.clear();
        },
    };
}
