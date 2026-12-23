import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { CapabilityCatalogItem } from "@/gen/wire/CapabilityCatalogItem";
import type { Model } from "@/gen/wire/Model";
import type { ModelCapabilities } from "@/gen/wire/ModelCapabilities";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { ParamSpec } from "@/gen/wire/ParamSpec";
import en from "@/i18n/locales/en.json";

export type ModelFeatureKey = keyof typeof en.modelFeature;

export type CapabilityKey = ModelFeatureKey & keyof ModelCapabilities;

export const BOOL_CHOICES = [
    [true, "true"],
    [false, "false"],
] as const;

export interface FeatureSummaryMeta {
    key: ModelFeatureKey;
    wire: string;
    vendors: readonly string[];
}

export interface BasicCapabilityEntry extends FeatureSummaryMeta {
    key: CapabilityKey;
    enabled: boolean;
}

export type ExtendedFeatureEntry =
    | (FeatureSummaryMeta & {
          entryKind: "webCapability";
          key: CapabilityKey;
          mounted: boolean;
      })
    | (FeatureSummaryMeta & {
          entryKind: "param";
          catalog: ParamCatalogItem;
          spec: ParamSpec | undefined;
      });

/** Narrows a wire key to a localized `modelFeature` key. */
export function isModelFeatureKey(key: string): key is ModelFeatureKey {
    return Object.hasOwn(en.modelFeature, key);
}

/** Basic capability switch rows for `model` under `apiFormat`. */
export function basicCapabilityEntries(
    model: Model,
    apiFormat: ApiFormat,
    capabilityCatalog: readonly CapabilityCatalogItem[],
): BasicCapabilityEntry[] {
    return capabilityCatalog.flatMap(
        ({ apiFormat: format, surface, key, wire, vendors }) =>
            format === apiFormat &&
            surface === "capability" &&
            isCapabilityKey(model, key)
                ? [{ key, wire, vendors, enabled: model.capabilities[key] }]
                : [],
    );
}

/**
 * Optional web capability flags and request parameters for `model` under
 * `apiFormat`.
 */
export function extendedFeatureEntries(
    model: Model,
    apiFormat: ApiFormat,
    capabilityCatalog: readonly CapabilityCatalogItem[],
    paramCatalog: readonly ParamCatalogItem[],
): ExtendedFeatureEntry[] {
    const webCaps: ExtendedFeatureEntry[] = capabilityCatalog.flatMap(
        ({ apiFormat: format, surface, key, wire, vendors }) =>
            format === apiFormat &&
            surface === "web" &&
            isCapabilityKey(model, key)
                ? [
                      {
                          entryKind: "webCapability",
                          key,
                          wire,
                          vendors,
                          mounted: model.capabilities[key],
                      },
                  ]
                : [],
    );
    const byKey = new Map(model.params.map((spec) => [spec.key, spec]));
    const params: ExtendedFeatureEntry[] = paramCatalog.flatMap((item) => {
        const { key } = item.template;
        if (item.apiFormat !== apiFormat || !isModelFeatureKey(key)) {
            return [];
        }
        return [
            {
                entryKind: "param",
                key,
                wire: item.wire,
                vendors: item.vendors,
                catalog: item,
                spec: byKey.get(key),
            },
        ];
    });
    return [...webCaps, ...params];
}

/** Returns `model` with capability `key` set to `enabled`. */
export function withCapability(
    model: Model,
    key: CapabilityKey,
    enabled: boolean,
): Model {
    return {
        ...model,
        capabilities: { ...model.capabilities, [key]: enabled },
    };
}

/**
 * Returns `model` with parameter `key` set to `nextSpec` (or removed when
 * `undefined`), keeping `params` ordered by `paramCatalog`.
 */
export function withModelParam(
    model: Model,
    apiFormat: ApiFormat,
    paramCatalog: readonly ParamCatalogItem[],
    key: string,
    nextSpec: ParamSpec | undefined,
): Model {
    const order = new Map<string, number>();
    paramCatalog.forEach((item, index) => {
        if (item.apiFormat === apiFormat) {
            order.set(item.template.key, index);
        }
    });
    const filtered = model.params.filter((spec) => spec.key !== key);
    const next = nextSpec === undefined ? filtered : [...filtered, nextSpec];
    next.sort(
        (a, b) =>
            (order.get(a.key) ?? Number.MAX_SAFE_INTEGER) -
            (order.get(b.key) ?? Number.MAX_SAFE_INTEGER),
    );
    return { ...model, params: next };
}

/** Whether the catalog `key` names a localized capability of `model`. */
function isCapabilityKey(model: Model, key: string): key is CapabilityKey {
    return isModelFeatureKey(key) && Object.hasOwn(model.capabilities, key);
}
