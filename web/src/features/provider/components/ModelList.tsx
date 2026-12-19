import { create } from "@bufbuild/protobuf";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { Failure } from "@/gen/lemma/v1/errors_pb";
import { ModelSchema } from "@/gen/lemma/v1/provider_pb";
import type {
    ApiFormat,
    CapabilityCatalogItem,
    Model,
    ModelTemplate,
    ParamCatalogItem,
} from "@/gen/lemma/v1/provider_pb";
import { failureText } from "@/i18n/failure-text";
import { toFailure } from "@/rpc/errors";
import { FailureLines } from "@/store/failure-notice";
import {
    Button,
    CheckIcon,
    InputGroup,
    InputGroupAddon,
    InputGroupButton,
    InputGroupInput,
    isImeComposing,
    SearchInput,
    SettingsSectionCompact,
    XIcon,
} from "@/ui";

import { newModel } from "../new-model";
import { FetchModelsDialog } from "./FetchModelsDialog";
import { ModelEditDialog } from "./ModelEditDialog";
import { ModelRow } from "./ModelRow";

interface ModelListProps {
    apiFormat: ApiFormat;
    models: Model[];
    capabilityCatalog: readonly CapabilityCatalogItem[];
    paramCatalog: readonly ParamCatalogItem[];
    modelTemplate: ModelTemplate | undefined;
    fetchDisabled: boolean;
    onChange: (models: Model[]) => void;
    onFetch: () => Promise<string[]>;
}

/**
 * Editable model list of a provider: search, enable switches, removal, manual
 * additions, and picks from the fetched upstream list, both created from
 * `modelTemplate`.
 */
export function ModelList({
    apiFormat,
    models,
    capabilityCatalog,
    paramCatalog,
    modelTemplate,
    fetchDisabled,
    onChange,
    onFetch,
}: ModelListProps) {
    const { t } = useTranslation();
    const [fetching, setFetching] = useState(false);
    const [fetchFailure, setFetchFailure] = useState<Failure | undefined>(
        undefined,
    );
    const [remote, setRemote] = useState<string[] | null>(null);
    const [adding, setAdding] = useState(false);
    const [draftId, setDraftId] = useState("");
    const [query, setQuery] = useState("");
    const [editingId, setEditingId] = useState<string | null>(null);
    const q = query.trim().toLowerCase();
    const visible =
        q === ""
            ? models
            : models.filter(
                  (model) =>
                      model.id.toLowerCase().includes(q) ||
                      model.name.toLowerCase().includes(q),
              );

    const fetchRemote = async () => {
        setFetching(true);
        setFetchFailure(undefined);
        try {
            setRemote(await onFetch());
        } catch (e) {
            setFetchFailure(toFailure(e));
        } finally {
            setFetching(false);
        }
    };

    const confirmAdd = () => {
        const id = draftId.trim();
        setDraftId("");
        setAdding(false);
        if (id === "" || models.some((model) => model.id === id)) {
            return;
        }
        onChange([...models, newModel(id, modelTemplate)]);
    };

    const remove = (id: string) =>
        onChange(models.filter((model) => model.id !== id));

    const setEnabled = (id: string, enabled: boolean) =>
        onChange(
            models.map((model) =>
                model.id === id
                    ? create(ModelSchema, { ...model, enabled })
                    : model,
            ),
        );

    return (
        <>
            <SettingsSectionCompact
                title={t("provider.modelListHint")}
                error={
                    fetchFailure === undefined ? undefined : (
                        <FailureLines
                            lines={[failureText(fetchFailure, t)]}
                            detail={fetchFailure.detail}
                            t={t}
                        />
                    )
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
                            onClick={() => setAdding((v) => !v)}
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
                {visible.map((model) => (
                    <ModelRow
                        key={model.id}
                        model={model}
                        paramCatalog={paramCatalog}
                        onEnabledChange={(enabled) =>
                            setEnabled(model.id, enabled)
                        }
                        onEdit={() => setEditingId(model.id)}
                        onRemove={() => remove(model.id)}
                    />
                ))}
                {models.length > 0 && visible.length === 0 && (
                    <p className="py-2.5 text-small text-muted-foreground">
                        {t("provider.noModels")}
                    </p>
                )}
                {adding && (
                    <div className="py-2">
                        <InputGroup>
                            <InputGroupInput
                                aria-label={t("provider.addModel")}
                                value={draftId}
                                onChange={(e) => setDraftId(e.target.value)}
                                placeholder={t("provider.modelPlaceholder")}
                                onKeyDown={(e) => {
                                    if (isImeComposing(e.nativeEvent)) {
                                        return;
                                    }
                                    if (e.key === "Enter") {
                                        e.preventDefault();
                                        confirmAdd();
                                    } else if (e.key === "Escape") {
                                        setDraftId("");
                                        setAdding(false);
                                    }
                                }}
                            />
                            <InputGroupAddon align="inline-end">
                                <InputGroupButton
                                    size="icon-xs"
                                    aria-label={t("provider.addModel")}
                                    onClick={confirmAdd}
                                    disabled={draftId.trim() === ""}
                                >
                                    <CheckIcon />
                                </InputGroupButton>
                                <InputGroupButton
                                    size="icon-xs"
                                    aria-label={t("common.cancel")}
                                    onClick={() => {
                                        setDraftId("");
                                        setAdding(false);
                                    }}
                                >
                                    <XIcon />
                                </InputGroupButton>
                            </InputGroupAddon>
                        </InputGroup>
                    </div>
                )}
                {models.length === 0 && !adding && (
                    <p className="py-2.5 text-small text-muted-foreground">
                        {t("provider.emptyModels")}
                    </p>
                )}
            </SettingsSectionCompact>
            <FetchModelsDialog
                remote={remote}
                existing={models.map((model) => model.id)}
                onClose={() => setRemote(null)}
                onAdd={(picked) => {
                    onChange([
                        ...models,
                        ...picked.map((id) => newModel(id, modelTemplate)),
                    ]);
                    setRemote(null);
                }}
            />
            <ModelEditDialog
                model={models.find((model) => model.id === editingId) ?? null}
                apiFormat={apiFormat}
                capabilityCatalog={capabilityCatalog}
                paramCatalog={paramCatalog}
                onClose={() => setEditingId(null)}
                onSave={(edited) => {
                    onChange(
                        models.map((model) =>
                            model.id === edited.id ? edited : model,
                        ),
                    );
                    setEditingId(null);
                }}
            />
        </>
    );
}
