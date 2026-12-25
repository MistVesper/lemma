/** Ref callback that focuses its element once it is on the page. */
export function focusOnMount(element: HTMLElement | null): void {
    element?.focus();
}
