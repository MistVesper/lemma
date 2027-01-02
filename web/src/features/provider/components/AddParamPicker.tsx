import type { TFunction } from "i18next";
import PlusIcon from "lucide-react/icons/plus";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { ResolvedVendor } from "@/gen/surface/ResolvedVendor";
import type { ExtensionScope } from "@/gen/wire/ExtensionScope";
import { AnchoredPicker } from "@/ui/composites/AnchoredPicker";
import type { AnchoredPickerItem } from "@/ui/composites/AnchoredPicker";
import { WirePath } from "@/ui/composites/WirePath";
import { Button } from "@/ui/primitives/button";

import { isMounted, libraryZones } from "../model-features";
import type { ParameterEntry } from "../model-features";
import { VENDOR_LABELS } from "../vendor-labels";
import { VendorBadges } from "./VendorBadges";

interface AddParamPickerProps {
    entries: readonly ParameterEntry[];
    currentVendor: ResolvedVendor | undefined;
    onAdd: (entry: ParameterEntry) => void;
    /** Shows the row of a parameter the model already has. */
    onLocate: (entry: ParameterEntry) => void;
}

/**
 * Searchable library of the parameters a model lacks, with those its vendor
 * accepts above a line and the rest below; it stays open to add several. A
 * search also finds mounted parameters, which lead to their rows.
 */
export function AddParamPicker({
    entries,
    currentVendor,
    onAdd,
    onLocate,
}: AddParamPickerProps) {
    const { t } = useTranslation();
    const [open, setOpen] = useState(false);
    const toItem = (entry: ParameterEntry): AnchoredPickerItem => {
        const mounted = isMounted(entry);
        return {
            id: entry.key,
            label: t(`modelFeature.${entry.key}.label`),
            sublabel: t(`modelFeature.${entry.key}.desc`),
            keywords: [
                entry.key,
                entry.wire,
                ...scopeKeywords(entry.scope, t),
            ].join(" "),
            detail: (
                <span className="flex min-w-0 flex-wrap items-center gap-1 pt-1">
                    <WirePath path={entry.wire} />
                    <VendorBadges
                        scope={entry.scope}
                        currentVendor={currentVendor}
                    />
                </span>
            ),
            searchOnly: mounted,
            selected: mounted,
            trailing: mounted ? (
                <span className="shrink-0 text-caption text-text-secondary">
                    {t("provider.statusEnabled")}
                </span>
            ) : (
                <PlusIcon
                    aria-hidden="true"
                    className="size-4 shrink-0 text-text-secondary"
                />
            ),
            onSelect: () => (mounted ? onLocate : onAdd)(entry),
        };
    };
    return (
        <AnchoredPicker
            open={open}
            onOpenChange={setOpen}
            placement="toolbar"
            multiple
            divided
            searchPlaceholder={t("provider.paramSearchPlaceholder")}
            emptyText={t("provider.noMatchingParams")}
            exhaustedText={t("provider.allParamsEnabled")}
            groups={libraryZones(entries, currentVendor).map((zone, index) => ({
                id: `zone-${index}`,
                items: zone.map(toItem),
            }))}
            trigger={
                <Button
                    type="button"
                    variant="outline"
                    size="sm"
                >
                    <PlusIcon />
                    {t("provider.addParam")}
                </Button>
            }
        />
    );
}

/** The wire and display names of `scope` a search matches. */
function scopeKeywords(scope: ExtensionScope, t: TFunction): string[] {
    switch (scope.case) {
        case "standard":
            return [];
        case "generic":
            return [scope.case, t("provider.vendorGeneric")];
        case "legacy":
            return [scope.case, t("provider.vendorLegacy")];
        case "vendors":
            return scope.value.flatMap((vendor) => [
                vendor,
                t(VENDOR_LABELS[vendor]),
            ]);
    }
}
