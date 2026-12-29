import type { KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";

import type { TreeRow } from "@/gen/surface/TreeRow";
import { TreeItem } from "@/ui/composites/TreeItem";
import { cn } from "@/ui/lib/cn";
import { formatClockTime } from "@/ui/lib/format-duration";
import { Badge } from "@/ui/primitives/badge";
import { Button } from "@/ui/primitives/button";
import { Input } from "@/ui/primitives/input";

import { TreeRowRail } from "./TreeRowRail";

function focusInput(el: HTMLInputElement | null) {
    el?.focus();
}

/**
 * One WAI-ARIA `treeitem` row of the session tree drawer with 16px fork rails,
 * roving `tabIndex`, keyboard navigation, and inline label editing.
 */
export function TreePaneRow({
    row,
    title,
    active,
    isEditing,
    draft,
    rowRef,
    onFocusRow,
    onTreeKeyDown,
    onSelect,
    onStartEdit,
    onDraftChange,
    onCommitEdit,
    onCancelEdit,
}: {
    row: TreeRow;
    /** What the row says, localized. */
    title: string;
    active: boolean;
    isEditing: boolean;
    draft: string;
    rowRef: (el: HTMLDivElement | null) => void;
    onFocusRow: () => void;
    onTreeKeyDown: (event: KeyboardEvent<HTMLDivElement>) => void;
    onSelect: () => void;
    /** Undefined while the label cannot be edited. */
    onStartEdit: (() => void) | undefined;
    onDraftChange: (value: string) => void;
    onCommitEdit: () => void;
    onCancelEdit: () => void;
}) {
    const { t } = useTranslation();
    const hasLabel = row.label !== undefined && row.label !== "";

    return (
        <TreeItem
            itemRef={rowRef}
            level={row.rails.length + 1}
            selected={row.onPath}
            expanded={row.isLeaf ? undefined : true}
            active={active}
            leading={<TreeRowRail row={row} />}
            onSelect={onSelect}
            onFocus={onFocusRow}
            onRowKeyDown={onTreeKeyDown}
            field={
                isEditing && (
                    <Input
                        ref={focusInput}
                        size="xs"
                        className="w-28 shrink-0"
                        value={draft}
                        onChange={(event) =>
                            onDraftChange(event.currentTarget.value)
                        }
                        onKeyDown={(event) => {
                            if (event.key === "Enter") {
                                event.preventDefault();
                                event.stopPropagation();
                                onCommitEdit();
                            } else if (event.key === "Escape") {
                                event.preventDefault();
                                event.stopPropagation();
                                onCancelEdit();
                            }
                        }}
                        placeholder={t("session.treeLabelPlaceholder")}
                        aria-label={t("session.treeLabelPlaceholder")}
                    />
                )
            }
            action={
                isEditing || onStartEdit === undefined ? undefined : (
                    <Button
                        type="button"
                        variant="quiet"
                        size="xs"
                        onClick={onStartEdit}
                    >
                        {hasLabel
                            ? t("session.treeEditLabel")
                            : t("session.treeAddLabel")}
                    </Button>
                )
            }
        >
            <span
                className={cn(
                    "min-w-0 flex-1 truncate",
                    row.onPath
                        ? "font-medium text-text"
                        : "text-text-secondary",
                )}
            >
                {title}
            </span>
            {!isEditing && hasLabel && <Badge>{row.label}</Badge>}
            <span className="shrink-0 text-caption text-text-tertiary tabular-nums">
                {(row.kind === "answer" ? row.model : undefined) ??
                    formatClockTime(row.createdAt)}
            </span>
        </TreeItem>
    );
}
