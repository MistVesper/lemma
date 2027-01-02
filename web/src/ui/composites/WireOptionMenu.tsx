import ChevronsUpDownIcon from "lucide-react/icons/chevrons-up-down";
import PlusIcon from "lucide-react/icons/plus";
import XIcon from "lucide-react/icons/x";

import { Button } from "@/ui/primitives/button";
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuGroup,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuRadioGroup,
    DropdownMenuRadioItem,
    DropdownMenuTrigger,
} from "@/ui/primitives/dropdown-menu";

import { WireOptionLabel } from "./WireOptionLabel";
import type { WireOption } from "./WireOptionLabel";

interface WireOptionMenuProps {
    label: string;
    unsetLabel: string;
    /** Heading of the wire values, each with a button that offers or drops it. */
    optionsLabel: string;
    addLabel: (wire: string) => string;
    removeLabel: (wire: string) => string;
    value: string | undefined;
    choices: readonly WireOption<string>[];
    allowed: readonly string[];
    onValueChange: (value: string | undefined) => void;
    onAllowedChange: (allowed: string[]) => void;
}

/**
 * Picks one of the `allowed` wire values of a parameter, or `unsetLabel` to
 * omit its field, and edits which of its `choices` are allowed; the last
 * allowed value stays.
 */
export function WireOptionMenu({
    label,
    unsetLabel,
    optionsLabel,
    addLabel,
    removeLabel,
    value,
    choices,
    allowed,
    onValueChange,
    onAllowedChange,
}: WireOptionMenuProps) {
    const selected = choices.find(({ wire }) => wire === value);
    const toggle = (toggled: string) =>
        onAllowedChange(
            choices
                .map(({ wire }) => wire)
                .filter(
                    (wire) => allowed.includes(wire) !== (wire === toggled),
                ),
        );
    return (
        <DropdownMenu>
            <DropdownMenuTrigger
                render={
                    <Button
                        type="button"
                        variant="outline"
                        className="w-full justify-between rounded-lg pr-2 pl-2.5 font-normal"
                    />
                }
            >
                <span className="sr-only">{label}</span>
                {selected === undefined ? (
                    <span className="truncate">{unsetLabel}</span>
                ) : (
                    <WireOptionLabel
                        label={selected.label}
                        wire={selected.wire}
                    />
                )}
                <ChevronsUpDownIcon
                    aria-hidden="true"
                    className="text-text-secondary"
                />
            </DropdownMenuTrigger>
            <DropdownMenuContent className="w-auto min-w-(--anchor-width)">
                <DropdownMenuRadioGroup
                    value={value ?? null}
                    onValueChange={(next: unknown) =>
                        onValueChange(allowed.find((wire) => wire === next))
                    }
                >
                    <DropdownMenuRadioItem
                        value={null}
                        closeOnClick
                    >
                        {unsetLabel}
                    </DropdownMenuRadioItem>
                    <DropdownMenuGroup>
                        <DropdownMenuLabel>{optionsLabel}</DropdownMenuLabel>
                        {choices.map(({ wire, label: name }) => {
                            const offered = allowed.includes(wire);
                            return (
                                <div
                                    key={wire}
                                    role="presentation"
                                    className="flex items-center"
                                >
                                    <DropdownMenuRadioItem
                                        value={wire}
                                        disabled={!offered}
                                        closeOnClick
                                        className="min-w-0 flex-1"
                                    >
                                        <WireOptionLabel
                                            label={name}
                                            wire={wire}
                                        />
                                    </DropdownMenuRadioItem>
                                    <DropdownMenuItem
                                        closeOnClick={false}
                                        disabled={
                                            offered && allowed.length === 1
                                        }
                                        aria-label={
                                            offered
                                                ? removeLabel(wire)
                                                : addLabel(wire)
                                        }
                                        className="w-8 shrink-0 justify-center px-0 text-text-secondary"
                                        onClick={() => toggle(wire)}
                                    >
                                        {offered ? (
                                            <XIcon className="size-3.5" />
                                        ) : (
                                            <PlusIcon className="size-3.5" />
                                        )}
                                    </DropdownMenuItem>
                                </div>
                            );
                        })}
                    </DropdownMenuGroup>
                </DropdownMenuRadioGroup>
            </DropdownMenuContent>
        </DropdownMenu>
    );
}
