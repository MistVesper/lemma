import type { ParseKeys } from "i18next";

import type { KnownVendor } from "@/gen/wire/KnownVendor";

/** Vendors a model can declare, in the order clients list them. */
export const KNOWN_VENDORS: readonly KnownVendor[] = [
    "openai",
    "anthropic",
    "gemini",
    "deepseek",
    "glm",
    "kimi",
    "qwen",
];

/** The translation key naming each vendor. */
export const VENDOR_LABELS = {
    openai: "provider.vendorOpenai",
    anthropic: "provider.vendorAnthropic",
    gemini: "provider.vendorGemini",
    deepseek: "provider.vendorDeepseek",
    glm: "provider.vendorGlm",
    kimi: "provider.vendorKimi",
    qwen: "provider.vendorQwen",
} as const satisfies Record<KnownVendor, ParseKeys>;
