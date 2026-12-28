import type { FocusEvent, KeyboardEvent, ReactNode } from "react";

import { isImeComposing } from "@/ui/lib/shortcut";

/**
 * Fields that are saved together: `onCommit` runs once the focus leaves all of
 * them and on Enter in one of their text fields. It adds no box of its own.
 */
export function CommitUnit({
    onCommit,
    children,
}: {
    onCommit: () => void;
    children: ReactNode;
}) {
    return (
        <div
            role="presentation"
            data-slot="commit-unit"
            className="contents"
            onBlur={(event) => {
                if (leavesUnit(event)) {
                    onCommit();
                }
            }}
            onKeyDown={(event) => {
                if (confirmsField(event)) {
                    onCommit();
                }
            }}
        >
            {children}
        </div>
    );
}

/**
 * Whether the focus went elsewhere on the page. Switching to another window
 * blurs a field that stays the active element of the page.
 */
function leavesUnit({
    currentTarget,
    relatedTarget,
}: FocusEvent<HTMLElement>): boolean {
    const focused = relatedTarget ?? document.activeElement;
    return !(focused instanceof Node && currentTarget.contains(focused));
}

function confirmsField({
    key,
    nativeEvent,
    target,
}: KeyboardEvent<HTMLElement>): boolean {
    return (
        key === "Enter" &&
        target instanceof HTMLInputElement &&
        !isImeComposing(nativeEvent)
    );
}
