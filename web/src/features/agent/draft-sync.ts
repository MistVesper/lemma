/** Quiet period after the last change before a non-empty draft is saved. */
export const DRAFT_SAVE_DELAY_MS = 300;

/** Whether the engine stored a draft or left it to the client in control. */
export type DraftSaveOutcome = "saved" | "refused";

interface DraftSyncPorts {
    read: (sessionKey: string) => Promise<string>;
    save: (sessionKey: string, text: string) => Promise<DraftSaveOutcome>;
    onSaveFailed: (error: unknown) => void;
}

/** What is known of the draft of one session. */
interface DraftEntry {
    /** The text last sent to or reported by the engine; undefined if unknown. */
    stored: string | undefined;
    /** Grows with every change, so that a read can tell it was overtaken. */
    revision: number;
    /** Ends with the last queued read or save. */
    queue: Promise<unknown>;
    /** Whether a failure was reported that no later save has settled. */
    failing: boolean;
    /** The change whose quiet period is running. */
    waiting: { text: string; timer: ReturnType<typeof setTimeout> } | null;
}

interface DraftSync {
    /**
     * Saves `text`, which the user left in the composer: empty text at once,
     * other text after `DRAFT_SAVE_DELAY_MS` without a further change, and
     * stored text not at all.
     */
    edit: (sessionKey: string, text: string) => void;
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
    /**
     * Drops everything known of a deleted session: unsent saves never run, and
     * the outcome of a sent one is ignored.
     */
    forget: (sessionKey: string) => void;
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
    const entries = new Map<string, DraftEntry>();

    const entryOf = (sessionKey: string): DraftEntry => {
        const known = entries.get(sessionKey);
        if (known !== undefined) {
            return known;
        }
        const entry: DraftEntry = {
            stored: undefined,
            revision: 0,
            queue: Promise.resolve(),
            failing: false,
            waiting: null,
        };
        entries.set(sessionKey, entry);
        return entry;
    };

    const enqueue = <T>(entry: DraftEntry, task: () => Promise<T>) => {
        const run = entry.queue.then(task);
        entry.queue = run.catch(() => null);
        return run;
    };

    const saveNow = async (
        sessionKey: string,
        entry: DraftEntry,
        text: string,
    ) => {
        const isForgotten = () => entries.get(sessionKey) !== entry;
        if (isForgotten()) {
            return;
        }
        try {
            const outcome = await ports.save(sessionKey, text);
            switch (outcome) {
                case "saved":
                    entry.failing = false;
                    break;
                case "refused":
                    dropStored(entry, text);
                    break;
            }
        } catch (error) {
            dropStored(entry, text);
            if (!entry.failing && !isForgotten()) {
                entry.failing = true;
                ports.onSaveFailed(error);
            }
        }
    };

    const save = (sessionKey: string, entry: DraftEntry, text: string) => {
        entry.stored = text;
        void enqueue(entry, () => saveNow(sessionKey, entry, text));
    };

    const saveWaiting = (sessionKey: string, entry: DraftEntry) => {
        const { waiting } = entry;
        if (waiting !== null) {
            stopWaiting(entry);
            save(sessionKey, entry, waiting.text);
        }
    };

    const revise = (sessionKey: string): DraftEntry => {
        const entry = entryOf(sessionKey);
        entry.revision += 1;
        stopWaiting(entry);
        return entry;
    };

    return {
        edit: (sessionKey, text) => {
            const entry = revise(sessionKey);
            if (entry.stored === text) {
                return;
            }
            if (text === "") {
                save(sessionKey, entry, text);
                return;
            }
            const timer = setTimeout(
                () => saveWaiting(sessionKey, entry),
                DRAFT_SAVE_DELAY_MS,
            );
            entry.waiting = { text, timer };
        },
        load: async (sessionKey) => {
            const entry = entryOf(sessionKey);
            saveWaiting(sessionKey, entry);
            const { revision } = entry;
            const text = await enqueue(entry, () => ports.read(sessionKey));
            if (
                entries.get(sessionKey) !== entry ||
                entry.revision !== revision ||
                entry.failing
            ) {
                return null;
            }
            entry.stored = text;
            return text;
        },
        adopt: (sessionKey, text) => {
            const entry = revise(sessionKey);
            entry.stored = text;
            entry.failing = false;
        },
        cancel: (sessionKey) => {
            const entry = entries.get(sessionKey);
            if (entry !== undefined) {
                stopWaiting(entry);
            }
        },
        forget: (sessionKey) => {
            const entry = entries.get(sessionKey);
            if (entry !== undefined) {
                stopWaiting(entry);
                entries.delete(sessionKey);
            }
        },
        flush: () => {
            for (const [sessionKey, entry] of entries) {
                saveWaiting(sessionKey, entry);
            }
        },
        settled: (sessionKey) =>
            entries.get(sessionKey)?.queue ?? Promise.resolve(),
    };
}

function stopWaiting(entry: DraftEntry): void {
    if (entry.waiting !== null) {
        clearTimeout(entry.waiting.timer);
        entry.waiting = null;
    }
}

/** Forgets that `text` is stored, unless a later text took its place. */
function dropStored(entry: DraftEntry, text: string): void {
    if (entry.stored === text) {
        entry.stored = undefined;
    }
}
