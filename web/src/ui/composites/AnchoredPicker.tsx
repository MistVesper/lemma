import { useId, useMemo, useRef, useState } from "react";
import type { KeyboardEvent, ReactElement, ReactNode } from "react";

import { cn } from "@/ui/lib/cn";
import {
    Popover,
    PopoverContent,
    PopoverTrigger,
} from "@/ui/primitives/popover";
import { ScrollArea } from "@/ui/primitives/scroll-area";

import { AnchoredPickerGroupView } from "./AnchoredPickerGroupView";
import { SearchInput } from "./SearchInput";

export interface AnchoredPickerItem {
    id: string;
    label: string;
    sublabel?: string | undefined;
    mono?: boolean;
    /** Extra line below the texts. */
    detail?: ReactNode;
    /** Text the search matches besides the label and sublabel. */
    keywords?: string | undefined;
    /** Lists the item only for a matching search; choosing it closes the picker. */
    searchOnly?: boolean | undefined;
    selected?: boolean;
    /** Replaces the check of a selected item at the end of the row. */
    trailing?: ReactNode;
    onSelect: () => void;
}

export interface AnchoredPickerGroup {
    id: string;
    label?: string;
    /** Muted text at the end of the header that `label` starts. */
    meta?: string;
    items: AnchoredPickerItem[];
}

interface AnchoredPickerFooterAction {
    label: string;
    onSelect: () => void;
}

interface AnchoredPickerProps {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    trigger: ReactElement;
    header?: ReactNode;
    searchPlaceholder: string;
    /** Shown when no item matches the search. */
    emptyText: string;
    /** Shown instead of `emptyText` while the search is blank. */
    exhaustedText?: string | undefined;
    groups: AnchoredPickerGroup[];
    /** Draws a line between groups while the search is blank. */
    divided?: boolean | undefined;
    footerAction?: AnchoredPickerFooterAction | undefined;
    multiple?: boolean | undefined;
    /**
     * Where the trigger stands: `composer` opens a 340px popup clear of the
     * composer, and `toolbar` a taller 392px one aligned to the trigger's end.
     */
    placement?: "composer" | "toolbar" | undefined;
}

/**
 * Anchored searchable picker popover with grouped options, keyboard navigation
 * from the search field, and optional `header` controls above it. Choosing an
 * option closes the picker unless `multiple` options can be selected.
 */
export function AnchoredPicker({
    open,
    onOpenChange,
    trigger,
    header,
    searchPlaceholder,
    emptyText,
    exhaustedText = emptyText,
    groups,
    divided = false,
    footerAction,
    multiple = false,
    placement = "composer",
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

    const needle = query.trim().toLowerCase();
    const { groupedEntries, flatItems } = useMemo(() => {
        const matches = (text: string | undefined) =>
            text?.toLowerCase().includes(needle) ?? false;
        const filtered = groups
            .map((group) => {
                const matched = matches(group.label) || matches(group.meta);
                return {
                    ...group,
                    items: group.items.filter(
                        (item) =>
                            (needle !== "" || item.searchOnly !== true) &&
                            (matched ||
                                matches(item.label) ||
                                matches(item.sublabel) ||
                                matches(item.keywords)),
                    ),
                };
            })
            .filter((group) => group.items.length > 0);
        const flat: AnchoredPickerItem[] = [];
        const entries = filtered.map((group) => {
            const offset = flat.length;
            flat.push(...group.items);
            return { group, offset };
        });
        return { groupedEntries: entries, flatItems: flat };
    }, [groups, needle]);

    const safeIndex =
        flatItems.length === 0
            ? -1
            : Math.min(activeIndex, flatItems.length - 1);
    const activeItem = flatItems[safeIndex];
    const activeOptionId =
        activeItem === undefined ? undefined : `${baseId}-opt-${activeItem.id}`;

    const selectItem = (item: AnchoredPickerItem) => {
        item.onSelect();
        if (!multiple || item.searchOnly === true) {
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
            <PopoverTrigger render={trigger} />
            <PopoverContent
                align={placement === "toolbar" ? "end" : "start"}
                sideOffset={placement === "toolbar" ? 4 : 16}
                initialFocus={searchInputRef}
                onKeyDown={handleKeyDown}
                className={cn(
                    "overflow-hidden",
                    placement === "toolbar" ? "w-98" : "w-85",
                )}
            >
                {header !== undefined && (
                    <div className="border-b border-border p-1">{header}</div>
                )}
                <SearchInput
                    inputRef={searchInputRef}
                    variant="flush"
                    value={query}
                    onValueChange={(next) => {
                        setQuery(next);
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
                    className={
                        placement === "toolbar"
                            ? "max-h-[min(28rem,50vh)]"
                            : "max-h-[min(18rem,28vh)]"
                    }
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
                                {needle === "" ? exhaustedText : emptyText}
                            </div>
                        ) : (
                            groupedEntries.map(({ group, offset }) => (
                                <AnchoredPickerGroupView
                                    key={group.id}
                                    baseId={baseId}
                                    divided={
                                        divided && needle === "" && offset > 0
                                    }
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
