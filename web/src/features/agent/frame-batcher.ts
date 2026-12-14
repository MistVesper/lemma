const HIDDEN_FLUSH_MS = 250;

export interface FrameBatcher {
    scheduleDelta: () => void;
    flushNow: () => void;
    cancel: () => void;
}

/**
 * Coalesces high-frequency streaming delta commits onto `requestAnimationFrame`
 * while the document is visible and a `250 ms` timer while hidden, flushing
 * immediately on structural events or when the tab becomes visible.
 */
export function createFrameBatcher(onFlush: () => void): FrameBatcher {
    let dirty = false;
    let rafId: number | null = null;
    let timerId: ReturnType<typeof setTimeout> | null = null;

    const clearPending = () => {
        if (rafId !== null) {
            cancelAnimationFrame(rafId);
            rafId = null;
        }
        if (timerId !== null) {
            clearTimeout(timerId);
            timerId = null;
            document.removeEventListener("visibilitychange", handleVisibility);
        }
    };

    const flushNow = () => {
        clearPending();
        if (!dirty) {
            return;
        }
        dirty = false;
        onFlush();
    };

    function handleVisibility() {
        if (document.visibilityState !== "hidden") {
            flushNow();
        }
    }

    const scheduleDelta = () => {
        dirty = true;
        if (rafId !== null || timerId !== null) {
            return;
        }
        if (document.visibilityState === "hidden") {
            document.addEventListener("visibilitychange", handleVisibility);
            timerId = setTimeout(() => {
                timerId = null;
                document.removeEventListener(
                    "visibilitychange",
                    handleVisibility,
                );
                flushNow();
            }, HIDDEN_FLUSH_MS);
            return;
        }
        rafId = requestAnimationFrame(() => {
            rafId = null;
            flushNow();
        });
    };

    const cancel = () => {
        dirty = false;
        clearPending();
    };

    return { scheduleDelta, flushNow, cancel };
}
