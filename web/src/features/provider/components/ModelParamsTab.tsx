import XIcon from "lucide-react/icons/x";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { ParamSpec } from "@/gen/wire/ParamSpec";
import { IconButton } from "@/ui/composites/IconButton";
import type { ModelBrand } from "@/ui/composites/ModelBrandIcon";
import { PaneTable, PaneTableRow } from "@/ui/composites/PaneTable";

import { isMounted } from "../model-features";
import type { ParameterEntry } from "../model-features";
import { AddParamPicker } from "./AddParamPicker";
import { FeatureDetails } from "./FeatureDetails";
import { ParamDefaultField } from "./ParamDefaultField";

interface ModelParamsTabProps {
    entries: readonly ParameterEntry[];
    brand: ModelBrand | undefined;
    onMount: (entry: ParameterEntry) => void;
    onUnmount: (entry: ParameterEntry) => void;
    onSpecChange: (spec: ParamSpec) => void;
}

/**
 * The parameters a model sends, each with its default value and a button that
 * removes it, below a header that adds more.
 */
export function ModelParamsTab({
    entries,
    brand,
    onMount,
    onUnmount,
    onSpecChange,
}: ModelParamsTabProps) {
    const { t } = useTranslation();
    const [revealed, setRevealed] = useState<string>();
    const mounted = entries.filter(isMounted);
    return (
        <PaneTable
            label={t("provider.parameters")}
            valueLabel={t("provider.defaultValue")}
            action={
                <AddParamPicker
                    entries={entries}
                    brand={brand}
                    onAdd={(entry) => {
                        onMount(entry);
                        setRevealed(entry.key);
                    }}
                    onLocate={(entry) => setRevealed(entry.key)}
                />
            }
        >
            {mounted.length === 0 && (
                <p className="py-12 text-center text-small text-text-secondary">
                    {t("provider.emptyParams")}
                </p>
            )}
            {mounted.map((entry) => {
                const name = t(`modelFeature.${entry.key}.label`);
                return (
                    <PaneTableRow
                        key={entry.key}
                        label={name}
                        entering={entry.key === revealed}
                        details={
                            <FeatureDetails
                                entry={entry}
                                described
                            />
                        }
                        value={
                            entry.entryKind === "param" &&
                            entry.spec !== undefined ? (
                                <ParamDefaultField
                                    spec={entry.spec}
                                    catalog={entry.catalog}
                                    onChange={onSpecChange}
                                />
                            ) : (
                                <span className="px-2.5 text-body text-text-tertiary">
                                    {t("provider.statusEnabled")}
                                </span>
                            )
                        }
                        action={
                            <IconButton
                                label={t("provider.unmountFeature", { name })}
                                onClick={() => onUnmount(entry)}
                            >
                                <XIcon />
                            </IconButton>
                        }
                    />
                );
            })}
        </PaneTable>
    );
}
