import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { CapabilityCatalogItem } from "@/gen/wire/CapabilityCatalogItem";
import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import { PaneSection } from "@/ui/composites/PaneSection";
import { SettingsRow } from "@/ui/composites/SettingsField";
import { Button } from "@/ui/primitives/button";
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from "@/ui/primitives/dialog";
import { ScrollArea } from "@/ui/primitives/scroll-area";
import { Switch } from "@/ui/primitives/switch";

import { API_FORMAT_I18N_KEYS } from "../api-format";
import {
    basicCapabilityEntries,
    extendedFeatureEntries,
    withCapability,
    withModelParam,
} from "../model-features";
import type { ExtendedFeatureEntry } from "../model-features";
import { FeatureCard } from "./FeatureCard";
import { FeaturePool } from "./FeaturePool";
import { FeatureSummary } from "./FeatureSummary";
import { ModelBasicFields } from "./ModelBasicFields";

interface ModelEditDialogProps {
    model: Model | null;
    apiFormat: ApiFormat;
    capabilityCatalog: readonly CapabilityCatalogItem[];
    paramCatalog: readonly ParamCatalogItem[];
    onSave: (model: Model) => void;
    onClose: () => void;
}

/**
 * Dialog editing one model of a provider: identity fields, capability switches,
 * and optional web capability flags and request parameters.
 */
export function ModelEditDialog({
    model,
    apiFormat,
    capabilityCatalog,
    paramCatalog,
    onSave,
    onClose,
}: ModelEditDialogProps) {
    const { t } = useTranslation();
    return (
        <Dialog
            open={model !== null}
            onOpenChange={() => onClose()}
        >
            <DialogContent
                size="xl"
                closeLabel={t("common.close")}
            >
                {model !== null && (
                    <ModelEditForm
                        key={model.id}
                        model={model}
                        apiFormat={apiFormat}
                        capabilityCatalog={capabilityCatalog}
                        paramCatalog={paramCatalog}
                        onSave={onSave}
                    />
                )}
            </DialogContent>
        </Dialog>
    );
}

function ModelEditForm({
    model,
    apiFormat,
    capabilityCatalog,
    paramCatalog,
    onSave,
}: {
    model: Model;
    apiFormat: ApiFormat;
    capabilityCatalog: readonly CapabilityCatalogItem[];
    paramCatalog: readonly ParamCatalogItem[];
    onSave: (model: Model) => void;
}) {
    const { t } = useTranslation();
    const [draft, setDraft] = useState(model);
    const formatKey = API_FORMAT_I18N_KEYS[apiFormat];
    const capabilities = basicCapabilityEntries(
        draft,
        apiFormat,
        capabilityCatalog,
    );
    const extended = extendedFeatureEntries(
        draft,
        apiFormat,
        capabilityCatalog,
        paramCatalog,
    );
    const unmounted = extended.filter((entry) =>
        entry.entryKind === "webCapability"
            ? !entry.mounted
            : entry.spec === undefined,
    );
    const mount = (entry: ExtendedFeatureEntry) => {
        if (entry.entryKind === "webCapability") {
            setDraft((cur) => withCapability(cur, entry.key, true));
        } else {
            setDraft((cur) =>
                withModelParam(
                    cur,
                    apiFormat,
                    paramCatalog,
                    entry.key,
                    entry.catalog.template,
                ),
            );
        }
    };

    return (
        <>
            <DialogHeader>
                <DialogTitle>{t("provider.editModel")}</DialogTitle>
                <DialogDescription>{t(formatKey)}</DialogDescription>
            </DialogHeader>
            <ScrollArea
                fade
                className="-mx-4"
            >
                <div className="flex flex-col gap-4 px-4">
                    <div>
                        <ModelBasicFields
                            model={draft}
                            onChange={setDraft}
                        />
                    </div>
                    <PaneSection
                        title={t("provider.basicFeatures")}
                        divider="top"
                    >
                        <div className="flex flex-col">
                            {capabilities.map((entry) => (
                                <SettingsRow
                                    key={entry.key}
                                    label={<FeatureSummary entry={entry} />}
                                >
                                    <Switch
                                        checked={entry.enabled}
                                        onCheckedChange={(on) =>
                                            setDraft((cur) =>
                                                withCapability(
                                                    cur,
                                                    entry.key,
                                                    on,
                                                ),
                                            )
                                        }
                                        aria-label={t(
                                            `modelFeature.${entry.key}.label`,
                                        )}
                                    />
                                </SettingsRow>
                            ))}
                        </div>
                    </PaneSection>
                    <PaneSection
                        title={t("provider.extendedFeatures")}
                        divider="top"
                    >
                        <div className="flex flex-col gap-4">
                            <FeaturePool
                                entries={unmounted}
                                onMount={mount}
                            />
                            {extended.map((entry) => {
                                if (entry.entryKind === "webCapability") {
                                    return (
                                        entry.mounted && (
                                            <FeatureCard
                                                key={entry.key}
                                                entry={entry}
                                                onUnmount={() =>
                                                    setDraft((cur) =>
                                                        withCapability(
                                                            cur,
                                                            entry.key,
                                                            false,
                                                        ),
                                                    )
                                                }
                                            />
                                        )
                                    );
                                }
                                return (
                                    entry.spec !== undefined && (
                                        <FeatureCard
                                            key={entry.key}
                                            entry={entry}
                                            param={{
                                                spec: entry.spec,
                                                catalog: entry.catalog,
                                            }}
                                            onChangeParam={(nextSpec) =>
                                                setDraft((cur) =>
                                                    withModelParam(
                                                        cur,
                                                        apiFormat,
                                                        paramCatalog,
                                                        entry.key,
                                                        nextSpec,
                                                    ),
                                                )
                                            }
                                            onUnmount={() =>
                                                setDraft((cur) =>
                                                    withModelParam(
                                                        cur,
                                                        apiFormat,
                                                        paramCatalog,
                                                        entry.key,
                                                        undefined,
                                                    ),
                                                )
                                            }
                                        />
                                    )
                                );
                            })}
                        </div>
                    </PaneSection>
                </div>
            </ScrollArea>
            <DialogFooter>
                <DialogClose render={<Button variant="outline" />}>
                    {t("common.cancel")}
                </DialogClose>
                <Button
                    type="button"
                    onClick={() =>
                        onSave({
                            ...draft,
                            name:
                                draft.name.trim() === ""
                                    ? draft.id
                                    : draft.name.trim(),
                        })
                    }
                >
                    {t("common.save")}
                </Button>
            </DialogFooter>
        </>
    );
}
