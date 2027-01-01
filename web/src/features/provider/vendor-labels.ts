import type { ParseKeys } from "i18next";

import type { ModelBrand } from "@/ui/composites/ModelBrandIcon";

import { vendorBrand } from "./model-brand";

/** Vendors a model can declare, in the order selectors list them. */
export const VENDOR_LABELS = [
    ["openai", "provider.vendorOpenai"],
    ["anthropic", "provider.vendorAnthropic"],
    ["gemini", "provider.vendorGemini"],
    ["deepseek", "provider.vendorDeepseek"],
    ["glm", "provider.vendorGlm"],
    ["kimi", "provider.vendorKimi"],
    ["qwen", "provider.vendorQwen"],
] as const satisfies readonly (readonly [string, ParseKeys])[];

/** The translation key naming the vendor with `brand`. */
export function brandLabel(brand: ModelBrand): ParseKeys | undefined {
    return VENDOR_LABELS.find(([vendor]) => vendorBrand(vendor) === brand)?.[1];
}
