import type { ReactNode } from "react";

interface ConfigLineProps {
    label: string;
    children: ReactNode;
}

/** One labelled control row inside a feature card. */
export function ConfigLine({ label, children }: ConfigLineProps) {
    return (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
            <span className="w-36 shrink-0 text-small text-muted-foreground">
                {label}
            </span>
            {children}
        </div>
    );
}
