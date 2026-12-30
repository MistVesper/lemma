import { useShallow } from "zustand/react/shallow";

import { useActiveSessionStore } from "./store";

/** The key and question of each turn, unchanged while replies stream. */
export function useSessionOutline(): { id: string; label: string }[] {
    const keys = useActiveSessionStore(
        useShallow(({ turns }) => turns.map(({ key }) => key)),
    );
    const questions = useActiveSessionStore(
        useShallow(({ turns }) => turns.map(({ question }) => question)),
    );
    return keys.map((id, index) => ({ id, label: questions[index] ?? "" }));
}
