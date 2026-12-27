import { isValidElement, useId, useMemo, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";

import {
    Popover,
    PopoverContent,
    PopoverTrigger,
} from "@/ui/primitives/popover";
import { ScrollArea } from "@/ui/primitives/scroll-area";

import { AnchoredPickerGroupView } from "./AnchoredPickerGroupView";
import type {
    AnchoredPickerGroup,
    AnchoredPickerItem,
} from "./AnchoredPickerGroupView";
import { SearchInput } from "./SearchInput";

export type {
    AnchoredPickerGroup,
    AnchoredPickerItem,
} from "./AnchoredPickerGroupView";

interface AnchoredPickerFooterAction {
    label: string;
    onSelect: () => void;
}

interface AnchoredPickerProps {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    trigger: ReactNode;
    header?: ReactNode;
    searchPlaceholder: string;
    emptyText: string;
    groups: AnchoredPickerGroup[];
    footerAction?: AnchoredPickerFooterAction | undefined;
    side?: "top" | "bottom" | undefined;
    multiple?: boolean | undefined;
}

/**
 * 340px anchored searchable picker popover with grouped options, keyboard
 * navigation from the search field, and optional `header` controls above it.
 * Choosing an option closes the picker unless `multiple` options can be
 * selected.
 */
export function AnchoredPicker({
    open,
    onOpenChange,
    trigger,
    header,
    searchPlaceholder,
    emptyText,
    groups,
    footerAction,
    side = "bottom",
    multiple = false,
}: AnchoredPickerProps) {
    const baseId = useId();
    const [query, setQuery] = useState("");
    const [activeIndex, setActiveIndex] = useState(0);
    const searchInputRef = useRef<HTMLInputElement>(null);

    const handleOpenChange = (nextOpen: boolean) => {
        if (!nextOpen) {
            setQuery("");
            setActiveIndex(0);
        }
        onOpenChange(nextOpen);
    };

    const { groupedEntries, flatItems } = useMemo(() => {
        const needle = query.trim().toLowerCase();
        const filtered =
            needle === ""
                ? groups.filter(
                      (group) =>
                          group.items.length > 0 ||
                          (group.actionLabel !== undefined &&
                              group.onAction !== undefined),
                  )
                : groups
                      .map((group) => ({
                          ...group,
                          items: group.items.filter(
                              (item) =>
                                  item.label.toLowerCase().includes(needle) ||
                                  (item.sublabel
                                      ?.toLowerCase()
                                      .includes(needle) ??
                                      false),
                          ),
                      }))
                      .filter((group) => group.items.length > 0);
        const flat: AnchoredPickerItem[] = [];
        const entries = filtered.map((group) => {
            const offset = flat.length;
            flat.push(...group.items);
            return { group, offset };
        });
        return { groupedEntries: entries, flatItems: flat };
    }, [groups, query]);

    const safeIndex =
        flatItems.length === 0
            ? -1
            : Math.min(activeIndex, flatItems.length - 1);
    const activeItem = flatItems[safeIndex];
    const activeOptionId =
        activeItem === undefined ? undefined : `${baseId}-opt-${activeItem.id}`;

    const selectItem = (item: AnchoredPickerItem) => {
        item.onSelect();
        if (!multiple) {
            handleOpenChange(false);
        }
    };

    const moveActive = (step: 1 | -1) => {
        const nextIndex =
            (safeIndex + step + flatItems.length) % flatItems.length;
        const nextItem = flatItems[nextIndex];
        setActiveIndex(nextIndex);
        if (nextItem !== undefined) {
            document
                .querySelector(`#${CSS.escape(`${baseId}-opt-${nextItem.id}`)}`)
                ?.scrollIntoView({ block: "nearest" });
        }
    };

    const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
        if (event.target !== searchInputRef.current) {
            return;
        }
        if (event.key === "Escape") {
            event.preventDefault();
            handleOpenChange(false);
            return;
        }
        if (event.key === "ArrowDown" && flatItems.length > 0) {
            event.preventDefault();
            moveActive(1);
        } else if (event.key === "ArrowUp" && flatItems.length > 0) {
            event.preventDefault();
            moveActive(-1);
        } else if (event.key === "Enter" && activeItem !== undefined) {
            event.preventDefault();
            selectItem(activeItem);
        }
    };

    return (
        <Popover
            open={open}
            onOpenChange={handleOpenChange}
        >
            {isValidElement(trigger) ? (
                <PopoverTrigger render={trigger} />
            ) : (
                <PopoverTrigger>{trigger}</PopoverTrigger>
            )}
            <PopoverContent
                align="start"
                side={side}
                sideOffset={10}
                initialFocus={searchInputRef}
                onKeyDown={handleKeyDown}
                className="w-85 overflow-hidden"
            >
                {header !== undefined && (
                    <div className="border-b border-border p-1">{header}</div>
                )}
                <SearchInput
                    inputRef={searchInputRef}
                    variant="flush"
                    value={query}
                    onChange={(event) => {
                        setQuery(event.currentTarget.value);
                        setActiveIndex(0);
                    }}
                    placeholder={searchPlaceholder}
                    role="combobox"
                    aria-expanded={open}
                    aria-autocomplete="list"
                    aria-controls={`${baseId}-list`}
                    aria-activedescendant={activeOptionId}
                />
                <ScrollArea
                    fade
                    className="max-h-[min(18rem,28vh)]"
                    viewportProps={{
                        id: `${baseId}-list`,
                        role: "listbox",
                        tabIndex: -1,
                        "aria-label": searchPlaceholder,
                        "aria-multiselectable": multiple || undefined,
                    }}
                >
                    <div
                        role="presentation"
                        className="p-1"
                    >
                        {groupedEntries.length === 0 ? (
                            <div
                                role="presentation"
                                className="px-2 py-6 text-center text-small text-text-secondary"
                            >
                                {emptyText}
                            </div>
                        ) : (
                            groupedEntries.map(({ group, offset }) => (
                                <AnchoredPickerGroupView
                                    key={group.id}
                                    baseId={baseId}
                                    group={group}
                                    offset={offset}
                                    safeIndex={safeIndex}
                                    onHoverIndex={setActiveIndex}
                                    onSelectItem={selectItem}
                                />
                            ))
                        )}
                    </div>
                </ScrollArea>
                {footerAction !== undefined && (
                    <div className="border-t border-border p-1">
                        <button
                            type="button"
                            onClick={() => {
                                footerAction.onSelect();
                                handleOpenChange(false);
                            }}
                            className="flex w-full cursor-pointer items-center rounded-md px-2 py-1.5 text-left text-small text-text-secondary transition-colors hover:bg-hover hover:text-text focus-visible:bg-hover focus-visible:text-text focus-visible:outline-hidden active:bg-selected contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid"
                        >
                            {footerAction.label}
                        </button>
                    </div>
                )}
            </PopoverContent>
        </Popover>
    );
}
