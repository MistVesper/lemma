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
import { toFailure } from "@/rpc/errors";
import { FailureLines } from "@/store/failure-notice";
import { Button, ConfirmDialog, SearchInput, SettingsSection } from "@/ui";

import { AddModelField } from "./AddModelField";
import { FetchModelsDialog } from "./FetchModelsDialog";
import { ModelEditDialog } from "./ModelEditDialog";
import { ModelRow } from "./ModelRow";

interface ModelListProps {
    apiFormat: ApiFormat;
    models: Model[];
    capabilityCatalog: readonly CapabilityCatalogItem[];
    paramCatalog: readonly ParamCatalogItem[];
    onNewModels: (ids: string[]) => Promise<Model[]>;
    fetchDisabled: boolean;
    onChange: (models: Model[]) => Promise<void>;
    onFetch: () => Promise<string[]>;
}

/**
 * Editable model list of a provider: search, enable switches, confirmed
 * removal, manual additions, and picks from the fetched upstream list, both
 * built by the engine; a failed save shows each violation under the model row
 * it names and the rest beside the list.
 */
export function ModelList({
    apiFormat,
    models,
    capabilityCatalog,
    paramCatalog,
    onNewModels,
    fetchDisabled,
    onChange,
    onFetch,
}: ModelListProps) {
    const { t } = useTranslation();
    const [fetching, setFetching] = useState(false);
    const [pending, setPending] = useState(false);
    const [failure, setFailure] = useState<ClientFailure>();
    const listedIds = models.map((model) => model.id);
    const [seenIds, setSeenIds] = useState(listedIds);
    const [remote, setRemote] = useState<string[] | null>(null);
    const [fieldOpen, setFieldOpen] = useState(false);
    const [draftId, setDraftId] = useState("");
    const [query, setQuery] = useState("");
    const [editingId, setEditingId] = useState<string | null>(null);
    const [removal, setRemoval] = useState<{ model: Model; open: boolean }>();
    if (
        seenIds.length !== listedIds.length ||
        !seenIds.every((id, index) => id === listedIds[index])
    ) {
        setSeenIds(listedIds);
        setFailure(undefined);
    }
    const q = query.trim().toLowerCase();
    const visible =
        q === ""
            ? models
            : models.filter(
                  (model) =>
                      model.id.toLowerCase().includes(q) ||
                      model.name.toLowerCase().includes(q),
              );

    const attempt = async (action: () => Promise<void>): Promise<boolean> => {
        setFailure(undefined);
        try {
            await action();
            return true;
        } catch (e) {
            setFailure(toFailure(e));
            return false;
        }
    };

    const fetchRemote = async () => {
        setFetching(true);
        await attempt(async () => {
            setRemote(await onFetch());
        });
        setFetching(false);
    };

    const add = async (ids: string[]) => {
        setPending(true);
        const added = await attempt(async () => {
            const created = await onNewModels(ids);
            const fresh = created.filter(
                (model) => !models.some((listed) => listed.id === model.id),
            );
            if (fresh.length > 0) {
                await onChange([...models, ...fresh]);
            }
        });
        setPending(false);
        return added;
    };

    const confirmAdd = async () => {
        if (pending) {
            return;
        }
        const id = draftId.trim();
        if (id === "" || models.some((model) => model.id === id)) {
            setDraftId("");
            setFieldOpen(false);
            return;
        }
        if (await add([id])) {
            setDraftId("");
            setFieldOpen(false);
        }
    };

    const addPicked = async (picked: string[]) => {
        await add(picked);
        setRemote(null);
    };

    const remove = (id: string) => {
        void attempt(() => onChange(models.filter((model) => model.id !== id)));
    };

    const replace = (edited: Model) => {
        void attempt(() =>
            onChange(
                models.map((model) =>
                    model.id === edited.id ? edited : model,
                ),
            ),
        );
    };

    const underRow = (violation: FieldViolation): boolean => {
        const index = violatedModelIndex(violation);
        const model = index === undefined ? undefined : models[index];
        return model !== undefined && visible.includes(model);
    };

    const lines =
        failure === undefined ? [] : surfaceFailureTexts(failure, underRow, t);

    const rows = visible.map((model) => ({
        model,
        lines:
            failure === undefined
                ? []
                : modelRowViolationTexts(failure, models.indexOf(model), t),
    }));
    const detailed = rows.find((row) => row.lines.length > 0);
    const detail = failure === undefined ? "" : failureDetail(failure);

    return (
        <>
            <SettingsSection
                layout="stacked"
                title={t("provider.modelList")}
                description={t("provider.modelListHint")}
                error={
                    failure !== undefined && lines.length > 0 ? (
                        <FailureLines
                            lines={lines}
                            detail={detailed === undefined ? detail : ""}
                            t={t}
                        />
                    ) : undefined
                }
                actions={
                    <>
                        <Button
                            type="button"
                            variant="ghost"
                            size="xs"
                            disabled={fetchDisabled}
                            onClick={() => void fetchRemote()}
                            loading={fetching}
                        >
                            {t("provider.fetchModelList")}
                        </Button>
                        <Button
                            type="button"
                            variant="ghost"
                            size="xs"
                            disabled={pending}
                            onClick={() => setFieldOpen((v) => !v)}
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
                        paramCatalog={paramCatalog}
                        lines={rowLines}
                        detail={model === detailed?.model ? detail : ""}
                        disabled={pending}
                        onEnabledChange={(enabled) =>
                            replace({ ...model, enabled })
                        }
                        onEdit={() => setEditingId(model.id)}
                        onRemove={() => setRemoval({ model, open: true })}
                    />
                ))}
                {models.length > 0 && visible.length === 0 && (
                    <p className="py-3 text-small text-text-secondary">
                        {t("provider.noModels")}
                    </p>
                )}
                {fieldOpen && (
                    <div className="py-2">
                        <AddModelField
                            value={draftId}
                            pending={pending}
                            onChange={setDraftId}
                            onConfirm={() => void confirmAdd()}
                            onCancel={() => {
                                setDraftId("");
                                setFieldOpen(false);
                            }}
                        />
                    </div>
                )}
                {models.length === 0 && !fieldOpen && (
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
                        setRemoval({ ...removal, open: false });
                        remove(removal.model.id);
                    }}
                />
            )}
            <FetchModelsDialog
                remote={remote}
                existing={models.map((model) => model.id)}
                pending={pending}
                onClose={() => setRemote(null)}
                onAdd={(picked) => void addPicked(picked)}
            />
            <ModelEditDialog
                model={models.find((model) => model.id === editingId) ?? null}
                apiFormat={apiFormat}
                capabilityCatalog={capabilityCatalog}
                paramCatalog={paramCatalog}
                onClose={() => setEditingId(null)}
                onSave={(edited) => {
                    replace(edited);
                    setEditingId(null);
                }}
            />
        </>
    );
}
