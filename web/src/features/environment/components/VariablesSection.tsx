import { useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { Button, FieldError, Input, SettingsSection, XIcon } from "@/ui";

import { newVariableRow } from "../environment-draft";
import type { VariableRow } from "../environment-draft";
import { focusOnMount } from "../focus-on-mount";
import type { EnvVar } from "../store";

interface VariablesSectionProps {
    rows: readonly VariableRow[];
    disabled: boolean;
    /** What the engine refused in `field` of `row`, if anything. */
    errorOf: (
        field: "environment_variable_key" | "environment_variable_value",
        row: VariableRow,
    ) => ReactNode | undefined;
    onChange: (rows: VariableRow[]) => void;
}

/** The variables set for every command, with their values in plaintext. */
export function VariablesSection({
    rows,
    disabled,
    errorOf,
    onChange,
}: VariablesSectionProps) {
    const { t } = useTranslation();
    const [addedId, setAddedId] = useState<number | undefined>(undefined);

    const edit = (id: number, patch: Partial<EnvVar>) =>
        onChange(
            rows.map((row) => (row.id === id ? { ...row, ...patch } : row)),
        );

    const add = () => {
        const row = newVariableRow({ key: "", value: "" });
        setAddedId(row.id);
        onChange([...rows, row]);
    };

    return (
        <SettingsSection
            title={t("environment.variablesTitle")}
            description={t("environment.variablesDescription")}
            footer={
                <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="self-start"
                    disabled={disabled}
                    onClick={add}
                >
                    {t("environment.addVariable")}
                </Button>
            }
        >
            {rows.length === 0 && (
                <p className="py-2 text-small text-muted-foreground">
                    {t("environment.noVariables")}
                </p>
            )}
            {rows.map((row) => {
                const keyError = errorOf("environment_variable_key", row);
                const valueError = errorOf("environment_variable_value", row);
                return (
                    <div
                        key={row.id}
                        className="flex flex-col gap-1.5 py-2"
                    >
                        <div className="flex items-center gap-2 font-mono">
                            <div className="w-2/5 shrink-0">
                                <Input
                                    ref={
                                        row.id === addedId
                                            ? focusOnMount
                                            : undefined
                                    }
                                    value={row.key}
                                    onChange={(event) =>
                                        edit(row.id, {
                                            key: event.target.value,
                                        })
                                    }
                                    aria-label={t("environment.keyPlaceholder")}
                                    placeholder={t(
                                        "environment.keyPlaceholder",
                                    )}
                                    aria-invalid={keyError !== undefined}
                                    disabled={disabled}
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
                                aria-invalid={valueError !== undefined}
                                disabled={disabled}
                                autoComplete="off"
                                spellCheck={false}
                            />
                            <Button
                                type="button"
                                variant="ghost"
                                size="icon-sm"
                                aria-label={t("environment.removeVariable", {
                                    name: row.key,
                                })}
                                disabled={disabled}
                                onClick={() =>
                                    onChange(
                                        rows.filter(({ id }) => id !== row.id),
                                    )
                                }
                            >
                                <XIcon />
                            </Button>
                        </div>
                        {keyError !== undefined && (
                            <FieldError>{keyError}</FieldError>
                        )}
                        {valueError !== undefined && (
                            <FieldError>{valueError}</FieldError>
                        )}
                    </div>
                );
            })}
        </SettingsSection>
    );
}
