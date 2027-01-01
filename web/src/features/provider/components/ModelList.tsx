import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { CapabilityCatalogItem } from "@/gen/wire/CapabilityCatalogItem";
import type { FieldViolation } from "@/gen/wire/FieldViolation";
import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import {
    failureDetail,
    modelRowViolationTexts,
    surfaceFailureTexts,
    violatedModelIndex,
} from "@/i18n/failure-text";
import { namesFields } from "@/store/save-queue";
import { ConfirmDialog } from "@/ui/composites/ConfirmDialog";
import { SearchInput } from "@/ui/composites/SearchInput";
import { SettingsSection } from "@/ui/composites/SettingsSection";
import { Button } from "@/ui/primitives/button";

import { editModel, removeModel, setModelEnabled } from "../models-change";
import { useModelAdditions } from "../useModelAdditions";
import type { ModelSource } from "../useModelAdditions";
import { AddModelField } from "./AddModelField";
import { FetchModelsDialog } from "./FetchModelsDialog";
import { ModelEditDialog } from "./ModelEditDialog";
import type { EditFlow } from "./ModelEditDialog";
import { ModelListFailures } from "./ModelListFailures";
import { ModelRow } from "./ModelRow";

interface ModelListProps extends ModelSource {
    apiFormat: ApiFormat;
    /** Base URL of the endpoint, which tells the vendor of an unnamed model. */
    baseUrl: string;
    models: Model[];
    capabilityCatalog: readonly CapabilityCatalogItem[];
    paramCatalog: readonly ParamCatalogItem[];
    /** Why the last save of the models failed. */
    saveFailure: ClientFailure | undefined;
}

interface RemoveFlow {
    model: Model;
    open: boolean;
}

/**
 * Editable model list of an endpoint: search, enable switches, confirmed
 * removal, manual additions, and picks from the fetched upstream list, both
 * built by the engine; a failed save shows each violation under the model row
 * it names and the rest beside the list.
 */
export function ModelList({
    apiFormat,
    baseUrl,
    models,
    capabilityCatalog,
    paramCatalog,
    saveFailure,
    onNewModels,
    onChange,
    onFetch,
}: ModelListProps) {
    const { t } = useTranslation();
    const {
        fetchFlow,
        fetchRemote,
        addPicked,
        closePicker,
        addFlow,
        toggleField,
        typeId,
        confirmId,
        closeField,
    } = useModelAdditions(models, { onNewModels, onChange, onFetch });
    const [query, setQuery] = useState("");
    const [edit, setEdit] = useState<EditFlow>();
    const [removal, setRemoval] = useState<RemoveFlow>();
    const closeEditor = () =>
        setEdit((current) =>
            current === undefined ? undefined : { ...current, open: false },
        );
    const adding =
        addFlow.case === "adding" ||
        (fetchFlow.case === "picking" && fetchFlow.adding);
    const refused =
        saveFailure !== undefined && namesFields(saveFailure)
            ? saveFailure
            : undefined;
    const q = query.trim().toLowerCase();
    const visible =
        q === ""
            ? models
            : models.filter(
                  (model) =>
                      model.id.toLowerCase().includes(q) ||
                      model.name.toLowerCase().includes(q),
              );

    const underRow = (violation: FieldViolation): boolean => {
        const index = violatedModelIndex(violation);
        const model = index === undefined ? undefined : models[index];
        return model !== undefined && visible.includes(model);
    };

    const lines =
        refused === undefined ? [] : surfaceFailureTexts(refused, underRow, t);
    const fetchFailure =
        fetchFlow.case === "idle" ? fetchFlow.failure : undefined;
    const addFailure = addFlow.case === "editing" ? addFlow.failure : undefined;

    const rows = visible.map((model) => ({
        model,
        lines:
            refused === undefined
                ? []
                : modelRowViolationTexts(refused, models.indexOf(model), t),
    }));
    const detailed = rows.find((row) => row.lines.length > 0);
    const detail = refused === undefined ? "" : failureDetail(refused);

    return (
        <>
            <SettingsSection
                layout="stacked"
                title={t("provider.modelList")}
                error={
                    fetchFailure !== undefined ||
                    addFailure !== undefined ||
                    lines.length > 0 ? (
                        <ModelListFailures
                            fetchFailure={fetchFailure}
                            addFailure={addFailure}
                            saveLines={lines}
                            saveDetail={detailed === undefined ? detail : ""}
                        />
                    ) : undefined
                }
                actions={
                    <>
                        <Button
                            type="button"
                            variant="ghost"
                            size="xs"
                            onClick={() => void fetchRemote()}
                            loading={fetchFlow.case === "fetching"}
                        >
                            {t("provider.fetchModelList")}
                        </Button>
                        <Button
                            type="button"
                            variant="ghost"
                            size="xs"
                            disabled={addFlow.case === "adding"}
                            onClick={toggleField}
                        >
                            {t("provider.addModel")}
                        </Button>
                    </>
                }
            >
                {models.length > 0 && (
                    <div className="py-2">
                        <SearchInput
                            value={query}
                            onChange={(e) => setQuery(e.target.value)}
                            placeholder={t("provider.modelSearchPlaceholder")}
                        />
                    </div>
                )}
                {rows.map(({ model, lines: rowLines }) => (
                    <ModelRow
                        key={model.id}
                        model={model}
                        apiFormat={apiFormat}
                        baseUrl={baseUrl}
                        lines={rowLines}
                        detail={model === detailed?.model ? detail : ""}
                        disabled={adding}
                        onEnabledChange={(enabled) =>
                            void onChange(
                                `enabled:${model.id}`,
                                setModelEnabled(model.id, enabled),
                            )
                        }
                        onEdit={() =>
                            setEdit((current) => ({
                                model,
                                open: true,
                                version: (current?.version ?? 0) + 1,
                            }))
                        }
                        onRemove={() => setRemoval({ model, open: true })}
                    />
                ))}
                {models.length > 0 && visible.length === 0 && (
                    <p className="py-3 text-small text-text-secondary">
                        {t("provider.noModels")}
                    </p>
                )}
                {addFlow.case !== "closed" && (
                    <div className="py-2">
                        <AddModelField
                            value={addFlow.draftId}
                            pending={addFlow.case === "adding"}
                            onChange={typeId}
                            onConfirm={() => void confirmId()}
                            onCancel={closeField}
                        />
                    </div>
                )}
                {models.length === 0 && addFlow.case === "closed" && (
                    <p className="py-3 text-small text-text-secondary">
                        {t("provider.emptyModels")}
                    </p>
                )}
            </SettingsSection>
            {removal !== undefined && (
                <ConfirmDialog
                    open={removal.open}
                    onOpenChange={(open) => setRemoval({ ...removal, open })}
                    title={t("provider.removeModelTitle", {
                        name: removal.model.name,
                    })}
                    description={t("provider.removeModelDesc")}
                    confirmLabel={t("provider.removeModel")}
                    cancelLabel={t("common.cancel")}
                    tone="destructive"
                    onConfirm={() => {
                        if (removal.open) {
                            setRemoval({ ...removal, open: false });
                            void onChange(
                                `remove:${removal.model.id}`,
                                removeModel(removal.model.id),
                            );
                        }
                    }}
                />
            )}
            <FetchModelsDialog
                flow={fetchFlow}
                existing={models.map((model) => model.id)}
                saveFailure={saveFailure}
                onClose={closePicker}
                onAdd={(picked) => void addPicked(picked)}
            />
            <ModelEditDialog
                flow={edit}
                apiFormat={apiFormat}
                baseUrl={baseUrl}
                capabilityCatalog={capabilityCatalog}
                paramCatalog={paramCatalog}
                onClose={closeEditor}
                onSave={(edited) => {
                    if (edit?.open === true) {
                        closeEditor();
                        void onChange(`edit:${edited.id}`, editModel(edited));
                    }
                }}
            />
        </>
    );
}
