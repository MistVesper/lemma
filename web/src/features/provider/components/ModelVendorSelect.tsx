import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { ModelBrandIcon } from "@/ui/composites/ModelBrandIcon";
import { Select } from "@/ui/composites/Select";

import { modelVendor, vendorBrand } from "../model-brand";
import { KNOWN_VENDORS, VENDOR_LABELS } from "../vendor-labels";

interface ModelVendorSelectProps {
    id: string;
    modelId: string;
    baseUrl: string;
    vendor: string;
    onChange: (vendor: string) => void;
}

/**
 * Vendor of a model with its brand mark; Auto leaves the vendor empty and names
 * the one found from the endpoint and model ID, and an unlisted vendor stays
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
    const detected = vendorBrand(
        modelVendor({ id: modelId, vendor: "" }, baseUrl),
    );
    const known = KNOWN_VENDORS.map((value) => ({
        value: value as string,
        label: vendorOption(value, t(VENDOR_LABELS[value])),
    }));
    const items: { value: string | null; label: ReactNode }[] = [
        {
            value: null,
            label: (
                <span className="truncate">
                    {t("provider.vendorAuto")}
                    {detected !== undefined && (
                        <span className="text-text-secondary">
                            {" · "}
                            {t(VENDOR_LABELS[detected])}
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
                brand={vendorBrand(modelVendor({ id: "", vendor }, ""))}
                fallback={text}
            />
            {text}
        </span>
    );
}
