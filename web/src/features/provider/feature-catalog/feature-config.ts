import type { JsonValue } from "@bufbuild/protobuf";

import type { EnumChoices, FeatureSpec } from "./feature-spec";
import {
    jsonAt,
    jsonBoolean,
    jsonNumber,
    jsonNumberOrZero,
    jsonNumbers,
    jsonObject,
} from "./json-fields";

interface CacheDefault {
    mode: number | undefined;
    ttl: number | undefined;
}

/**
 * The declaration of one mounted feature on a model, carrying the catalog
 * choices and bounds its controls need.
 */
export type FeatureConfig =
    | { kind: "flag" }
    | { kind: "bool"; defaultValue: boolean | undefined }
    | {
          kind: "enum" | "thinkingTypes" | "searchContext";
          choices: EnumChoices;
          allowed: number[];
          defaultValue: number | undefined;
      }
    | {
          kind: "limit";
          initial: number;
          max: number;
          defaultValue: number | undefined;
      }
    | {
          kind: "range";
          integer: boolean;
          step: number;
          initial: number;
          floor: number;
          ceiling: number;
          min: number;
          max: number;
          defaultValue: number | undefined;
      }
    | { kind: "stop"; cap: number; maxSequences: number }
    | { kind: "seed"; defaultValue: number | undefined }
    | {
          kind: "maxUses";
          limit: number | undefined;
          defaultValue: number | undefined;
      }
    | {
          kind: "cacheTtl" | "promptCache";
          modes: EnumChoices;
          choices: EnumChoices;
          allowed: number[];
          defaultValue: CacheDefault | undefined;
      };

/** The declaration a feature starts with when the user mounts it. */
export function mountConfig(spec: FeatureSpec): FeatureConfig {
    switch (spec.kind) {
        case "flag":
            return { kind: "flag" };
        case "bool":
        case "seed":
            return { kind: spec.kind, defaultValue: undefined };
        case "maxUses":
            return {
                kind: "maxUses",
                limit: undefined,
                defaultValue: undefined,
            };
        case "enum":
        case "thinkingTypes":
        case "searchContext":
            return {
                kind: spec.kind,
                choices: spec.choices,
                allowed: spec.choices.map(([value]) => value),
                defaultValue: undefined,
            };
        case "cacheTtl":
            return {
                kind: "cacheTtl",
                modes: [],
                choices: spec.choices,
                allowed: spec.choices.map(([value]) => value),
                defaultValue: undefined,
            };
        case "promptCache":
            return {
                kind: "promptCache",
                modes: spec.modes,
                choices: spec.choices,
                allowed: spec.choices.map(([value]) => value),
                defaultValue: undefined,
            };
        case "limit":
            return {
                kind: "limit",
                initial: spec.mountMax,
                max: spec.mountMax,
                defaultValue: undefined,
            };
        case "stop":
            return {
                kind: "stop",
                cap: spec.mountMax,
                maxSequences: spec.mountMax,
            };
        case "range":
            return {
                kind: "range",
                integer: spec.integer,
                step: spec.step,
                initial: spec.initial,
                floor: spec.min,
                ceiling: spec.max,
                min: spec.min,
                max: spec.max,
                defaultValue: undefined,
            };
    }
}

/**
 * Reads the declaration of feature `name` from the proto JSON of a features
 * message; `undefined` when the model leaves the feature unmounted.
 */
export function readFeatureConfig(
    spec: FeatureSpec,
    root: JsonValue,
    name: string,
): FeatureConfig | undefined {
    const field = (...path: string[]) => jsonAt(root, [name, ...path]);
    if (field() === undefined) {
        return undefined;
    }
    switch (spec.kind) {
        case "flag":
            return { kind: "flag" };
        case "bool":
            return {
                kind: "bool",
                defaultValue: jsonBoolean(field("defaultValue")),
            };
        case "seed":
            return {
                kind: "seed",
                defaultValue: jsonNumber(field("defaultValue")),
            };
        case "maxUses":
            return {
                kind: "maxUses",
                limit: jsonNumber(field("maxUsesLimit")),
                defaultValue: jsonNumber(field("defaultMaxUses")),
            };
        case "enum":
            return {
                kind: "enum",
                choices: spec.choices,
                allowed: jsonNumbers(field("values")),
                defaultValue: jsonNumber(field("defaultValue")),
            };
        case "thinkingTypes":
            return {
                kind: "thinkingTypes",
                choices: spec.choices,
                allowed: jsonNumbers(field("types")),
                defaultValue: jsonNumber(field("defaultType")),
            };
        case "searchContext":
            return {
                kind: "searchContext",
                choices: spec.choices,
                allowed: jsonNumbers(field("contextSizes")),
                defaultValue: jsonNumber(field("defaultContextSize")),
            };
        case "cacheTtl":
        case "promptCache": {
            const mode = jsonNumber(field("defaultValue", "mode"));
            const ttl = jsonNumber(field("defaultValue", "ttl"));
            return {
                kind: spec.kind,
                modes: spec.kind === "promptCache" ? spec.modes : [],
                choices: spec.choices,
                allowed: jsonNumbers(field("ttls")),
                defaultValue:
                    field("defaultValue") === undefined
                        ? undefined
                        : { mode, ttl },
            };
        }
        case "limit":
            return {
                kind: "limit",
                initial: spec.mountMax,
                max: jsonNumberOrZero(field("max")),
                defaultValue: jsonNumber(field("defaultValue")),
            };
        case "stop":
            return {
                kind: "stop",
                cap: spec.mountMax,
                maxSequences: jsonNumberOrZero(field("maxSequences")),
            };
        case "range":
            return {
                kind: "range",
                integer: spec.integer,
                step: spec.step,
                initial: spec.initial,
                floor: spec.min,
                ceiling: spec.max,
                min: jsonNumberOrZero(field("min")),
                max: jsonNumberOrZero(field("max")),
                defaultValue: jsonNumber(field("defaultValue")),
            };
    }
}

/** The proto JSON value that declares `config`. */
export function featureConfigJson(config: FeatureConfig): JsonValue {
    switch (config.kind) {
        case "flag":
            return true;
        case "bool":
        case "seed":
            return jsonObject({ defaultValue: config.defaultValue });
        case "maxUses":
            return jsonObject({
                maxUsesLimit: config.limit,
                defaultMaxUses: config.defaultValue,
            });
        case "enum":
            return jsonObject({
                values: config.allowed,
                defaultValue: config.defaultValue,
            });
        case "thinkingTypes":
            return jsonObject({
                types: config.allowed,
                defaultType: config.defaultValue,
            });
        case "searchContext":
            return jsonObject({
                contextSizes: config.allowed,
                defaultContextSize: config.defaultValue,
            });
        case "cacheTtl":
        case "promptCache":
            return jsonObject({
                ttls: config.allowed,
                defaultValue:
                    config.defaultValue === undefined
                        ? undefined
                        : jsonObject({
                              mode: config.defaultValue.mode,
                              ttl: config.defaultValue.ttl,
                          }),
            });
        case "limit":
            return jsonObject({
                max: config.max,
                defaultValue: config.defaultValue,
            });
        case "stop":
            return { maxSequences: config.maxSequences };
        case "range":
            return jsonObject({
                min: config.min,
                max: config.max,
                defaultValue: config.defaultValue,
            });
    }
}
