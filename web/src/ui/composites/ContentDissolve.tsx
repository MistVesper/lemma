import { useState } from "react";
import type { ReactNode } from "react";

/**
 * Page sections that belong to `contentKey`: another key replaces them and
 * fades the new ones in, while the first ones show at once.
 */
export function ContentDissolve({
    contentKey,
    children,
}: {
    contentKey: string;
    children: ReactNode;
}) {
    const [shown, setShown] = useState({ key: contentKey, replaced: false });
    if (shown.key !== contentKey) {
        setShown({ key: contentKey, replaced: true });
    }

    return (
        <div
            key={contentKey}
            data-slot="content-dissolve"
            data-replaced={shown.replaced ? "" : undefined}
            className="flex flex-col gap-6 data-replaced:animate-content-dissolve"
        >
            {children}
        </div>
    );
}
