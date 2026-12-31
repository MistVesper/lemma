import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { CapabilityCatalogItem } from "@/gen/wire/CapabilityCatalogItem";
import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { ParamSpec } from "@/gen/wire/ParamSpec";
import { isModelFeatureKey } from "@/i18n/model-feature-keys";
import type { ModelFeatureKey } from "@/i18n/model-feature-keys";
import {
    capabilityEnabled,
    withCapability as setCapability,
    withModelParam as setModelParam,
} from "@/surface/surface";

export interface FeatureSummaryMeta {
    key: ModelFeatureKey;
    wire: string;
    vendors: readonly string[];
}

interface BasicCapabilityEntry extends FeatureSummaryMeta {
    enabled: boolean;
}

export type ExtendedFeatureEntry =
    | (FeatureSummaryMeta & { entryKind: "webCapability"; mounted: boolean })
    | (FeatureSummaryMeta & {
          entryKind: "param";
          catalog: ParamCatalogItem;
          spec: ParamSpec | undefined;
      });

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
            isModelFeatureKey(key)
                ? [
                      {
                          key,
                          wire,
                          vendors,
                          enabled: capabilityEnabled(model.capabilities, key),
                      },
                  ]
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
            format === apiFormat && surface === "web" && isModelFeatureKey(key)
                ? [
                      {
                          entryKind: "webCapability",
                          key,
                          wire,
                          vendors,
                          mounted: capabilityEnabled(model.capabilities, key),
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

/**
 * Returns `model` with capability `key` set to `enabled`, keeping
 * `capabilities` in catalog order for `apiFormat`.
 */
export function withCapability(
    model: Model,
    apiFormat: ApiFormat,
    key: string,
    enabled: boolean,
): Model {
    return {
        ...model,
        capabilities: setCapability(
            apiFormat,
            model.capabilities,
            key,
            enabled,
        ),
    };
}

/**
 * Returns `model` with parameter `key` set to `nextSpec` (or removed when
 * `undefined`), keeping `params` in catalog order for `apiFormat`.
 */
export function withModelParam(
    model: Model,
    apiFormat: ApiFormat,
    key: string,
    nextSpec: ParamSpec | undefined,
): Model {
    return {
        ...model,
        params: setModelParam(apiFormat, model.params, key, nextSpec),
    };
}
