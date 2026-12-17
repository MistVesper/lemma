const HIDDEN_FLUSH_MS = 250;

export interface FrameBatcher {
    scheduleDelta: () => void;
    flushNow: () => void;
    cancel: () => void;
}

/**
 * Coalesces high-frequency streaming delta commits onto the next animation
 * frame, with a `250 ms` timer that flushes instead while a hidden document
 * runs no frames; structural events flush immediately.
 */
export function createFrameBatcher(onFlush: () => void): FrameBatcher {
    let dirty = false;
    let pending: {
        frame: number;
        timer: ReturnType<typeof setTimeout>;
    } | null = null;

    const clearPending = () => {
        if (pending === null) {
            return;
        }
        cancelAnimationFrame(pending.frame);
        clearTimeout(pending.timer);
        pending = null;
    };

    const flushNow = () => {
        clearPending();
        if (!dirty) {
            return;
        }
        dirty = false;
        onFlush();
    };

    const scheduleDelta = () => {
        dirty = true;
        if (pending !== null) {
            return;
        }
        pending = {
            frame: requestAnimationFrame(flushNow),
            timer: setTimeout(flushNow, HIDDEN_FLUSH_MS),
        };
    };

    const cancel = () => {
        dirty = false;
        clearPending();
    };

    return { scheduleDelta, flushNow, cancel };
}
