import XIcon from "lucide-react/icons/x";
import { useState } from "react";
import type { ReactNode, RefCallback } from "react";

import { CommitUnit } from "@/ui/composites/CommitUnit";
import { IconButton } from "@/ui/composites/IconButton";
import { SettingsSection } from "@/ui/composites/SettingsSection";
import { Button } from "@/ui/primitives/button";
import { FieldError } from "@/ui/primitives/field";

import { focusOnMount } from "../focus-on-mount";

interface RowError {
    key: string;
    content: ReactNode | undefined;
}

interface EditableListSectionProps<T extends { id: number }> {
    title: string;
    description: string;
    addLabel: string;
    emptyText: string;
    rows: readonly T[];
    createRow: () => T;
    onChange: (rows: T[]) => void;
    /** Saves the rows, once the focus leaves one or one is removed. */
    onCommit: () => void;
    removeLabel: (row: T) => string;
    errorsOf: (row: T) => readonly RowError[];
    renderFields: (
        row: T,
        firstInputRef: RefCallback<HTMLInputElement> | undefined,
    ) => ReactNode;
}

/**
 * Editable settings section for a list of rows: an add button that focuses the
 * newly added row's primary input, an empty-state note, per-row `CommitUnit`
 * saving with a remove button, and trailing field errors.
 */
export function EditableListSection<T extends { id: number }>({
    title,
    description,
    addLabel,
    emptyText,
    rows,
    createRow,
    onChange,
    onCommit,
    removeLabel,
    errorsOf,
    renderFields,
}: EditableListSectionProps<T>) {
    const [addedId, setAddedId] = useState<number | undefined>(undefined);
    const add = () => {
        const row = createRow();
        setAddedId(row.id);
        onChange([...rows, row]);
    };

    return (
        <SettingsSection
            title={title}
            description={description}
            footer={
                <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="self-start"
                    onClick={add}
                >
                    {addLabel}
                </Button>
            }
        >
            {rows.length === 0 && (
                <p className="py-2 text-small text-text-secondary">
                    {emptyText}
                </p>
            )}
            {rows.map((row) => (
                <CommitUnit
                    key={row.id}
                    onCommit={onCommit}
                >
                    <div className="flex flex-col gap-2 py-2">
                        <div className="flex items-center gap-2 font-mono">
                            {renderFields(
                                row,
                                row.id === addedId ? focusOnMount : undefined,
                            )}
                            <IconButton
                                label={removeLabel(row)}
                                onClick={() => {
                                    onChange(
                                        rows.filter(({ id }) => id !== row.id),
                                    );
                                    onCommit();
                                }}
                            >
                                <XIcon />
                            </IconButton>
                        </div>
                        {errorsOf(row).map(
                            ({ key, content }) =>
                                content !== undefined && (
                                    <FieldError key={key}>{content}</FieldError>
                                ),
                        )}
                    </div>
                </CommitUnit>
            ))}
        </SettingsSection>
    );
}
