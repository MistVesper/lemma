import type { ResolvedVendor } from "@/gen/surface/ResolvedVendor";
import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { CapabilityCatalogItem } from "@/gen/wire/CapabilityCatalogItem";
import type { ExtensionScope } from "@/gen/wire/ExtensionScope";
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

/** What the editor shows of any capability or parameter. */
export interface FeatureMeta {
    key: ModelFeatureKey;
    wire: string;
    scope: ExtensionScope;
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
type LibraryScope =
    | "modelVendor"
    | "standard"
    | "generic"
    | "otherVendors"
    | "legacy";

/** The scopes of each library zone; models accept those of the first one. */
const LIBRARY_ZONES: readonly (readonly LibraryScope[])[] = [
    ["modelVendor", "standard", "generic"],
    ["otherVendors", "legacy"],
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
        ({ apiFormat: format, key, wire, scope }) =>
            format === apiFormat &&
            MODEL_CAPABILITIES.has(key) &&
            isModelFeatureKey(key)
                ? [
                      {
                          key,
                          wire,
                          scope,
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
                      scope: item.scope,
                      catalog: item,
                      spec: byKey.get(key),
                  },
              ]
            : [];
    });
    const flags = capabilityCatalog.flatMap(
        ({ apiFormat: format, key, wire, scope }): ParameterEntry[] =>
            format === apiFormat &&
            !MODEL_CAPABILITIES.has(key) &&
            isModelFeatureKey(key)
                ? [
                      {
                          entryKind: "flag",
                          key,
                          wire,
                          scope,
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
 * `entries` in library order for a model of `vendor`, split into zones without
 * the empty ones; the vendor's own extensions come first.
 */
export function libraryZones(
    entries: readonly ParameterEntry[],
    vendor: ResolvedVendor | undefined,
): ParameterEntry[][] {
    return LIBRARY_ZONES.map((scopes) =>
        scopes.flatMap((listed) =>
            entries.filter(
                ({ scope }) => libraryScope(scope, vendor) === listed,
            ),
        ),
    ).filter((zone) => zone.length > 0);
}

function libraryScope(
    scope: ExtensionScope,
    vendor: ResolvedVendor | undefined,
): LibraryScope {
    switch (scope.case) {
        case "standard":
        case "generic":
        case "legacy":
            return scope.case;
        case "vendors":
            return vendor?.case === "known" &&
                scope.value.includes(vendor.value)
                ? "modelVendor"
                : "otherVendors";
    }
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
