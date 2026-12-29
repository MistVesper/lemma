import en from "./locales/en.json";

export type ModelFeatureKey = keyof typeof en.modelFeature;

export const BOOL_CHOICES = [
    [true, "true"],
    [false, "false"],
] as const;

/** Narrows a wire key to a localized `modelFeature` key. */
export function isModelFeatureKey(key: string): key is ModelFeatureKey {
    return Object.hasOwn(en.modelFeature, key);
}
