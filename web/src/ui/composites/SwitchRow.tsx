import type { ReactNode } from "react";

import { Switch } from "@/ui/primitives/switch";

interface SwitchRowProps {
    /** Accessible name of the switch. */
    label: string;
    checked: boolean;
    onCheckedChange: (checked: boolean) => void;
    children: ReactNode;
}

/** A switch before the details it stands for; clicking anywhere toggles it. */
export function SwitchRow({
    label,
    checked,
    onCheckedChange,
    children,
}: SwitchRowProps) {
    return (
        <label
            data-slot="switch-row"
            className="-mx-2 flex min-w-0 cursor-pointer items-start gap-3 rounded-md p-2 transition-colors duration-fast ease-enter hover:bg-hover motion-reduce:transition-none"
        >
            <Switch
                aria-label={label}
                checked={checked}
                onCheckedChange={onCheckedChange}
            />
            <span className="min-w-0 flex-1">{children}</span>
        </label>
    );
}
