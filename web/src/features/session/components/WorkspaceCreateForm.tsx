import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { Workspace } from "@/gen/wire/Workspace";
import { fieldViolationTexts } from "@/i18n/failure-text";
import { toFailure } from "@/rpc/errors";
import { failureLinesNode } from "@/store/failure-lines-node";
import { showFailureToast } from "@/store/failure-toast";
import { Button } from "@/ui/primitives/button";
import { FieldError } from "@/ui/primitives/field";
import { Input } from "@/ui/primitives/input";

import { createWorkspace } from "../useWorkspaces";

interface WorkspaceCreateFormProps {
    onCreated: (workspace: Workspace) => void;
}

/**
 * Creates a workspace from its name; a refused name is explained under the
 * input, any other failure in a toast.
 */
export function WorkspaceCreateForm({ onCreated }: WorkspaceCreateFormProps) {
    const { t } = useTranslation();
    const [name, setName] = useState("");
    const [creating, setCreating] = useState(false);
    const [refusal, setRefusal] = useState<ClientFailure | undefined>(
        undefined,
    );
    const nameError =
        refusal === undefined
            ? undefined
            : failureLinesNode(
                  refusal,
                  fieldViolationTexts(refusal, "workspace_name", t),
                  t,
              );

    const submit = async () => {
        setCreating(true);
        setRefusal(undefined);
        try {
            const created = await createWorkspace(name);
            setName("");
            onCreated(created);
        } catch (cause) {
            const failure = toFailure(cause);
            if (
                failure !== undefined &&
                fieldViolationTexts(failure, "workspace_name", t).length > 0
            ) {
                setRefusal(failure);
            } else {
                showFailureToast(cause, t);
            }
        }
        setCreating(false);
    };

    return (
        <form
            className="flex flex-col gap-2"
            onSubmit={(event) => {
                event.preventDefault();
                void submit();
            }}
        >
            <div className="flex items-center gap-2">
                <Input
                    value={name}
                    onChange={(event) => setName(event.target.value)}
                    aria-label={t("session.newWorkspacePlaceholder")}
                    placeholder={t("session.newWorkspacePlaceholder")}
                    aria-invalid={nameError !== undefined}
                    autoComplete="off"
                />
                <Button
                    type="submit"
                    variant="outline"
                    loading={creating}
                >
                    {t("session.createWorkspace")}
                </Button>
            </div>
            {nameError !== undefined && <FieldError>{nameError}</FieldError>}
        </form>
    );
}
