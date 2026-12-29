import { cn } from "@/ui/lib/cn";
import { DrawnCheck } from "@/ui/primitives/drawn-check";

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
    /** Muted text at the end of the header that `label` starts. */
    meta?: string;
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
    const metaId = `${labelId}-meta`;

    return (
        <div
            role="group"
            aria-labelledby={
                group.label === undefined
                    ? undefined
                    : group.meta === undefined
                      ? labelId
                      : `${labelId} ${metaId}`
            }
            className="pb-1"
        >
            {group.label !== undefined && (
                <div
                    role="presentation"
                    className="flex items-baseline justify-between gap-2 px-2 pt-2 pb-1 text-caption text-text-tertiary"
                >
                    <span
                        id={labelId}
                        className="min-w-0 truncate font-medium"
                    >
                        {group.label}
                    </span>
                    {group.meta !== undefined && (
                        <span
                            id={metaId}
                            className="shrink-0 font-normal"
                        >
                            {group.meta}
                        </span>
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
                        className="flex w-full cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-left text-small text-text transition-colors duration-fast ease-enter outline-none active:bg-selected motion-reduce:transition-none data-active:bg-hover data-active:outline-hidden contrast-more:data-active:outline-2 contrast-more:data-active:-outline-offset-2 contrast-more:data-active:outline-text contrast-more:data-active:outline-solid forced-colors:data-active:-outline-offset-2"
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
                            <DrawnCheck className="size-4" />
                        )}
                    </button>
                );
            })}
        </div>
    );
}
