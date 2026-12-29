import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { Input } from "@/ui/primitives/input";

import { newPathRow } from "../environment-draft";
import type { PathRow } from "../environment-draft";
import { EditableListSection } from "./EditableListSection";

interface ExtraPathSectionProps {
    rows: readonly PathRow[];
    /** What the engine refused in `row`, if anything. */
    errorOf: (row: PathRow) => ReactNode | undefined;
    onChange: (rows: PathRow[]) => void;
    /** Saves the rows, once the focus leaves one or one is removed. */
    onCommit: () => void;
}

/** The directories searched for executables before the system `PATH`. */
export function ExtraPathSection({
    rows,
    errorOf,
    onChange,
    onCommit,
}: ExtraPathSectionProps) {
    const { t } = useTranslation();

    return (
        <EditableListSection
            title={t("environment.pathTitle")}
            description={t("environment.pathDescription")}
            addLabel={t("environment.addPath")}
            emptyText={t("environment.noPaths")}
            rows={rows}
            createRow={() => newPathRow("", false)}
            onChange={onChange}
            onCommit={onCommit}
            removeLabel={(row) =>
                t("environment.removePath", { path: row.path })
            }
            errorsOf={(row) => [{ key: "path", content: errorOf(row) }]}
            renderFields={(row, inputRef) => (
                <Input
                    ref={inputRef}
                    value={row.path}
                    onChange={(event) =>
                        onChange(
                            rows.map((other) =>
                                other.id === row.id
                                    ? { ...other, path: event.target.value }
                                    : other,
                            ),
                        )
                    }
                    aria-label={t("environment.pathPlaceholder")}
                    placeholder={t("environment.pathPlaceholder")}
                    aria-invalid={errorOf(row) !== undefined}
                    autoComplete="off"
                    spellCheck={false}
                />
            )}
        />
    );
}
