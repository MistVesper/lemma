import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { CapabilityCatalogItem } from "@/gen/wire/CapabilityCatalogItem";
import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import { EditorDialogLayout } from "@/ui/composites/EditorDialogLayout";
import { ModelBrandIcon } from "@/ui/composites/ModelBrandIcon";
import { PaneSection } from "@/ui/composites/PaneSection";
import { SwitchRow } from "@/ui/composites/SwitchRow";
import { Button } from "@/ui/primitives/button";
import { Dialog, DialogClose, DialogContent } from "@/ui/primitives/dialog";
import { ScrollArea } from "@/ui/primitives/scroll-area";

import { API_FORMAT_I18N_KEYS } from "../api-format";
import { brandFallback, modelVendor, vendorBrand } from "../model-brand";
import {
    capabilityEntries,
    isMounted,
    parameterEntries,
    withCapability,
    withModelParam,
} from "../model-features";
import type { ParameterEntry } from "../model-features";
import { FeatureDetails } from "./FeatureDetails";
import { ModelBasicFields } from "./ModelBasicFields";
import { ModelParamsTab } from "./ModelParamsTab";

/**
 * The model being edited. A closed editor keeps its content while the dialog
 * fades out, and `version` tells one opening from the next.
 */
export interface EditFlow {
    model: Model;
    open: boolean;
    version: number;
}

interface ModelEditorProps {
    apiFormat: ApiFormat;
    baseUrl: string;
    capabilityCatalog: readonly CapabilityCatalogItem[];
    paramCatalog: readonly ParamCatalogItem[];
    onSave: (model: Model) => void;
}

/**
 * Dialog editing one model of a provider: metadata and capabilities in one tab,
 * and the parameters its requests carry in the other.
 */
export function ModelEditDialog({
    flow,
    onClose,
    ...editor
}: ModelEditorProps & { flow: EditFlow | undefined; onClose: () => void }) {
    return (
        <Dialog
            open={flow?.open ?? false}
            onOpenChange={() => onClose()}
        >
            <DialogContent size="xl">
                {flow !== undefined && (
                    <ModelEditForm
                        key={flow.version}
                        model={flow.model}
                        {...editor}
                    />
                )}
            </DialogContent>
        </Dialog>
    );
}

function ModelEditForm({
    model,
    apiFormat,
    baseUrl,
    capabilityCatalog,
    paramCatalog,
    onSave,
}: ModelEditorProps & { model: Model }) {
    const { t } = useTranslation();
    const [draft, setDraft] = useState(model);
    const name = draft.name.trim() === "" ? draft.id : draft.name.trim();
    const vendor = modelVendor(draft, baseUrl);
    const parameters = parameterEntries(
        draft,
        apiFormat,
        capabilityCatalog,
        paramCatalog,
    );
    const setCapability = (key: string, enabled: boolean) =>
        setDraft((cur) => withCapability(cur, apiFormat, key, enabled));
    const setMounted = (entry: ParameterEntry, mounted: boolean) => {
        if (entry.entryKind === "flag") {
            setCapability(entry.key, mounted);
            return;
        }
        const spec = mounted ? entry.catalog.template : undefined;
        setDraft((cur) => withModelParam(cur, apiFormat, entry.key, spec));
    };

    return (
        <EditorDialogLayout
            icon={
                <ModelBrandIcon
                    brand={vendorBrand(vendor)}
                    fallback={brandFallback(draft)}
                    size="header"
                />
            }
            title={name}
            identifier={draft.id}
            note={t(API_FORMAT_I18N_KEYS[apiFormat])}
            closeLabel={t("common.close")}
            defaultTab="model"
            tabs={[
                {
                    value: "model",
                    label: t("provider.model"),
                    content: (
                        <ScrollArea fade>
                            <div className="flex flex-col gap-6 p-6">
                                <ModelBasicFields
                                    model={draft}
                                    baseUrl={baseUrl}
                                    onChange={setDraft}
                                />
                                <PaneSection
                                    title={t("provider.capabilities")}
                                    divider="none"
                                >
                                    <div className="grid gap-x-6 sm:grid-cols-2">
                                        {capabilityEntries(
                                            draft,
                                            apiFormat,
                                            capabilityCatalog,
                                        ).map((entry) => (
                                            <SwitchRow
                                                key={entry.key}
                                                label={t(
                                                    `modelFeature.${entry.key}.label`,
                                                )}
                                                checked={entry.enabled}
                                                onCheckedChange={(on) =>
                                                    setCapability(entry.key, on)
                                                }
                                            >
                                                <FeatureDetails
                                                    entry={entry}
                                                    currentVendor={vendor}
                                                    described={false}
                                                />
                                            </SwitchRow>
                                        ))}
                                    </div>
                                </PaneSection>
                            </div>
                        </ScrollArea>
                    ),
                },
                {
                    value: "parameters",
                    label: t("provider.parameters"),
                    count: parameters.filter(isMounted).length,
                    content: (
                        <ModelParamsTab
                            entries={parameters}
                            currentVendor={vendor}
                            onMount={(entry) => setMounted(entry, true)}
                            onUnmount={(entry) => setMounted(entry, false)}
                            onSpecChange={(spec) =>
                                setDraft((cur) =>
                                    withModelParam(
                                        cur,
                                        apiFormat,
                                        spec.key,
                                        spec,
                                    ),
                                )
                            }
                        />
                    ),
                },
            ]}
            footer={
                <>
                    <DialogClose render={<Button variant="outline" />}>
                        {t("common.cancel")}
                    </DialogClose>
                    <Button
                        type="button"
                        onClick={() => onSave({ ...draft, name })}
                    >
                        {t("common.save")}
                    </Button>
                </>
            }
        />
    );
}
