import type { Model } from "@/gen/wire/Model";
import type { ModelBrand } from "@/ui/composites/ModelBrandIcon";

const VENDOR_BRANDS: Partial<Record<string, ModelBrand>> = {
    openai: "openai",
    anthropic: "claude",
    gemini: "gemini",
    google: "gemini",
    deepseek: "deepseek",
    glm: "zhipu",
    kimi: "kimi",
    qwen: "qwen",
};

const ID_BRANDS: readonly (readonly [RegExp, ModelBrand])[] = [
    [/claude/u, "claude"],
    [/gemini/u, "gemini"],
    [/deepseek/u, "deepseek"],
    [/glm|zhipu|z-ai/u, "zhipu"],
    [/kimi|moonshot/u, "kimi"],
    [/qwen/u, "qwen"],
    [/gpt|(?:^|\/)o\d|openai/u, "openai"],
];

const HOST_BRANDS: readonly (readonly [RegExp, ModelBrand])[] = [
    [/^api\.openai\.com$/u, "openai"],
    [/^api\.anthropic\.com$/u, "claude"],
    [/^generativelanguage\.googleapis\.com$/u, "gemini"],
    [/^api\.deepseek\.com$/u, "deepseek"],
    [/(?:^|\.)(?:bigmodel\.cn|z\.ai)$/u, "zhipu"],
    [/(?:^|\.)(?:moonshot\.cn|moonshot\.ai)$/u, "kimi"],
    [/^dashscope(?:-[a-z]+)?\.aliyuncs\.com$/u, "qwen"],
];

/** The brand mark of a catalog or declared `vendor`. */
export function vendorBrand(vendor: string): ModelBrand | undefined {
    return VENDOR_BRANDS[vendor];
}

/**
 * The brand mark of a model: its declared vendor, else a vendor its ID names,
 * else the vendor that serves the official API at `baseUrl`.
 */
export function modelBrand(
    { id, vendor }: Pick<Model, "id" | "vendor">,
    baseUrl: string,
): ModelBrand | undefined {
    return (
        vendorBrand(vendor) ??
        firstMatch(ID_BRANDS, id.toLowerCase()) ??
        firstMatch(HOST_BRANDS, hostOf(baseUrl))
    );
}

/**
 * The text whose first letter stands for a model without a brand: its display
 * name, or the last path segment of its ID while the name repeats the ID.
 */
export function brandFallback({
    id,
    name,
}: Pick<Model, "id" | "name">): string {
    const label = name.trim();
    return label === "" || label === id
        ? id.slice(id.lastIndexOf("/") + 1)
        : label;
}

function firstMatch(
    brands: readonly (readonly [RegExp, ModelBrand])[],
    text: string,
): ModelBrand | undefined {
    return brands.find(([pattern]) => pattern.test(text))?.[1];
}

function hostOf(baseUrl: string): string {
    return URL.canParse(baseUrl) ? new URL(baseUrl).hostname : "";
}
