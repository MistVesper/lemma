import { useState, useSyncExternalStore } from "react";

import { createSaveQueue } from "./save-queue";
import type { SaveQueue } from "./save-queue";
import type { SaveStatus } from "./save-status";

/** The save queue of one page and the status it shows. */
export interface AutoSave {
    queue: SaveQueue;
    status: SaveStatus;
}

/**
 * A save queue that lives as long as the calling component; saves still running
 * once it unmounts finish without a status.
 */
export function useAutoSave(): AutoSave {
    const [queue] = useState(createSaveQueue);
    const status = useSyncExternalStore(queue.subscribe, queue.getStatus);
    return { queue, status };
}
