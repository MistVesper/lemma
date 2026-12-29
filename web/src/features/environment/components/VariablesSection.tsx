import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { EnvVar } from "@/gen/wire/EnvVar";
import { Input } from "@/ui/primitives/input";

import { newVariableRow } from "../environment-draft";
import type { VariableRow } from "../environment-draft";
import { EditableListSection } from "./EditableListSection";

interface VariablesSectionProps {
    rows: readonly VariableRow[];
    /** What the engine refused in `field` of `row`, if anything. */
    errorOf: (
        field: "environment_variable_key" | "environment_variable_value",
        row: VariableRow,
    ) => ReactNode | undefined;
    onChange: (rows: VariableRow[]) => void;
    /** Saves the rows, once the focus leaves one or one is removed. */
    onCommit: () => void;
}

/** The variables set for every command, with their values in plaintext. */
export function VariablesSection({
    rows,
    errorOf,
    onChange,
    onCommit,
}: VariablesSectionProps) {
    const { t } = useTranslation();

    const edit = (id: number, patch: Partial<EnvVar>) =>
        onChange(
            rows.map((row) => (row.id === id ? { ...row, ...patch } : row)),
        );

    return (
        <EditableListSection
            title={t("environment.variablesTitle")}
            description={t("environment.variablesDescription")}
            addLabel={t("environment.addVariable")}
            emptyText={t("environment.noVariables")}
            rows={rows}
            createRow={() => newVariableRow({ key: "", value: "" }, false)}
            onChange={onChange}
            onCommit={onCommit}
            removeLabel={(row) =>
                t("environment.removeVariable", { name: row.key })
            }
            errorsOf={(row) => [
                {
                    key: "key",
                    content: errorOf("environment_variable_key", row),
                },
                {
                    key: "value",
                    content: errorOf("environment_variable_value", row),
                },
            ]}
            renderFields={(row, keyRef) => (
                <>
                    <div className="w-2/5 shrink-0">
                        <Input
                            ref={keyRef}
                            value={row.key}
                            onChange={(event) =>
                                edit(row.id, { key: event.target.value })
                            }
                            aria-label={t("environment.keyPlaceholder")}
                            placeholder={t("environment.keyPlaceholder")}
                            aria-invalid={
                                errorOf("environment_variable_key", row) !==
                                undefined
                            }
                            autoComplete="off"
                            spellCheck={false}
                        />
                    </div>
                    <Input
                        value={row.value}
                        onChange={(event) =>
                            edit(row.id, { value: event.target.value })
                        }
                        aria-label={t("environment.valuePlaceholder")}
                        placeholder={t("environment.valuePlaceholder")}
                        aria-invalid={
                            errorOf("environment_variable_value", row) !==
                            undefined
                        }
                        autoComplete="off"
                        spellCheck={false}
                    />
                </>
            )}
        />
    );
}
