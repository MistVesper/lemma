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
import type { ModelBrand } from "@/ui/composites/ModelBrandIcon";

import { vendorBrand } from "./model-brand";

/** What the editor shows of any capability or parameter. */
export interface FeatureMeta {
    key: ModelFeatureKey;
    wire: string;
    vendors: readonly string[];
}

interface CapabilityEntry extends FeatureMeta {
    enabled: boolean;
}

/**
 * One row of the parameter list: a request `param`, mounted while it has a
 * `spec`, or a request `flag` that is on or off.
 */
export type ParameterEntry =
    | (FeatureMeta & { entryKind: "flag"; mounted: boolean })
    | (FeatureMeta & {
          entryKind: "param";
          catalog: ParamCatalogItem;
          spec: ParamSpec | undefined;
      });

/** Where the library lists a parameter for a model of one vendor. */
export type ParameterScope =
    | "modelVendor"
    | "standard"
    | "generic"
    | "otherVendors"
    | "legacy";

const SCOPE_ORDER: readonly ParameterScope[] = [
    "modelVendor",
    "standard",
    "generic",
    "otherVendors",
    "legacy",
];

/** Capabilities of the model itself; every other one only shapes requests. */
const MODEL_CAPABILITIES: ReadonlySet<string> = new Set([
    "tools",
    "image_input",
    "audio_input",
    "file_input",
    "video_input",
]);

/** Tool calling and input switches of `model` under `apiFormat`. */
export function capabilityEntries(
    model: Model,
    apiFormat: ApiFormat,
    capabilityCatalog: readonly CapabilityCatalogItem[],
): CapabilityEntry[] {
    return capabilityCatalog.flatMap(
        ({ apiFormat: format, key, wire, vendors }) =>
            format === apiFormat &&
            MODEL_CAPABILITIES.has(key) &&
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
 * Request parameters of `apiFormat`, then the capabilities that
 * `capabilityEntries` leaves out.
 */
export function parameterEntries(
    model: Model,
    apiFormat: ApiFormat,
    capabilityCatalog: readonly CapabilityCatalogItem[],
    paramCatalog: readonly ParamCatalogItem[],
): ParameterEntry[] {
    const byKey = new Map(model.params.map((spec) => [spec.key, spec]));
    const params = paramCatalog.flatMap((item): ParameterEntry[] => {
        const { key } = item.template;
        return item.apiFormat === apiFormat && isModelFeatureKey(key)
            ? [
                  {
                      entryKind: "param",
                      key,
                      wire: item.wire,
                      vendors: item.vendors,
                      catalog: item,
                      spec: byKey.get(key),
                  },
              ]
            : [];
    });
    const flags = capabilityCatalog.flatMap(
        ({ apiFormat: format, key, wire, vendors }): ParameterEntry[] =>
            format === apiFormat &&
            !MODEL_CAPABILITIES.has(key) &&
            isModelFeatureKey(key)
                ? [
                      {
                          entryKind: "flag",
                          key,
                          wire,
                          vendors,
                          mounted: capabilityEnabled(model.capabilities, key),
                      },
                  ]
                : [],
    );
    return [...params, ...flags];
}

/** Whether the model sends the parameter or flag of `entry`. */
export function isMounted(entry: ParameterEntry): boolean {
    switch (entry.entryKind) {
        case "flag":
            return entry.mounted;
        case "param":
            return entry.spec !== undefined;
    }
}

/**
 * `entries` by scope for a model of vendor `brand`, without empty scopes; the
 * vendor's own extensions come first.
 */
export function groupByScope(
    entries: readonly ParameterEntry[],
    brand: ModelBrand | undefined,
): { scope: ParameterScope; entries: ParameterEntry[] }[] {
    return SCOPE_ORDER.map((scope) => ({
        scope,
        entries: entries.filter(
            ({ vendors }) => scopeOf(vendors, brand) === scope,
        ),
    })).filter((group) => group.entries.length > 0);
}

function scopeOf(
    vendors: readonly string[],
    brand: ModelBrand | undefined,
): ParameterScope {
    if (vendors.length === 0) {
        return "standard";
    }
    if (vendors.includes("generic")) {
        return "generic";
    }
    if (vendors.includes("legacy")) {
        return "legacy";
    }
    return brand !== undefined &&
        vendors.some((vendor) => vendorBrand(vendor) === brand)
        ? "modelVendor"
        : "otherVendors";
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
