import type { ReactNode } from "react";

/**
 * One exchange: the `question` in a bubble at the end edge with its `time` on
 * hover or keyboard focus, the reply in `children`, and an `actions` row that
 * takes a stronger text color under the same conditions.
 */
export function Message({
    question,
    time,
    actions,
    children,
}: {
    question: string;
    time: string;
    actions?: ReactNode;
    children?: ReactNode;
}) {
    return (
        <div
            data-slot="message"
            className="group/message flex flex-col gap-4"
        >
            <div className="flex flex-row-reverse items-end gap-2">
                <div className="max-w-82/100 min-w-0 rounded-xl bg-fill px-4 py-2 text-reading wrap-break-word whitespace-pre-wrap text-text">
                    {question}
                </div>
                <time className="shrink-0 pb-1 text-caption text-text-tertiary tabular-nums opacity-0 transition-opacity duration-fast ease-enter group-hover/message:opacity-100 group-has-focus-visible/message:opacity-100 motion-reduce:transition-none pointer-coarse:opacity-100">
                    {time}
                </time>
            </div>
            <div className="flex flex-col gap-2 empty:hidden">
                {children}
                {actions !== undefined && (
                    <div className="flex stagger-children flex-wrap items-center gap-1 text-caption text-text-tertiary transition-colors duration-base ease-enter group-hover/message:text-text-secondary group-has-focus-visible/message:text-text-secondary motion-reduce:transition-none">
                        {actions}
                    </div>
                )}
            </div>
        </div>
    );
}
