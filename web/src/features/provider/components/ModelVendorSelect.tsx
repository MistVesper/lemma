import type { ParseKeys } from "i18next";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { ModelBrandIcon } from "@/ui/composites/ModelBrandIcon";
import { Select } from "@/ui/composites/Select";

import { modelBrand } from "../model-brand";

const VENDORS: readonly (readonly [vendor: string, label: ParseKeys])[] = [
    ["openai", "provider.vendorOpenai"],
    ["anthropic", "provider.vendorAnthropic"],
    ["gemini", "provider.vendorGemini"],
    ["deepseek", "provider.vendorDeepseek"],
    ["glm", "provider.vendorGlm"],
    ["kimi", "provider.vendorKimi"],
    ["qwen", "provider.vendorQwen"],
];

interface ModelVendorSelectProps {
    id: string;
    vendor: string;
    onChange: (vendor: string) => void;
}

/**
 * Vendor of a model with its brand mark; Auto leaves the vendor empty so the
 * brand comes from the model ID, and an unlisted vendor stays selectable.
 */
export function ModelVendorSelect({
    id,
    vendor,
    onChange,
}: ModelVendorSelectProps) {
    const { t } = useTranslation();
    const known = VENDORS.map(([value, label]) => ({
        value,
        label: brandLabel(value, t(label)),
    }));
    const items: { value: string | null; label: ReactNode }[] = [
        { value: null, label: t("provider.vendorAuto") },
        ...known,
        ...(vendor === "" || known.some((item) => item.value === vendor)
            ? []
            : [{ value: vendor, label: brandLabel(vendor, vendor) }]),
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

function brandLabel(vendor: string, text: string): ReactNode {
    return (
        <span className="flex items-center gap-2">
            <ModelBrandIcon
                brand={modelBrand({ id: "", vendor })}
                fallback={text}
            />
            {text}
        </span>
    );
}
