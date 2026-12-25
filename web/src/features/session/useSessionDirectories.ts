import { create } from "zustand";
import { useShallow } from "zustand/react/shallow";

import type { ListedSession } from "@/gen/surface/ListedSession";
import {
    readStoredValue,
    useStoredValue,
    writeStoredValue,
} from "@/store/useStoredValue";
import type { StoredCodec } from "@/store/useStoredValue";

import { useSessionStore } from "./store";

const RECENT_DIRECTORIES_KEY = "lemma.recentDirectories";
const MAX_RECENT_DIRECTORIES = 8;

interface NewSessionDirectories {
    /** Directories the next session is bound to, in the order of the engine. */
    directories: string[];
    /** Directories chosen before and those of every listed session. */
    recentDirectories: string[];
    selectDirectories: (directories: string[]) => void;
}

const useSelectedDirectoriesStore = create<{
    selected: string[];
    setSelected: (selected: string[]) => void;
}>()((set) => ({ selected: [], setSelected: (selected) => set({ selected }) }));

const RECENT_DIRECTORIES_CODEC: StoredCodec<string[]> = {
    parse: (raw) => {
        if (raw === null) {
            return [];
        }
        try {
            const parsed: unknown = JSON.parse(raw);
            if (!Array.isArray(parsed)) {
                return [];
            }
            const seen = new Set<string>();
            const result: string[] = [];
            for (const item of parsed) {
                if (
                    typeof item === "string" &&
                    item !== "" &&
                    !seen.has(item)
                ) {
                    seen.add(item);
                    result.push(item);
                }
            }
            return result;
        } catch {
            return [];
        }
    },
    serialize: (directories) => JSON.stringify(directories),
};

/** The directories bound to session `id`; undefined while it is not listed. */
export function useSessionDirectories(id: string): string[] | undefined {
    return useSessionStore(
        useShallow(
            ({ list }) =>
                list.find(({ session }) => session.id === id)?.session
                    .directories,
        ),
    );
}

/**
 * The shared directory selection of the new session, empty for a scratch
 * directory of its own, with the recent directories to choose from.
 */
export function useNewSessionDirectories(): NewSessionDirectories {
    const sessions = useSessionStore((state) => state.list);
    const { selected, setSelected } = useSelectedDirectoriesStore();
    const [storedRecent, setStoredRecent] = useStoredValue(
        RECENT_DIRECTORIES_KEY,
        RECENT_DIRECTORIES_CODEC,
    );

    const selectDirectories = (directories: string[]) => {
        setSelected(directories.toSorted());
        if (directories.length > 0) {
            setStoredRecent(
                [...new Set([...directories, ...storedRecent])].slice(
                    0,
                    MAX_RECENT_DIRECTORIES,
                ),
            );
        }
    };

    return {
        directories: selected,
        recentDirectories: mergeRecentDirectories(storedRecent, sessions),
        selectDirectories,
    };
}

/**
 * Drops the deleted `directory` from the selection of the new session and from
 * the directories chosen before.
 */
export function forgetDirectory(directory: string): void {
    const { selected, setSelected } = useSelectedDirectoriesStore.getState();
    setSelected(selected.filter((kept) => kept !== directory));
    writeStoredValue(
        RECENT_DIRECTORIES_KEY,
        RECENT_DIRECTORIES_CODEC,
        readStoredValue(
            RECENT_DIRECTORIES_KEY,
            RECENT_DIRECTORIES_CODEC,
        ).filter((kept) => kept !== directory),
    );
}

function mergeRecentDirectories(
    stored: readonly string[],
    sessions: readonly ListedSession[],
): string[] {
    return [
        ...new Set([
            ...stored,
            ...sessions.flatMap(({ session }) => session.directories),
        ]),
    ];
}
