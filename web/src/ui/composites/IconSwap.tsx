import type { ReactNode } from "react";

/**
 * Decorative 16px cell holding two icons, of which `swapped` shows the
 * `alternate`; a change dissolves one into the other and reverses midway when
 * `swapped` flips back.
 */
export function IconSwap({
    icon,
    alternate,
    swapped,
}: {
    icon: ReactNode;
    alternate: ReactNode;
    swapped: boolean;
}) {
    return (
        <span
            aria-hidden="true"
            data-slot="icon-swap"
            className="grid size-4 place-items-center"
        >
            <span
                className="swap-layer"
                data-on={!swapped}
            >
                {icon}
            </span>
            <span
                className="swap-layer"
                data-on={swapped}
            >
                {alternate}
            </span>
        </span>
    );
}
