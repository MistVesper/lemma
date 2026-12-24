import type { KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";

import type { TreeRow } from "@/gen/surface/TreeRow";
import { cn, formatClockTime } from "@/ui";

function TreeRowRail({ row }: { row: TreeRow }) {
    const rails = row.rails.map((segment, depth) => ({
        key: `${row.id}-${depth}`,
        segment,
    }));
    return (
        <span
            aria-hidden="true"
            className="flex shrink-0 self-stretch"
        >
            {rails.map(({ key, segment }) => (
                <span
                    key={key}
                    className="relative w-4 shrink-0 self-stretch"
                >
                    {segment !== "empty" && (
                        <span className="absolute inset-y-0 left-1/2 w-px -translate-x-1/2 bg-border" />
                    )}
                    {segment === "tee" && (
                        <span className="absolute top-1/2 right-0 left-1/2 h-px -translate-y-1/2 bg-border" />
                    )}
                </span>
            ))}
            <span className="relative flex w-4 shrink-0 items-center justify-center self-stretch">
                {row.hasTopSpine && (
                    <span
                        className={cn(
                            "absolute top-0 bottom-1/2 left-1/2 w-px -translate-x-1/2",
                            row.onPath ? "bg-brand" : "bg-border",
                        )}
                    />
                )}
                {!row.isLeaf && (
                    <span
                        className={cn(
                            "absolute top-1/2 bottom-0 left-1/2 w-px -translate-x-1/2",
                            row.onPath ? "bg-brand" : "bg-border",
                        )}
                    />
                )}
                {row.isLeaf ? (
                    <span className="relative z-10 size-1.75 bg-completion" />
                ) : (
                    <span
                        className={cn(
                            "relative z-10 size-1.5 rounded-full",
                            row.onPath ? "bg-brand" : "bg-subtle-foreground",
                        )}
                    />
                )}
            </span>
        </span>
    );
}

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
        <div
            ref={rowRef}
            role="treeitem"
            aria-selected={row.onPath}
            aria-level={row.rails.length + 1}
            aria-expanded={row.isLeaf ? undefined : true}
            tabIndex={active ? 0 : -1}
            data-active={active ? "" : undefined}
            onFocus={onFocusRow}
            onKeyDown={(event) => {
                if (event.target === event.currentTarget) {
                    onTreeKeyDown(event);
                }
            }}
            className="group flex min-h-8 items-center gap-2 rounded-md px-2 transition-colors duration-fast outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-brand/60 data-active:bg-accent"
        >
            <TreeRowRail row={row} />
            <button
                type="button"
                tabIndex={-1}
                onClick={onSelect}
                className="flex min-w-0 flex-1 cursor-pointer items-center gap-2 rounded-sm py-1 text-left outline-none"
            >
                <span
                    className={cn(
                        "min-w-0 flex-1 truncate text-small",
                        row.onPath
                            ? "font-medium text-foreground"
                            : "text-muted-foreground",
                    )}
                >
                    {title}
                </span>
                {!isEditing && hasLabel && (
                    <span className="shrink-0 rounded-sm bg-selected px-1.5 py-0.5 text-caption text-foreground">
                        {row.label}
                    </span>
                )}
                <span className="shrink-0 text-caption text-subtle-foreground tabular-nums">
                    {(row.kind === "answer" ? row.model : undefined) ??
                        formatClockTime(row.createdAt)}
                </span>
            </button>
            {isEditing && (
                <input
                    ref={focusInput}
                    type="text"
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
                    className="w-28 shrink-0 rounded-sm border border-input bg-surface px-1.5 py-0.5 text-caption text-foreground outline-none focus:border-brand"
                />
            )}
            {!isEditing && onStartEdit !== undefined && (
                <button
                    type="button"
                    onClick={onStartEdit}
                    className="shrink-0 cursor-pointer rounded-sm px-1 text-caption text-subtle-foreground opacity-0 transition-opacity duration-fast outline-none group-focus-within:opacity-100 group-hover:opacity-100 hover:text-foreground focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-brand/60"
                >
                    {hasLabel
                        ? t("session.treeEditLabel")
                        : t("session.treeAddLabel")}
                </button>
            )}
        </div>
    );
}
