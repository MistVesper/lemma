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
    [/glm|zhipu/u, "zhipu"],
    [/kimi|moonshot/u, "kimi"],
    [/qwen/u, "qwen"],
    [/gpt|^o\d|openai/u, "openai"],
];

/** The brand mark of a model: its declared vendor, else a vendor its id names. */
export function modelBrand(
    model: Pick<Model, "id" | "vendor">,
): ModelBrand | undefined {
    const id = model.id.toLowerCase();
    return (
        VENDOR_BRANDS[model.vendor] ??
        ID_BRANDS.find(([pattern]) => pattern.test(id))?.[1]
    );
}
