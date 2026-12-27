import { CheckIcon } from "lucide-react";

import { cn } from "@/ui/lib/cn";

export interface AnchoredPickerItem {
    id: string;
    label: string;
    sublabel?: string | undefined;
    mono?: boolean;
    selected?: boolean;
    onSelect: () => void;
}

export interface AnchoredPickerGroup {
    id: string;
    label?: string;
    actionLabel?: string;
    onAction?: () => void;
    items: AnchoredPickerItem[];
}

export function AnchoredPickerGroupView({
    baseId,
    group,
    offset,
    safeIndex,
    onHoverIndex,
    onSelectItem,
}: {
    baseId: string;
    group: AnchoredPickerGroup;
    offset: number;
    safeIndex: number;
    onHoverIndex: (index: number) => void;
    onSelectItem: (item: AnchoredPickerItem) => void;
}) {
    const labelId = `${baseId}-grp-${group.id}`;
    const hasAction =
        group.actionLabel !== undefined && group.onAction !== undefined;

    return (
        <div
            role="group"
            aria-labelledby={group.label === undefined ? undefined : labelId}
            className="pb-1"
        >
            {(group.label !== undefined || hasAction) && (
                <div
                    role="presentation"
                    className="flex items-center justify-between px-2 pt-2 pb-1"
                >
                    {group.label !== undefined && (
                        <span
                            id={labelId}
                            className="text-caption font-medium text-text-tertiary"
                        >
                            {group.label}
                        </span>
                    )}
                    {hasAction && (
                        <button
                            type="button"
                            onClick={group.onAction}
                            className="cursor-pointer rounded-sm px-1 text-caption text-text-secondary transition-colors hover:text-text focus-visible:text-text focus-visible:outline-hidden contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid"
                        >
                            {group.actionLabel}
                        </button>
                    )}
                </div>
            )}
            {group.items.map((item, localIndex) => {
                const itemIndex = offset + localIndex;
                const active = itemIndex === safeIndex;
                return (
                    <button
                        key={item.id}
                        id={`${baseId}-opt-${item.id}`}
                        type="button"
                        role="option"
                        aria-selected={item.selected === true}
                        data-active={active ? "" : undefined}
                        tabIndex={-1}
                        onMouseDown={(event) => event.preventDefault()}
                        onMouseMove={() => onHoverIndex(itemIndex)}
                        onClick={() => onSelectItem(item)}
                        className="flex w-full cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-left text-small text-text outline-none hover:bg-hover active:bg-selected data-active:bg-hover data-active:outline-hidden contrast-more:data-active:outline-2 contrast-more:data-active:-outline-offset-2 contrast-more:data-active:outline-text contrast-more:data-active:outline-solid"
                    >
                        <span className="min-w-0 flex-1">
                            <span
                                className={cn(
                                    "block truncate",
                                    item.mono === true &&
                                        item.sublabel === undefined &&
                                        "font-mono text-caption",
                                )}
                            >
                                {item.label}
                            </span>
                            {item.sublabel !== undefined && (
                                <span
                                    className={cn(
                                        "block truncate text-caption text-text-tertiary",
                                        item.mono === true && "font-mono",
                                    )}
                                >
                                    {item.sublabel}
                                </span>
                            )}
                        </span>
                        {item.selected === true && (
                            <CheckIcon
                                aria-hidden="true"
                                className="size-4 shrink-0 text-text"
                            />
                        )}
                    </button>
                );
            })}
        </div>
    );
}
