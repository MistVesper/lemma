const APPLE_PLATFORM_RE = /Mac|iPhone|iPad|iPod/iu;

/**
 * True while an input method editor is composing or emitting WebKit's trailing
 * `keyCode === 229` confirmation keydown.
 */
export function isImeComposing(event: KeyboardEvent): boolean {
    // oxlint-disable-next-line typescript/no-deprecated -- WebKit emits keyCode 229 on the IME confirmation keydown after compositionend
    return event.isComposing || event.keyCode === 229;
}

/**
 * Returns true when a global keyboard shortcut should be ignored (already
 * handled, IME composing, or focused inside an editable control).
 */
export function isShortcutIgnored(event: KeyboardEvent): boolean {
    if (event.defaultPrevented || isImeComposing(event)) {
        return true;
    }
    const target = event.target;
    return (
        target instanceof Element &&
        target.closest(
            'input, textarea, select, [contenteditable]:not([contenteditable="false"])',
        ) !== null
    );
}

/**
 * Formats a primary-modifier shortcut (`⌘K` on Apple platforms, `Ctrl K`
 * elsewhere).
 */
export function formatModShortcut(
    key: string,
    platform = navigator.platform,
): string {
    const upper = key.toUpperCase();
    return APPLE_PLATFORM_RE.test(platform) ? `⌘${upper}` : `Ctrl ${upper}`;
}
