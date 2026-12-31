import type { SessionSettings } from "@/gen/wire/SessionSettings";

import { sessionSettingsEqual } from "./session-request";

/**
 * Whether the engine stored request settings or left them to the client in
 * control.
 */
export type SessionRequestSaveOutcome = "saved" | "refused";

interface SessionRequestSyncPorts {
    read: (sessionKey: string) => Promise<SessionSettings>;
    save: (
        sessionKey: string,
        settings: SessionSettings,
    ) => Promise<SessionRequestSaveOutcome>;
    onSaveFailed: (error: unknown) => void;
}

interface SessionRequestEntry {
    stored: SessionSettings | undefined;
    revision: number;
    queue: Promise<unknown>;
    failing: boolean;
}

export interface SessionRequestSync {
    edit: (sessionKey: string, settings: SessionSettings) => void;
    load: (sessionKey: string) => Promise<SessionSettings | null>;
    adopt: (sessionKey: string, settings: SessionSettings) => void;
    forget: (sessionKey: string) => void;
    settled: (sessionKey: string) => Promise<unknown>;
}

/**
 * Engine persistence of per-session request settings keyed by session (`""` for
 * the session not created yet), running each key's reads and saves in order and
 * reporting the first failure of a key until one of its saves succeeds.
 */
export function createSessionRequestSync(
    ports: SessionRequestSyncPorts,
): SessionRequestSync {
    const entries = new Map<string, SessionRequestEntry>();

    const entryOf = (sessionKey: string): SessionRequestEntry => {
        const known = entries.get(sessionKey);
        if (known !== undefined) {
            return known;
        }
        const entry: SessionRequestEntry = {
            stored: undefined,
            revision: 0,
            queue: Promise.resolve(),
            failing: false,
        };
        entries.set(sessionKey, entry);
        return entry;
    };

    const enqueue = <T>(entry: SessionRequestEntry, task: () => Promise<T>) => {
        const run = entry.queue.then(task);
        entry.queue = run.catch(() => null);
        return run;
    };

    const saveNow = async (
        sessionKey: string,
        entry: SessionRequestEntry,
        settings: SessionSettings,
    ) => {
        const isForgotten = () => entries.get(sessionKey) !== entry;
        if (isForgotten()) {
            return;
        }
        try {
            const outcome = await ports.save(sessionKey, settings);
            switch (outcome) {
                case "saved":
                    entry.failing = false;
                    break;
                case "refused":
                    dropStored(entry, settings);
                    break;
            }
        } catch (error) {
            dropStored(entry, settings);
            if (!entry.failing && !isForgotten()) {
                entry.failing = true;
                ports.onSaveFailed(error);
            }
        }
    };

    return {
        edit: (sessionKey, settings) => {
            const entry = entryOf(sessionKey);
            entry.revision += 1;
            if (
                entry.stored !== undefined &&
                sessionSettingsEqual(entry.stored, settings)
            ) {
                return;
            }
            entry.stored = settings;
            void enqueue(entry, () => saveNow(sessionKey, entry, settings));
        },
        load: async (sessionKey) => {
            const entry = entryOf(sessionKey);
            const { revision } = entry;
            const settings = await enqueue(entry, () => ports.read(sessionKey));
            if (
                entries.get(sessionKey) !== entry ||
                entry.revision !== revision ||
                entry.failing
            ) {
                return null;
            }
            entry.stored = settings;
            return settings;
        },
        adopt: (sessionKey, settings) => {
            const entry = entryOf(sessionKey);
            entry.revision += 1;
            entry.stored = settings;
            entry.failing = false;
        },
        forget: (sessionKey) => {
            entries.delete(sessionKey);
        },
        settled: (sessionKey) =>
            entries.get(sessionKey)?.queue ?? Promise.resolve(),
    };
}

function dropStored(
    entry: SessionRequestEntry,
    settings: SessionSettings,
): void {
    if (
        entry.stored !== undefined &&
        sessionSettingsEqual(entry.stored, settings)
    ) {
        entry.stored = undefined;
    }
}
