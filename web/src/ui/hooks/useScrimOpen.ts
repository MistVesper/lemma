import { useSyncExternalStore } from "react";

const listeners = new Set<() => void>();
let openScrims = 0;

/**
 * Ref of a modal's backdrop element, which counts as an open scrim while it is
 * in the page.
 */
export function trackScrim(backdrop: HTMLElement | null) {
    if (backdrop === null) {
        return;
    }
    changeOpenScrims(1);
    return () => changeOpenScrims(-1);
}

/** Whether the scrim of a modal covers the page. */
export function useScrimOpen(): boolean {
    return useSyncExternalStore(subscribe, () => openScrims > 0);
}

function changeOpenScrims(delta: number): void {
    openScrims += delta;
    for (const notify of listeners) {
        notify();
    }
}

function subscribe(onChange: () => void): () => void {
    listeners.add(onChange);
    return () => {
        listeners.delete(onChange);
    };
}
