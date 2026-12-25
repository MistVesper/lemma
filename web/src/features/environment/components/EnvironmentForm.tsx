import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import {
    environmentRowViolationTexts,
    fieldViolationTexts,
    formFailureTexts,
} from "@/i18n/failure-text";
import type { EnvironmentRowField, FieldName } from "@/i18n/failure-text";
import { toFailure } from "@/rpc/errors";
import { failureLinesNode } from "@/store/failure-lines-node";
import { FieldError, SaveBar, toast } from "@/ui";

import { draftOf, isChanged, settingsOf } from "../environment-draft";
import type { EnvironmentDraft } from "../environment-draft";
import type { Environment, EnvironmentSettings } from "../store";
import { ExtraPathSection } from "./ExtraPathSection";
import { ShellSection } from "./ShellSection";
import { VariablesSection } from "./VariablesSection";

const ON_SCREEN_FIELDS: readonly FieldName[] = [
    "environment_shell",
    "environment_path",
    "environment_variable_key",
    "environment_variable_value",
];

/** A draft the engine did not store; the rows of `failure` index this draft. */
interface RefusedDraft {
    failure: ClientFailure;
    draft: EnvironmentDraft;
}

interface EnvironmentFormProps {
    environment: Environment;
    /** Stores all settings and returns the environment as it was stored. */
    onSave: (next: EnvironmentSettings) => Promise<Environment>;
}

/**
 * Edits a copy of `environment` until it is saved. A refused save keeps the
 * copy and marks the rows the engine names, also after other rows are removed.
 */
export function EnvironmentForm({ environment, onSave }: EnvironmentFormProps) {
    const { t } = useTranslation();
    const [draft, setDraft] = useState(() => draftOf(environment));
    const [saving, setSaving] = useState(false);
    const [refused, setRefused] = useState<RefusedDraft | undefined>(undefined);

    const reset = (stored: Environment) => {
        setDraft(draftOf(stored));
        setRefused(undefined);
    };

    const save = async () => {
        setSaving(true);
        try {
            reset(await onSave(settingsOf(draft)));
            toast.success(t("environment.saved"));
        } catch (cause) {
            const failure = toFailure(cause);
            setRefused(failure === undefined ? undefined : { failure, draft });
        }
        setSaving(false);
    };

    const rowError = (field: EnvironmentRowField, id: number) => {
        const lines =
            refused === undefined
                ? []
                : environmentRowViolationTexts(
                      refused.failure,
                      field,
                      (field === "environment_path"
                          ? refused.draft.paths
                          : refused.draft.variables
                      ).findIndex((row) => row.id === id),
                      t,
                  );
        return failureLinesNode(refused?.failure, lines, t);
    };
    const shellError =
        refused === undefined || refused.draft.shell !== draft.shell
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
            <ShellSection
                available={environment.availableShells}
                value={draft.shell}
                disabled={saving}
                error={shellError}
                onChange={(shell) => setDraft({ ...draft, shell })}
            />
            <ExtraPathSection
                rows={draft.paths}
                disabled={saving}
                errorOf={(id) => rowError("environment_path", id)}
                onChange={(paths) => setDraft({ ...draft, paths })}
            />
            <VariablesSection
                rows={draft.variables}
                disabled={saving}
                errorOf={rowError}
                onChange={(variables) => setDraft({ ...draft, variables })}
            />
            {isChanged(draft, environment) && (
                <div className="flex flex-col gap-3">
                    {formError !== undefined && (
                        <FieldError>{formError}</FieldError>
                    )}
                    <SaveBar
                        message={t("provider.unsavedChanges")}
                        saveLabel={t("common.save")}
                        cancelLabel={t("common.cancel")}
                        busy={saving}
                        onSave={() => void save()}
                        onCancel={() => reset(environment)}
                    />
                </div>
            )}
        </>
    );
}
