import type { ParseKeys, TFunction } from "i18next";

import en from "./locales/en.json";

/** Wire key of a capability or parameter with localized copy. */
export type ModelFeatureKey = Exclude<keyof typeof en.modelFeature, "option">;

type OptionLabelKey = Extract<
    ParseKeys,
    `modelFeature.option.${string}` | `modelFeature.${string}.option.${string}`
>;

/** Narrows a wire key to a localized `modelFeature` key. */
export function isModelFeatureKey(key: string): key is ModelFeatureKey {
    return key !== "option" && Object.hasOwn(en.modelFeature, key);
}

/**
 * The localized name of value `wire` of parameter `paramKey`, whose own label
 * precedes the one shared by all parameters, or `wire` itself without either.
 */
export function wireOptionLabel(
    t: TFunction,
    paramKey: string,
    wire: string,
): string {
    const option = wire.toLowerCase();
    const key = [
        `modelFeature.${paramKey}.option.${option}`,
        `modelFeature.option.${option}`,
    ].find(isOptionLabelKey);
    return key === undefined ? wire : t(key);
}

function isOptionLabelKey(key: string): key is OptionLabelKey {
    return OPTION_LABEL_KEYS.has(key);
}

const OPTION_LABEL_KEYS: ReadonlySet<string> = new Set([
    ...Object.keys(en.modelFeature.option).map(
        (option) => `modelFeature.option.${option}`,
    ),
    ...Object.entries(en.modelFeature).flatMap(([paramKey, copy]) =>
        "option" in copy && paramKey !== "option"
            ? Object.keys(copy.option).map(
                  (option) => `modelFeature.${paramKey}.option.${option}`,
              )
            : [],
    ),
]);
