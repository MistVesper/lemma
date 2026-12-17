import { create } from "@bufbuild/protobuf";

import {
    ParamValueSchema,
    RequestParamsSchema,
    StringListSchema,
    WebSearchMode,
} from "@/gen/lemma/v1/agent_pb";
import type { ParamValue, RequestParams } from "@/gen/lemma/v1/agent_pb";
import { ParamSurface } from "@/gen/lemma/v1/provider_pb";
import type {
    ApiFormat,
    Model,
    ParamCatalogItem,
    ParamSpec,
} from "@/gen/lemma/v1/provider_pb";

import { knownApiFormat } from "./api-format";
import { isModelFeatureKey } from "./model-features";
import type { ModelFeatureKey } from "./model-features";

/** A session's switch and value for one per-turn request parameter. */
export type ParamState =
    | { kind: "bool"; on: boolean; value: boolean }
    | { kind: "choice"; on: boolean; value: string }
    | { kind: "int"; on: boolean; value: number }
    | { kind: "float"; on: boolean; value: number }
    | { kind: "list"; on: boolean; value: string[] };

export interface RequestParamMeta {
    surface: ParamSurface;
    wire: string;
    group: string;
}

type RequestParamVariant =
    | {
          kind: "bool";
          defaultValue: boolean | undefined;
          state: Extract<ParamState, { kind: "bool" }>;
      }
    | {
          kind: "choice";
          values: readonly string[];
          defaultValue: string | undefined;
          state: Extract<ParamState, { kind: "choice" }>;
      }
    | {
          kind: "int";
          min: number | undefined;
          max: number | undefined;
          step: number;
          defaultValue: number | undefined;
          state: Extract<ParamState, { kind: "int" }>;
      }
    | {
          kind: "float";
          min: number;
          max: number;
          step: number;
          defaultValue: number | undefined;
          state: Extract<ParamState, { kind: "float" }>;
      }
    | {
          kind: "list";
          maxItems: number;
          state: Extract<ParamState, { kind: "list" }>;
      };

/** A mounted per-turn parameter paired with its session state. */
export type RequestParam = {
    name: ModelFeatureKey;
    meta: RequestParamMeta;
} & RequestParamVariant;

/**
 * Resolves the mounted per-turn parameters of `model`, fitting `stored` session
 * overrides to the model's declared domain bounds or falling back to defaults.
 */
export function requestParams(
    model: Pick<Model, "params">,
    apiFormat: ApiFormat,
    paramCatalog: readonly ParamCatalogItem[],
    stored: Readonly<Record<string, ParamState>>,
): RequestParam[] {
    const format = knownApiFormat(apiFormat);
    const catalogByKey = new Map<string, ParamCatalogItem>();
    for (const item of paramCatalog) {
        if (item.apiFormat === format && item.template !== undefined) {
            catalogByKey.set(item.template.key, item);
        }
    }
    return model.params.flatMap((spec) => {
        if (!isModelFeatureKey(spec.key)) {
            return [];
        }
        const cat = catalogByKey.get(spec.key);
        const meta: RequestParamMeta = {
            surface: cat?.surface ?? ParamSurface.PARAMS,
            wire: cat?.wire ?? spec.key,
            group: cat?.group ?? "",
        };
        const variant = buildVariant(spec, cat?.step, stored[spec.key]);
        return variant === undefined
            ? []
            : [{ name: spec.key, meta, ...variant }];
    });
}

/**
 * Encodes switched-on parameters into `SendInputRequest.params`; web-surface
 * parameters are included only when `webSearchMode` is `BUILTIN`.
 */
export function buildRequestParams(
    params: readonly RequestParam[],
    webSearchMode: WebSearchMode,
): RequestParams {
    const builtin = webSearchMode === WebSearchMode.BUILTIN;
    const values: Record<string, ParamValue> = {};
    for (const param of params) {
        if (
            !param.state.on ||
            (param.meta.surface === ParamSurface.WEB && !builtin)
        ) {
            continue;
        }
        values[param.name] = toParamValue(param.state);
    }
    return create(RequestParamsSchema, { values });
}

function buildVariant(
    spec: ParamSpec,
    catalogStep: number | undefined,
    stored: ParamState | undefined,
): RequestParamVariant | undefined {
    switch (spec.domain.case) {
        case "flag": {
            const def = spec.domain.value.defaultValue;
            return {
                kind: "bool",
                defaultValue: def,
                state: {
                    kind: "bool",
                    on: stored?.on ?? def !== undefined,
                    value:
                        stored?.kind === "bool" ? stored.value : (def ?? true),
                },
            };
        }
        case "choice": {
            const values = spec.domain.value.values;
            const [first] = values;
            if (first === undefined) {
                return undefined;
            }
            const def = spec.domain.value.defaultValue;
            const candidate =
                stored?.kind === "choice" ? stored.value : undefined;
            const chosen =
                keepChoice(candidate, values) ??
                keepChoice(def, values) ??
                first;
            return {
                kind: "choice",
                values,
                defaultValue: def,
                state: {
                    kind: "choice",
                    on: stored?.on ?? def !== undefined,
                    value: chosen,
                },
            };
        }
        case "intRange": {
            const min = toOptNumber(spec.domain.value.min);
            const max = toOptNumber(spec.domain.value.max);
            const def = toOptNumber(spec.domain.value.defaultValue);
            const raw = stored?.kind === "int" ? stored.value : def;
            return {
                kind: "int",
                min,
                max,
                step: catalogStep ?? 1,
                defaultValue: def,
                state: {
                    kind: "int",
                    on: stored?.on ?? def !== undefined,
                    value: fitInt(raw, min, max),
                },
            };
        }
        case "floatRange": {
            const { min, max, defaultValue: def } = spec.domain.value;
            const raw = stored?.kind === "float" ? stored.value : def;
            return {
                kind: "float",
                min,
                max,
                step: catalogStep ?? 0.1,
                defaultValue: def,
                state: {
                    kind: "float",
                    on: stored?.on ?? def !== undefined,
                    value: clamp(raw ?? min, min, max),
                },
            };
        }
        case "stringList": {
            const maxItems =
                spec.domain.value.maxItems > 0 ? spec.domain.value.maxItems : 4;
            return {
                kind: "list",
                maxItems,
                state: {
                    kind: "list",
                    on: stored?.on ?? false,
                    value:
                        stored?.kind === "list"
                            ? stored.value.slice(0, maxItems)
                            : [],
                },
            };
        }
        case undefined:
            return undefined;
    }
}

function toParamValue(state: ParamState): ParamValue {
    switch (state.kind) {
        case "bool":
            return create(ParamValueSchema, {
                kind: { case: "flag", value: state.value },
            });
        case "choice":
            return create(ParamValueSchema, {
                kind: { case: "strVal", value: state.value },
            });
        case "int":
            return create(ParamValueSchema, {
                kind: {
                    case: "intVal",
                    value: BigInt(Math.round(state.value)),
                },
            });
        case "float":
            return create(ParamValueSchema, {
                kind: { case: "floatVal", value: state.value },
            });
        case "list":
            return create(ParamValueSchema, {
                kind: {
                    case: "listVal",
                    value: create(StringListSchema, { items: state.value }),
                },
            });
    }
}

function keepChoice(
    value: string | undefined,
    allowed: readonly string[],
): string | undefined {
    return value !== undefined && allowed.includes(value) ? value : undefined;
}

function toOptNumber(value: bigint | undefined): number | undefined {
    return value === undefined ? undefined : Number(value);
}

function fitInt(
    value: number | undefined,
    min: number | undefined,
    max: number | undefined,
): number {
    const fallback = min ?? 0;
    const raw = Math.round(
        value ??
            (max === undefined
                ? fallback
                : Math.min(Math.max(1, fallback), max)),
    );
    return clamp(raw, min ?? -Infinity, max ?? Infinity);
}

function clamp(value: number, min: number, max: number): number {
    return Math.min(Math.max(value, min), max);
}
