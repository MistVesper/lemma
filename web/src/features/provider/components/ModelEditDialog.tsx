import {
    Button,
    Dialog,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
    SettingsRow,
    Switch,
} from "@lemma/ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { API_FORMAT_I18N_KEYS } from "../api-format";
import type { ApiFormat } from "../api-format";
import { mountConfig } from "../feature-catalog/feature-config";
import type { FeatureConfig } from "../feature-catalog/feature-config";
import { featureEntries, withFeatureConfig } from "../model-features";
import type { FeatureName } from "../model-features";
import type { Model } from "../store";
import { FeatureCard } from "./FeatureCard";
import { FeaturePool } from "./FeaturePool";
import { FeatureSummary } from "./FeatureSummary";
import { ModelBasicFields } from "./ModelBasicFields";

interface ModelEditDialogProps {
    /** The model being edited; `null` keeps the dialog closed. */
    model: Model | null;
    apiFormat: ApiFormat;
    onSave: (model: Model) => void;
    onClose: () => void;
}

/**
 * Dialog editing one model of a provider: identity fields, capability switches,
 * and the request features it mounts with their declarations.
 */
export function ModelEditDialog({
    model,
    apiFormat,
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
    onSave,
}: {
    model: Model;
    apiFormat: ApiFormat;
    onSave: (model: Model) => void;
}) {
    const { t } = useTranslation();
    const [draft, setDraft] = useState(model);
    const entries = featureEntries(draft.features);
    const setConfig = (name: FeatureName, config: FeatureConfig | undefined) =>
        setDraft((current) => ({
            ...current,
            features: withFeatureConfig(current.features, name, config),
        }));
    const capabilities = entries.filter(
        ({ spec }) => spec.surface === "capability",
    );
    const requestFeatures = entries.filter(
        ({ spec }) => spec.surface !== "capability",
    );
    return (
        <>
            <DialogHeader>
                <DialogTitle>{t("provider.editModel")}</DialogTitle>
                <DialogDescription>
                    {t(API_FORMAT_I18N_KEYS[apiFormat])}
                </DialogDescription>
            </DialogHeader>
            <div className="-mx-4 flex min-h-0 flex-col gap-4 overflow-y-auto px-4">
                <div>
                    <ModelBasicFields
                        model={draft}
                        onChange={setDraft}
                    />
                </div>
                <section className="flex flex-col border-t border-border pt-4">
                    <h3 className="text-body font-medium">
                        {t("provider.basicFeatures")}
                    </h3>
                    {capabilities.map((entry) => (
                        <SettingsRow
                            key={entry.name}
                            label={<FeatureSummary entry={entry} />}
                        >
                            <Switch
                                checked={entry.config !== undefined}
                                onCheckedChange={(on) =>
                                    setConfig(
                                        entry.name,
                                        on
                                            ? mountConfig(entry.spec)
                                            : undefined,
                                    )
                                }
                                aria-label={t(
                                    `modelFeature.${entry.name}.label`,
                                )}
                            />
                        </SettingsRow>
                    ))}
                </section>
                <section className="flex flex-col gap-3 border-t border-border pt-4">
                    <div className="flex flex-col gap-0.5">
                        <h3 className="text-body font-medium">
                            {t("provider.extendedFeatures")}
                        </h3>
                        <p className="text-small text-muted-foreground">
                            {t("provider.extendedFeaturesDesc", {
                                format: t(API_FORMAT_I18N_KEYS[apiFormat]),
                            })}
                        </p>
                    </div>
                    <FeaturePool
                        entries={requestFeatures.filter(
                            ({ config }) => config === undefined,
                        )}
                        onMount={({ name, spec }) =>
                            setConfig(name, mountConfig(spec))
                        }
                    />
                    {requestFeatures.map(
                        (entry) =>
                            entry.config !== undefined && (
                                <FeatureCard
                                    key={entry.name}
                                    entry={entry}
                                    config={entry.config}
                                    onChange={(config) =>
                                        setConfig(entry.name, config)
                                    }
                                    onUnmount={() =>
                                        setConfig(entry.name, undefined)
                                    }
                                />
                            ),
                    )}
                </section>
            </div>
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
