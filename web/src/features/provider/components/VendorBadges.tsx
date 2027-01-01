import type { ParseKeys } from "i18next";
import { useTranslation } from "react-i18next";

import { ModelBrandIcon } from "@/ui/composites/ModelBrandIcon";
import { Badge } from "@/ui/primitives/badge";

import { vendorBrand } from "../model-brand";
import { VENDOR_LABELS } from "../vendor-labels";

const SCOPE_LABELS: readonly (readonly [string, ParseKeys])[] = [
    ...VENDOR_LABELS,
    ["generic", "provider.vendorGeneric"],
    ["legacy", "provider.vendorLegacy"],
];

/**
 * Neutral tags naming the vendors that implement a field outside the baseline
 * of its API format, each with its brand mark; `generic` and `legacy` scopes
 * are plain text.
 */
export function VendorBadges({ vendors }: { vendors: readonly string[] }) {
    const { t } = useTranslation();
    return SCOPE_LABELS.filter(([scope]) => vendors.includes(scope)).map(
        ([scope, label]) => {
            const brand = vendorBrand(scope);
            return (
                <Badge
                    key={scope}
                    icon={
                        brand !== undefined && (
                            <ModelBrandIcon
                                brand={brand}
                                fallback={scope}
                                size="compact"
                            />
                        )
                    }
                >
                    {t(label)}
                </Badge>
            );
        },
    );
}
