import HistoryIcon from "lucide-react/icons/history";
import LayersIcon from "lucide-react/icons/layers";
import { useTranslation } from "react-i18next";

import type { ResolvedVendor } from "@/gen/surface/ResolvedVendor";
import type { ExtensionScope } from "@/gen/wire/ExtensionScope";
import { ModelBrandIcon } from "@/ui/composites/ModelBrandIcon";
import { Badge } from "@/ui/primitives/badge";

import { vendorBrand } from "../model-brand";
import { KNOWN_VENDORS, VENDOR_LABELS } from "../vendor-labels";

interface VendorBadgesProps {
    scope: ExtensionScope;
    /** Vendor of the edited model, whose tag comes first and stands out. */
    currentVendor: ResolvedVendor | undefined;
}

/**
 * Tags naming who accepts a field outside the baseline of its API format: each
 * vendor with its brand mark, or a generic or legacy scope with an icon.
 */
export function VendorBadges({ scope, currentVendor }: VendorBadgesProps) {
    const { t } = useTranslation();
    switch (scope.case) {
        case "standard":
            return null;
        case "generic":
            return (
                <Badge icon={<LayersIcon className="size-3.25 shrink-0" />}>
                    {t("provider.vendorGeneric")}
                </Badge>
            );
        case "legacy":
            return (
                <Badge icon={<HistoryIcon className="size-3.25 shrink-0" />}>
                    {t("provider.vendorLegacy")}
                </Badge>
            );
        case "vendors": {
            const current = vendorBrand(currentVendor);
            const vendors = KNOWN_VENDORS.filter((vendor) =>
                scope.value.includes(vendor),
            ).toSorted((a, b) => Number(b === current) - Number(a === current));
            return vendors.map((vendor) => {
                const label = t(VENDOR_LABELS[vendor]);
                return (
                    <Badge
                        key={vendor}
                        tone={vendor === current ? "strong" : "neutral"}
                        icon={
                            <ModelBrandIcon
                                brand={vendor}
                                fallback={label}
                                size="compact"
                            />
                        }
                    >
                        {label}
                    </Badge>
                );
            });
        }
    }
}
