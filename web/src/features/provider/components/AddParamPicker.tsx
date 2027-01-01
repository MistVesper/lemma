import type { TFunction } from "i18next";
import PlusIcon from "lucide-react/icons/plus";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { AnchoredPicker } from "@/ui/composites/AnchoredPicker";
import type { AnchoredPickerGroup } from "@/ui/composites/AnchoredPicker";
import type { ModelBrand } from "@/ui/composites/ModelBrandIcon";
import { WirePath } from "@/ui/composites/WirePath";
import { Button } from "@/ui/primitives/button";

import { groupByScope, isMounted } from "../model-features";
import type { ParameterEntry, ParameterScope } from "../model-features";
import { brandLabel } from "../vendor-labels";
import { VendorBadges } from "./VendorBadges";

interface AddParamPickerProps {
    entries: readonly ParameterEntry[];
    brand: ModelBrand | undefined;
    onAdd: (entry: ParameterEntry) => void;
    /** Shows the row of a parameter the model already has. */
    onLocate: (entry: ParameterEntry) => void;
}

/**
 * Searchable library of the parameters a model lacks, grouped by vendor scope;
 * it stays open to add several. A search also finds mounted parameters, which
 * lead to their rows.
 */
export function AddParamPicker({
    entries,
    brand,
    onAdd,
    onLocate,
}: AddParamPickerProps) {
    const { t } = useTranslation();
    const [open, setOpen] = useState(false);
    const groups = groupByScope(entries, brand).map(
        ({ scope, entries: scoped }): AnchoredPickerGroup => ({
            id: scope,
            label: scopeLabel(scope, brand, t),
            items: scoped.map((entry) => {
                const mounted = isMounted(entry);
                return {
                    id: entry.key,
                    label: t(`modelFeature.${entry.key}.label`),
                    sublabel: t(`modelFeature.${entry.key}.desc`),
                    keywords: [entry.key, entry.wire, ...entry.vendors].join(
                        " ",
                    ),
                    detail: (
                        <span className="flex min-w-0 flex-wrap items-center gap-1 pt-1">
                            <WirePath path={entry.wire} />
                            {scope === "otherVendors" && (
                                <VendorBadges vendors={entry.vendors} />
                            )}
                        </span>
                    ),
                    searchOnly: mounted,
                    selected: mounted,
                    onSelect: () => (mounted ? onLocate : onAdd)(entry),
                };
            }),
        }),
    );
    return (
        <AnchoredPicker
            open={open}
            onOpenChange={setOpen}
            placement="toolbar"
            multiple
            searchPlaceholder={t("provider.paramSearchPlaceholder")}
            emptyText={t("provider.noParams")}
            groups={groups}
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

function scopeLabel(
    scope: ParameterScope,
    brand: ModelBrand | undefined,
    t: TFunction,
): string {
    switch (scope) {
        case "modelVendor": {
            const key = brand === undefined ? undefined : brandLabel(brand);
            return t(key ?? "provider.otherVendors");
        }
        case "standard":
            return t("provider.standardGroup");
        case "generic":
            return t("provider.vendorGeneric");
        case "otherVendors":
            return t("provider.otherVendors");
        case "legacy":
            return t("provider.vendorLegacy");
    }
}
