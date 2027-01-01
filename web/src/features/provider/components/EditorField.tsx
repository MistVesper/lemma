import type { ReactNode } from "react";

import { Label } from "@/ui/primitives/label";

interface EditorFieldProps {
    label: string;
    htmlFor: string;
    children: ReactNode;
}

/** A form control of the model editor below its label. */
export function EditorField({ label, htmlFor, children }: EditorFieldProps) {
    return (
        <div className="flex min-w-0 flex-col gap-2">
            <span className="text-text-secondary">
                <Label htmlFor={htmlFor}>{label}</Label>
            </span>
            {children}
        </div>
    );
}
