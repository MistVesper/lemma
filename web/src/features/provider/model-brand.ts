import type { ResolvedVendor } from "@/gen/surface/ResolvedVendor";
import type { KnownVendor } from "@/gen/wire/KnownVendor";
import type { Model } from "@/gen/wire/Model";
import { resolveModelVendor } from "@/surface/surface";

/** The vendor of `model` at the endpoint `baseUrl`. */
export function modelVendor(
    { id, vendor }: Pick<Model, "id" | "vendor">,
    baseUrl: string,
): ResolvedVendor | undefined {
    return resolveModelVendor(vendor, id, baseUrl) ?? undefined;
}

/** The brand mark of `vendor`, which only a known vendor has. */
export function vendorBrand(
    vendor: ResolvedVendor | undefined,
): KnownVendor | undefined {
    return vendor?.case === "known" ? vendor.value : undefined;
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
