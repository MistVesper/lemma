import { useId, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";

import { cn, DrawerHeader, SearchInput } from "@/ui";

import type { SessionTreeRow } from "../session-tree";
import { TreePaneRow } from "./TreePaneRow";

type TreePaneFilter = "all" | "questions" | "labeled";

const FILTERS = [
    { id: "all", label: "session.treeFilterAll" },
    { id: "questions", label: "session.treeFilterQuestions" },
    { id: "labeled", label: "session.treeFilterLabeled" },
] as const;

/**
 * Session branch tree drawer with combobox search, filter pills, WAI-ARIA
 * `role="tree"` keyboard navigation, fork rails, and inline labeling. Escape in
 * a non-empty search clears it; otherwise Escape reaches the drawer and closes
 * it.
 */
export function SessionTreePane({
    rows,
    pathCount,
    onSelectRow,
    onSaveLabel,
    onClose,
}: {
    rows: SessionTreeRow[];
    pathCount: number;
    onSelectRow: (id: string) => void;
    onSaveLabel: (id: string, label: string) => void;
    onClose: () => void;
}) {
    const { t } = useTranslation();
    const treeId = useId();
    const rowRefs = useRef<Map<number, HTMLDivElement>>(new Map());
    const [query, setQuery] = useState("");
    const [filter, setFilter] = useState<TreePaneFilter>("all");
    const [cursor, setCursor] = useState(0);
    const [editingId, setEditingId] = useState<string | null>(null);
    const [draft, setDraft] = useState("");

    const visibleRows = useMemo(() => {
        const needle = query.trim().toLowerCase();
        return rows.filter((row) => {
            if (filter === "questions" && row.kind !== "question") {
                return false;
            }
            if (
                filter === "labeled" &&
                (row.label === undefined || row.label.trim() === "")
            ) {
                return false;
            }
            if (needle === "") {
                return true;
            }
            return (
                row.title.toLowerCase().includes(needle) ||
                (row.label?.toLowerCase().includes(needle) ?? false)
            );
        });
    }, [rows, filter, query]);

    const safeCursor =
        visibleRows.length === 0
            ? -1
            : Math.min(cursor, visibleRows.length - 1);
    const activeRow = visibleRows[safeCursor];

    const moveCursor = (nextIndex: number, focusDom: boolean) => {
        setCursor(nextIndex);
        if (focusDom) {
            for (const [idx, el] of rowRefs.current) {
                if (idx === nextIndex) {
                    el.focus();
                }
            }
        }
    };

    const handleKeyNavigation = (
        event: KeyboardEvent<HTMLElement>,
        focusDom: boolean,
    ) => {
        if (event.key === "Escape" && !focusDom && query !== "") {
            event.preventDefault();
            setQuery("");
            setCursor(0);
            return;
        }
        const len = visibleRows.length;
        if (len === 0) {
            return;
        }
        if (event.key === "ArrowDown") {
            event.preventDefault();
            moveCursor((safeCursor + 1) % len, focusDom);
        } else if (event.key === "ArrowUp") {
            event.preventDefault();
            moveCursor((safeCursor - 1 + len) % len, focusDom);
        } else if (event.key === "Home" && focusDom) {
            event.preventDefault();
            moveCursor(0, true);
        } else if (event.key === "End" && focusDom) {
            event.preventDefault();
            moveCursor(len - 1, true);
        } else if (
            (event.key === "Enter" || (focusDom && event.key === " ")) &&
            activeRow !== undefined
        ) {
            event.preventDefault();
            onSelectRow(activeRow.id);
        }
    };

    return (
        <div className="flex min-h-0 flex-1 flex-col">
            <DrawerHeader
                verb={t("session.treeVerb")}
                title={t("session.treeTitle")}
                closeLabel={t("common.close")}
                meta={
                    <span className="text-caption text-subtle-foreground tabular-nums">
                        {t("session.treePaths", { count: pathCount })}
                    </span>
                }
                onClose={onClose}
            >
                <span className="min-w-0 flex-1 truncate text-caption text-subtle-foreground">
                    {t("session.treeHint")}
                </span>
            </DrawerHeader>
            <div className="flex flex-col gap-2 border-b border-border px-3 py-2.5">
                <SearchInput
                    aria-controls={treeId}
                    value={query}
                    onKeyDown={(e) => handleKeyNavigation(e, false)}
                    onChange={(event) => {
                        setQuery(event.currentTarget.value);
                        setCursor(0);
                    }}
                    placeholder={t("session.treeSearchPlaceholder")}
                />
                <div className="flex flex-wrap items-center gap-1.5">
                    {FILTERS.map((item) => {
                        const active = filter === item.id;
                        return (
                            <button
                                key={item.id}
                                type="button"
                                aria-pressed={active}
                                onClick={() => {
                                    setFilter(item.id);
                                    setCursor(0);
                                }}
                                className={cn(
                                    "cursor-pointer rounded-full px-2.5 py-0.5 text-caption transition-colors duration-fast outline-none focus-visible:ring-2 focus-visible:ring-brand/60",
                                    active
                                        ? "bg-selected font-medium text-foreground"
                                        : "text-muted-foreground hover:bg-accent hover:text-foreground",
                                )}
                            >
                                {t(item.label)}
                            </button>
                        );
                    })}
                </div>
            </div>
            <div
                id={treeId}
                role="tree"
                aria-label={t("session.treeTitle")}
                className="min-h-0 flex-1 overflow-y-auto p-2"
            >
                {visibleRows.length === 0 ? (
                    <div className="px-2 py-8 text-center text-small text-muted-foreground">
                        {t("session.treeEmpty")}
                    </div>
                ) : (
                    visibleRows.map((row, index) => (
                        <TreePaneRow
                            key={row.id}
                            row={row}
                            active={index === safeCursor}
                            isEditing={editingId === row.id}
                            draft={draft}
                            rowRef={(el) => {
                                if (el === null) {
                                    rowRefs.current.delete(index);
                                } else {
                                    rowRefs.current.set(index, el);
                                }
                            }}
                            onFocusRow={() => setCursor(index)}
                            onTreeKeyDown={(e) => handleKeyNavigation(e, true)}
                            onSelect={() => onSelectRow(row.id)}
                            onStartEdit={() => {
                                setEditingId(row.id);
                                setDraft(row.label ?? "");
                            }}
                            onDraftChange={setDraft}
                            onCommitEdit={() => {
                                onSaveLabel(row.id, draft.trim());
                                setEditingId(null);
                            }}
                            onCancelEdit={() => setEditingId(null)}
                        />
                    ))
                )}
            </div>
        </div>
    );
}
