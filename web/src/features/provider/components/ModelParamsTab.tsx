import XIcon from "lucide-react/icons/x";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { ResolvedVendor } from "@/gen/surface/ResolvedVendor";
import type { ParamSpec } from "@/gen/wire/ParamSpec";
import type { ModelFeatureKey } from "@/i18n/model-feature-keys";
import { IconButton } from "@/ui/composites/IconButton";
import {
    PaneTable,
    PaneTableExit,
    PaneTableRow,
} from "@/ui/composites/PaneTable";

import { isMounted } from "../model-features";
import type { ParameterEntry } from "../model-features";
import { AddParamPicker } from "./AddParamPicker";
import { FeatureDetails } from "./FeatureDetails";
import { ParamDefaultField } from "./ParamDefaultField";

interface ModelParamsTabProps {
    entries: readonly ParameterEntry[];
    currentVendor: ResolvedVendor | undefined;
    onMount: (entry: ParameterEntry) => void;
    onUnmount: (entry: ParameterEntry) => void;
    onSpecChange: (spec: ParamSpec) => void;
}

/** Removed parameters whose rows still collapse, as they were before. */
type LeavingEntries = ReadonlyMap<ModelFeatureKey, ParameterEntry>;

/**
 * The parameters a model sends, each with its default value and a button that
 * removes it, below a header that adds more.
 */
export function ModelParamsTab({
    entries,
    currentVendor,
    onMount,
    onUnmount,
    onSpecChange,
}: ModelParamsTabProps) {
    const { t } = useTranslation();
    const [revealed, setRevealed] = useState<string>();
    const [leaving, setLeaving] = useState<LeavingEntries>(new Map());
    const settle = (key: ModelFeatureKey) =>
        setLeaving(
            (current) => new Map([...current].filter(([left]) => left !== key)),
        );
    const rowOf = (entry: ParameterEntry, entering: boolean) => (
        <ParameterRow
            key={entry.key}
            entry={entry}
            currentVendor={currentVendor}
            entering={entering}
            onRemove={() => {
                setLeaving((current) => new Map(current).set(entry.key, entry));
                onUnmount(entry);
            }}
            onSpecChange={onSpecChange}
        />
    );
    return (
        <PaneTable
            label={t("provider.parameters")}
            valueLabel={t("provider.defaultValue")}
            action={
                <AddParamPicker
                    entries={entries}
                    currentVendor={currentVendor}
                    onAdd={(entry) => {
                        settle(entry.key);
                        onMount(entry);
                        setRevealed(entry.key);
                    }}
                    onLocate={(entry) => setRevealed(entry.key)}
                />
            }
        >
            {!entries.some(isMounted) && (
                <p className="py-12 text-center text-small text-text-secondary">
                    {t("provider.emptyParams")}
                </p>
            )}
            {entries.map((entry) => {
                if (isMounted(entry)) {
                    return rowOf(entry, entry.key === revealed);
                }
                const left = leaving.get(entry.key);
                return left === undefined ? null : (
                    <PaneTableExit
                        key={`${entry.key}-exit`}
                        onExited={() => settle(entry.key)}
                    >
                        {rowOf(left, false)}
                    </PaneTableExit>
                );
            })}
        </PaneTable>
    );
}

function ParameterRow({
    entry,
    currentVendor,
    entering,
    onRemove,
    onSpecChange,
}: {
    entry: ParameterEntry;
    currentVendor: ResolvedVendor | undefined;
    entering: boolean;
    onRemove: () => void;
    onSpecChange: (spec: ParamSpec) => void;
}) {
    const { t } = useTranslation();
    const name = t(`modelFeature.${entry.key}.label`);
    return (
        <PaneTableRow
            label={name}
            entering={entering}
            details={
                <FeatureDetails
                    entry={entry}
                    currentVendor={currentVendor}
                    described
                />
            }
            value={
                entry.entryKind === "param" && entry.spec !== undefined ? (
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
                    onClick={onRemove}
                >
                    <XIcon />
                </IconButton>
            }
        />
    );
}
