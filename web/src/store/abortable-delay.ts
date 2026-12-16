/**
 * Waits `ms` before a stream reconnects, ending early when `signal` aborts;
 * resolves whether the whole delay elapsed.
 */
export function abortableDelay(
    ms: number,
    signal: AbortSignal,
): Promise<boolean> {
    if (signal.aborted) {
        return Promise.resolve(false);
    }
    return new Promise((resolve) => {
        const onAbort = () => {
            clearTimeout(timer);
            resolve(false);
        };
        const timer = setTimeout(() => {
            signal.removeEventListener("abort", onAbort);
            resolve(true);
        }, ms);
        signal.addEventListener("abort", onAbort, { once: true });
    });
}
