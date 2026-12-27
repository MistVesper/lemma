import type { TFunction } from "i18next";
import { useId, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";

import type { TreeRow } from "@/gen/surface/TreeRow";
import type { TreeTitle } from "@/gen/surface/TreeTitle";
import { failureText } from "@/i18n/failure-text";
import { cn, DrawerHeader, ScrollArea, SearchInput } from "@/ui";

import { useActiveSessionStore } from "../store";
import { TreePaneRow } from "./TreePaneRow";

type TreePaneFilter = "all" | "questions" | "labeled";

const FILTERS = [
    { id: "all", label: "session.treeFilterAll" },
    { id: "questions", label: "session.treeFilterQuestions" },
    { id: "labeled", label: "session.treeFilterLabeled" },
] as const;

/**
 * Branch tree drawer of the open session with combobox search, filter pills,
 * WAI-ARIA `role="tree"` keyboard navigation, fork rails, and inline labeling.
 * Escape in a non-empty search clears it; otherwise Escape reaches the drawer
 * and closes it.
 */
export function SessionTreePane({
    onSelectRow,
    onClose,
}: {
    onSelectRow: (row: TreeRow) => void;
    onClose: () => void;
}) {
    const { t } = useTranslation();
    const rows = useActiveSessionStore((state) => state.tree());
    const pathCount = useActiveSessionStore((state) => state.status.pathCount);
    const setLabel = useActiveSessionStore((state) => state.setLabel);
    const canLabel = useActiveSessionStore(
        (state) => state.status.control === "active",
    );
    const treeId = useId();
    const rowRefs = useRef<Map<number, HTMLDivElement>>(new Map());
    const [query, setQuery] = useState("");
    const [filter, setFilter] = useState<TreePaneFilter>("all");
    const [cursor, setCursor] = useState(0);
    const [editingId, setEditingId] = useState<string | null>(null);
    const [draft, setDraft] = useState("");

    const visibleRows = useMemo(() => {
        const needle = query.trim().toLowerCase();
        return rows
            .map((row) => ({ row, title: titleText(row.title, t) }))
            .filter(({ row, title }) => {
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
                    title.toLowerCase().includes(needle) ||
                    (row.label?.toLowerCase().includes(needle) ?? false)
                );
            });
    }, [rows, filter, query, t]);

    const safeCursor =
        visibleRows.length === 0
            ? -1
            : Math.min(cursor, visibleRows.length - 1);
    const activeRow = visibleRows[safeCursor];

    const moveCursor = (nextIndex: number, focusDom: boolean) => {
        setCursor(nextIndex);
        for (const [idx, el] of rowRefs.current) {
            if (idx === nextIndex) {
                if (focusDom) {
                    el.focus();
                }
                el.scrollIntoView({ block: "nearest" });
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
            onSelectRow(activeRow.row);
        }
    };

    return (
        <div className="flex min-h-0 flex-1 flex-col">
            <DrawerHeader
                verb={t("session.treeVerb")}
                title={t("session.treeTitle")}
                closeLabel={t("common.close")}
                meta={
                    <span className="text-caption text-text-tertiary tabular-nums">
                        {t("session.treePaths", { count: pathCount })}
                    </span>
                }
                onClose={onClose}
            >
                <span className="min-w-0 flex-1 truncate text-caption text-text-tertiary">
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
                                    "cursor-pointer rounded-full border px-2.5 py-0.5 text-caption transition-colors duration-fast focus-visible:bg-hover focus-visible:text-text focus-visible:outline-hidden contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid",
                                    active
                                        ? "border-outline bg-selected font-medium text-text"
                                        : "border-transparent text-text-secondary hover:bg-hover hover:text-text",
                                )}
                            >
                                {t(item.label)}
                            </button>
                        );
                    })}
                </div>
            </div>
            <ScrollArea
                fade
                className="flex-1"
                viewportProps={{
                    id: treeId,
                    role: "tree",
                    tabIndex: -1,
                    "aria-label": t("session.treeTitle"),
                }}
            >
                <div
                    role="presentation"
                    className="p-2"
                >
                    {visibleRows.length === 0 ? (
                        <div className="px-2 py-8 text-center text-small text-text-secondary">
                            {t("session.treeEmpty")}
                        </div>
                    ) : (
                        visibleRows.map(({ row, title }, index) => (
                            <TreePaneRow
                                key={row.id}
                                row={row}
                                title={title}
                                active={index === safeCursor}
                                isEditing={canLabel && editingId === row.id}
                                draft={draft}
                                rowRef={(el) => {
                                    if (el === null) {
                                        rowRefs.current.delete(index);
                                    } else {
                                        rowRefs.current.set(index, el);
                                    }
                                }}
                                onFocusRow={() => setCursor(index)}
                                onTreeKeyDown={(e) =>
                                    handleKeyNavigation(e, true)
                                }
                                onSelect={() => onSelectRow(row)}
                                onStartEdit={
                                    canLabel
                                        ? () => {
                                              setEditingId(row.id);
                                              setDraft(row.label ?? "");
                                          }
                                        : undefined
                                }
                                onDraftChange={setDraft}
                                onCommitEdit={() => {
                                    setLabel(row.id, draft.trim());
                                    setEditingId(null);
                                }}
                                onCancelEdit={() => setEditingId(null)}
                            />
                        ))
                    )}
                </div>
            </ScrollArea>
        </div>
    );
}

function titleText(title: TreeTitle, t: TFunction): string {
    return title.case === "text"
        ? title.value
        : failureText({ case: "answered", value: title.value }, t);
}
