import { clone, create } from "@bufbuild/protobuf";
import type { DescField } from "@bufbuild/protobuf";
import { reflect } from "@bufbuild/protobuf/reflect";

import {
    ModelCapabilitiesSchema,
    ModelSchema,
    ParamSpecSchema,
    ParamSurface,
} from "@/gen/lemma/v1/provider_pb";
import type {
    ApiFormat,
    CapabilityCatalogItem,
    Model,
    ParamCatalogItem,
    ParamSpec,
} from "@/gen/lemma/v1/provider_pb";
import en from "@/i18n/locales/en.json";

import { knownApiFormat } from "./api-format";

export type ModelFeatureKey = keyof typeof en.modelFeature;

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
    enabled: boolean;
}

export type ExtendedFeatureEntry =
    | (FeatureSummaryMeta & { entryKind: "webCapability"; mounted: boolean })
    | (FeatureSummaryMeta & {
          entryKind: "param";
          catalog: ParamCatalogItem;
          spec: ParamSpec | undefined;
      });

/** Narrows a wire key to a localized `modelFeature` key. */
export function isModelFeatureKey(key: string): key is ModelFeatureKey {
    return Object.hasOwn(en.modelFeature, key);
}

/** The `ModelCapabilities` field whose proto name is the catalog `key`. */
function capabilityField(key: string): DescField | undefined {
    return ModelCapabilitiesSchema.fields.find((field) => field.name === key);
}

function capabilityEnabled(model: Model, field: DescField): boolean {
    return (
        model.capabilities !== undefined &&
        reflect(ModelCapabilitiesSchema, model.capabilities).get(field) === true
    );
}

/** Basic capability switch rows for `model` under `apiFormat`. */
export function basicCapabilityEntries(
    model: Model,
    apiFormat: ApiFormat,
    capabilityCatalog: readonly CapabilityCatalogItem[],
): BasicCapabilityEntry[] {
    const format = knownApiFormat(apiFormat);
    return capabilityCatalog.flatMap((item) => {
        if (
            item.apiFormat !== format ||
            item.surface !== ParamSurface.CAPABILITY ||
            !isModelFeatureKey(item.key)
        ) {
            return [];
        }
        const field = capabilityField(item.key);
        if (field === undefined) {
            return [];
        }
        return [
            {
                key: item.key,
                wire: item.wire,
                vendors: item.vendors,
                enabled: capabilityEnabled(model, field),
            },
        ];
    });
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
    const format = knownApiFormat(apiFormat);
    const webCaps: ExtendedFeatureEntry[] = capabilityCatalog.flatMap(
        (item) => {
            if (
                item.apiFormat !== format ||
                item.surface !== ParamSurface.WEB ||
                !isModelFeatureKey(item.key)
            ) {
                return [];
            }
            const field = capabilityField(item.key);
            if (field === undefined) {
                return [];
            }
            return [
                {
                    entryKind: "webCapability",
                    key: item.key,
                    wire: item.wire,
                    vendors: item.vendors,
                    mounted: capabilityEnabled(model, field),
                },
            ];
        },
    );
    const byKey = new Map(model.params.map((spec) => [spec.key, spec]));
    const params: ExtendedFeatureEntry[] = paramCatalog.flatMap((item) => {
        const key = item.template?.key;
        if (
            item.apiFormat !== format ||
            key === undefined ||
            !isModelFeatureKey(key)
        ) {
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
    key: string,
    enabled: boolean,
): Model {
    const field = capabilityField(key);
    if (field === undefined) {
        return model;
    }
    const base =
        model.capabilities === undefined
            ? create(ModelCapabilitiesSchema)
            : clone(ModelCapabilitiesSchema, model.capabilities);
    reflect(ModelCapabilitiesSchema, base).set(field, enabled);
    return create(ModelSchema, { ...model, capabilities: base });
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
    const format = knownApiFormat(apiFormat);
    const order = new Map<string, number>();
    paramCatalog.forEach((item, index) => {
        if (item.apiFormat === format && item.template !== undefined) {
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
    return create(ModelSchema, { ...model, params: next });
}

/**
 * Clones the catalog template of an unmounted parameter for mounting on a
 * model.
 */
export function mountTemplateParam(item: ParamCatalogItem): ParamSpec {
    return item.template === undefined
        ? create(ParamSpecSchema)
        : clone(ParamSpecSchema, item.template);
}
