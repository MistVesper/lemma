import { useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { Button, FieldError, Input, SettingsSection, XIcon } from "@/ui";

import { newPathRow } from "../environment-draft";
import type { PathRow } from "../environment-draft";
import { focusOnMount } from "../focus-on-mount";

interface ExtraPathSectionProps {
    rows: readonly PathRow[];
    disabled: boolean;
    /** What the engine refused in `row`, if anything. */
    errorOf: (row: PathRow) => ReactNode | undefined;
    onChange: (rows: PathRow[]) => void;
}

/** The directories searched for executables before the system `PATH`. */
export function ExtraPathSection({
    rows,
    disabled,
    errorOf,
    onChange,
}: ExtraPathSectionProps) {
    const { t } = useTranslation();
    const [addedId, setAddedId] = useState<number | undefined>(undefined);
    const add = () => {
        const row = newPathRow("");
        setAddedId(row.id);
        onChange([...rows, row]);
    };

    return (
        <SettingsSection
            title={t("environment.pathTitle")}
            description={t("environment.pathDescription")}
            footer={
                <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="self-start"
                    disabled={disabled}
                    onClick={add}
                >
                    {t("environment.addPath")}
                </Button>
            }
        >
            {rows.length === 0 && (
                <p className="py-2 text-small text-muted-foreground">
                    {t("environment.noPaths")}
                </p>
            )}
            {rows.map((row) => {
                const error = errorOf(row);
                return (
                    <div
                        key={row.id}
                        className="flex flex-col gap-1.5 py-2"
                    >
                        <div className="flex items-center gap-2 font-mono">
                            <Input
                                ref={
                                    row.id === addedId
                                        ? focusOnMount
                                        : undefined
                                }
                                value={row.path}
                                onChange={(event) =>
                                    onChange(
                                        rows.map((other) =>
                                            other.id === row.id
                                                ? {
                                                      ...other,
                                                      path: event.target.value,
                                                  }
                                                : other,
                                        ),
                                    )
                                }
                                aria-label={t("environment.pathPlaceholder")}
                                placeholder={t("environment.pathPlaceholder")}
                                aria-invalid={error !== undefined}
                                disabled={disabled}
                                autoComplete="off"
                                spellCheck={false}
                            />
                            <Button
                                type="button"
                                variant="ghost"
                                size="icon-sm"
                                aria-label={t("environment.removePath", {
                                    path: row.path,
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
                        {error !== undefined && (
                            <FieldError>{error}</FieldError>
                        )}
                    </div>
                );
            })}
        </SettingsSection>
    );
}
