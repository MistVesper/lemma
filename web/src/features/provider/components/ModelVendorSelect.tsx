import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { ModelBrandIcon } from "@/ui/composites/ModelBrandIcon";
import { Select } from "@/ui/composites/Select";

import { modelBrand, vendorBrand } from "../model-brand";
import { brandLabel, VENDOR_LABELS } from "../vendor-labels";

interface ModelVendorSelectProps {
    id: string;
    modelId: string;
    baseUrl: string;
    vendor: string;
    onChange: (vendor: string) => void;
}

/**
 * Vendor of a model with its brand mark; Auto leaves the vendor empty and names
 * the one found from the model ID and endpoint, and an unlisted vendor stays
 * selectable.
 */
export function ModelVendorSelect({
    id,
    modelId,
    baseUrl,
    vendor,
    onChange,
}: ModelVendorSelectProps) {
    const { t } = useTranslation();
    const detected = modelBrand({ id: modelId, vendor: "" }, baseUrl);
    const detectedKey =
        detected === undefined ? undefined : brandLabel(detected);
    const known = VENDOR_LABELS.map(([value, label]) => ({
        value: value as string,
        label: vendorOption(value, t(label)),
    }));
    const items: { value: string | null; label: ReactNode }[] = [
        {
            value: null,
            label: (
                <span className="truncate">
                    {t("provider.vendorAuto")}
                    {detectedKey !== undefined && (
                        <span className="text-text-secondary">
                            {" · "}
                            {t(detectedKey)}
                        </span>
                    )}
                </span>
            ),
        },
        ...known,
        ...(vendor === "" || known.some((item) => item.value === vendor)
            ? []
            : [{ value: vendor, label: vendorOption(vendor, vendor) }]),
    ];
    return (
        <Select
            id={id}
            items={items}
            value={vendor === "" ? null : vendor}
            width="full"
            onValueChange={(next) => onChange(next ?? "")}
        />
    );
}

function vendorOption(vendor: string, text: string): ReactNode {
    return (
        <span className="flex items-center gap-2">
            <ModelBrandIcon
                brand={vendorBrand(vendor)}
                fallback={text}
            />
            {text}
        </span>
    );
}
