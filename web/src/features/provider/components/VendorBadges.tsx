import type { ParseKeys } from "i18next";
import { useTranslation } from "react-i18next";

import { cn } from "@/ui";

const TAG_TONES: Readonly<Record<string, string>> = {
    openai: "border-vendor-openai/30 bg-vendor-openai/10 text-vendor-openai",
    deepseek:
        "border-vendor-deepseek/30 bg-vendor-deepseek/10 text-vendor-deepseek",
    glm: "border-vendor-glm/30 bg-vendor-glm/10 text-vendor-glm",
    kimi: "border-vendor-kimi/30 bg-vendor-kimi/10 text-vendor-kimi",
    qwen: "border-vendor-qwen/30 bg-vendor-qwen/10 text-vendor-qwen",
    generic: "border-warning/30 bg-warning/10 text-warning",
    legacy: "border-warning/30 bg-warning/10 text-warning",
};

const TAG_LABELS: Readonly<Record<string, ParseKeys>> = {
    openai: "provider.vendorOpenai",
    deepseek: "provider.vendorDeepseek",
    glm: "provider.vendorGlm",
    kimi: "provider.vendorKimi",
    qwen: "provider.vendorQwen",
    generic: "provider.vendorGeneric",
    legacy: "provider.vendorLegacy",
};

/**
 * Tinted badges naming the vendors that implement a parameter outside the API
 * format's baseline specification.
 */
export function VendorBadges({ vendors }: { vendors: readonly string[] }) {
    const { t } = useTranslation();
    return vendors.flatMap((vendor) => {
        const label = TAG_LABELS[vendor];
        const tone = TAG_TONES[vendor];
        if (label === undefined || tone === undefined) {
            return [];
        }
        return [
            <span
                key={vendor}
                className={cn(
                    "inline-flex h-4 shrink-0 items-center rounded-sm border px-1 text-caption leading-none font-medium",
                    tone,
                )}
            >
                {t(label)}
            </span>,
        ];
    });
}
