import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useStore } from "zustand";

import type { Environment } from "@/gen/wire/Environment";
import {
    environmentRowViolationTexts,
    fieldViolationTexts,
    formFailureTexts,
} from "@/i18n/failure-text";
import type { EnvironmentRowField, FieldName } from "@/i18n/failure-text";
import { AutoSaveStatus } from "@/store/AutoSaveStatus";
import { failureLinesNode } from "@/store/failure-lines-node";
import { useAutoSave } from "@/store/useAutoSave";
import { UnsavedChangesGuard } from "@/ui/composites/UnsavedChangesGuard";
import { FieldError } from "@/ui/primitives/field";

import type { PathRow, VariableRow } from "../environment-draft";
import { createEnvironmentForm, environmentEdits } from "../environment-edits";
import { ExtraPathSection } from "./ExtraPathSection";
import { ShellSection } from "./ShellSection";
import { VariablesSection } from "./VariablesSection";

const ON_SCREEN_FIELDS: readonly FieldName[] = [
    "environment_shell",
    "environment_path",
    "environment_variable_key",
    "environment_variable_value",
];

interface EnvironmentFormProps {
    /** What the engine stores. */
    environment: Environment;
}

/**
 * Edits a copy of the stored environment. Choosing a shell and removing a row
 * save at once, a row once the focus leaves it. A refused save keeps the copy
 * and marks the rows the engine names until they are edited, also after other
 * rows are removed.
 */
export function EnvironmentForm({ environment }: EnvironmentFormProps) {
    const { t } = useTranslation();
    const autoSave = useAutoSave();
    const [form] = useState(() => createEnvironmentForm(environment));
    const { draft, refused } = useStore(form);
    const edits = environmentEdits(autoSave.queue, form);

    const rowError = (field: EnvironmentRowField, index: number) => {
        const lines =
            refused === undefined
                ? []
                : environmentRowViolationTexts(
                      refused.failure,
                      field,
                      index,
                      t,
                  );
        return failureLinesNode(refused?.failure, lines, t);
    };
    const refusedPathIndex = (row: PathRow) =>
        refused?.sent.paths.indexOf(row) ?? -1;
    const refusedVariableIndex = (row: VariableRow) =>
        refused?.sent.variables.indexOf(row) ?? -1;
    const shellError =
        refused === undefined || refused.sent.shell !== draft.shell
            ? undefined
            : failureLinesNode(
                  refused.failure,
                  fieldViolationTexts(refused.failure, "environment_shell", t),
                  t,
              );
    const formError =
        refused === undefined
            ? undefined
            : failureLinesNode(
                  refused.failure,
                  formFailureTexts(refused.failure, ON_SCREEN_FIELDS, t),
                  t,
              );

    return (
        <>
            <UnsavedChangesGuard edits={edits} />
            <ShellSection
                available={environment.availableShells}
                value={draft.shell}
                error={shellError}
                onChange={(shell) => {
                    edits.edit({ shell });
                    edits.commit();
                }}
            />
            <ExtraPathSection
                rows={draft.paths}
                errorOf={(row) =>
                    rowError("environment_path", refusedPathIndex(row))
                }
                onChange={(paths) => edits.edit({ paths })}
                onCommit={edits.commit}
            />
            <VariablesSection
                rows={draft.variables}
                errorOf={(field, row) =>
                    rowError(field, refusedVariableIndex(row))
                }
                onChange={(variables) => edits.edit({ variables })}
                onCommit={edits.commit}
            />
            {formError !== undefined && <FieldError>{formError}</FieldError>}
            <AutoSaveStatus
                autoSave={autoSave}
                onRevert={edits.discard}
            />
        </>
    );
}
