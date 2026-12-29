import XIcon from "lucide-react/icons/x";
import { useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { CommitUnit } from "@/ui/composites/CommitUnit";
import { IconButton } from "@/ui/composites/IconButton";
import { SettingsSection } from "@/ui/composites/SettingsSection";
import { Button } from "@/ui/primitives/button";
import { FieldError } from "@/ui/primitives/field";
import { Input } from "@/ui/primitives/input";

import { newPathRow } from "../environment-draft";
import type { PathRow } from "../environment-draft";
import { focusOnMount } from "../focus-on-mount";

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
    const [addedId, setAddedId] = useState<number | undefined>(undefined);
    const add = () => {
        const row = newPathRow("", false);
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
                    onClick={add}
                >
                    {t("environment.addPath")}
                </Button>
            }
        >
            {rows.length === 0 && (
                <p className="py-2 text-small text-text-secondary">
                    {t("environment.noPaths")}
                </p>
            )}
            {rows.map((row) => {
                const error = errorOf(row);
                return (
                    <CommitUnit
                        key={row.id}
                        onCommit={onCommit}
                    >
                        <div className="flex flex-col gap-2 py-2">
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
                                                          path: event.target
                                                              .value,
                                                      }
                                                    : other,
                                            ),
                                        )
                                    }
                                    aria-label={t(
                                        "environment.pathPlaceholder",
                                    )}
                                    placeholder={t(
                                        "environment.pathPlaceholder",
                                    )}
                                    aria-invalid={error !== undefined}
                                    autoComplete="off"
                                    spellCheck={false}
                                />
                                <IconButton
                                    label={t("environment.removePath", {
                                        path: row.path,
                                    })}
                                    onClick={() => {
                                        onChange(
                                            rows.filter(
                                                ({ id }) => id !== row.id,
                                            ),
                                        );
                                        onCommit();
                                    }}
                                >
                                    <XIcon />
                                </IconButton>
                            </div>
                            {error !== undefined && (
                                <FieldError>{error}</FieldError>
                            )}
                        </div>
                    </CommitUnit>
                );
            })}
        </SettingsSection>
    );
}
