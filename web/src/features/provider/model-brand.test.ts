import { expect, it } from "vitest";

import { brandFallback, modelVendor, vendorBrand } from "./model-brand";

const OPENAI_URL = "https://api.openai.com/v1";

it.each([
    [{ id: "x", vendor: "google" }, OPENAI_URL, "gemini"],
    [{ id: "claude-opus-5", vendor: "" }, OPENAI_URL, "openai"],
    [{ id: "z-ai/glm-5", vendor: "" }, "https://proxy.dev", "glm"],
    [{ id: "qwen3-max", vendor: "" }, "https://proxy.dev", "qwen"],
])("draws the mark of the vendor of %o at %s", (model, baseUrl, brand) => {
    expect(vendorBrand(modelVendor(model, baseUrl))).toBe(brand);
});

it("keeps a declared vendor without a mark", () => {
    const vendor = modelVendor({ id: "gpt-5", vendor: "acme" }, OPENAI_URL);

    expect(vendor).toEqual({ case: "custom", value: "acme" });
    expect(vendorBrand(vendor)).toBeUndefined();
});

it("leaves an unknown model without a vendor", () => {
    const vendor = modelVendor(
        { id: "mistral-large", vendor: "" },
        "https://proxy.dev",
    );

    expect(vendor).toBeUndefined();
    expect(vendorBrand(vendor)).toBeUndefined();
});

it("takes the fallback letter from the name, else the last segment of the ID", () => {
    expect(brandFallback({ id: "org/llama-4", name: "Meta Llama" })).toBe(
        "Meta Llama",
    );
    expect(brandFallback({ id: "org/llama-4", name: "org/llama-4" })).toBe(
        "llama-4",
    );
    expect(brandFallback({ id: "llama-4", name: " " })).toBe("llama-4");
});
