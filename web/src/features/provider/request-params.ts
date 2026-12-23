import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { ParamSpec } from "@/gen/wire/ParamSpec";
import type { ParamSurface } from "@/gen/wire/ParamSurface";
import type { ParamValue } from "@/gen/wire/ParamValue";
import type { TurnParams } from "@/gen/wire/TurnParams";
import type { WebSearchMode } from "@/gen/wire/WebSearchMode";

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
    const catalogByKey = new Map<string, ParamCatalogItem>();
    for (const item of paramCatalog) {
        if (item.apiFormat === apiFormat) {
            catalogByKey.set(item.template.key, item);
        }
    }
    return model.params.flatMap((spec) => {
        if (!isModelFeatureKey(spec.key)) {
            return [];
        }
        const cat = catalogByKey.get(spec.key);
        const meta: RequestParamMeta = {
            surface: cat?.surface ?? "params",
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
 * parameters are included only when `webSearchMode` is `builtin`.
 */
export function buildRequestParams(
    params: readonly RequestParam[],
    webSearchMode: WebSearchMode,
): TurnParams {
    const builtin = webSearchMode === "builtin";
    const values: Record<string, ParamValue> = {};
    for (const param of params) {
        if (!param.state.on || (param.meta.surface === "web" && !builtin)) {
            continue;
        }
        values[param.name] = toParamValue(param.state);
    }
    return { case: "explicit", value: values };
}

function buildVariant(
    spec: ParamSpec,
    catalogStep: number | undefined,
    stored: ParamState | undefined,
): RequestParamVariant | undefined {
    const { domain } = spec;
    switch (domain.kind) {
        case "bool": {
            const def = domain.default_value;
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
        case "enum": {
            const { values, default_value: def } = domain;
            const [first] = values;
            if (first === undefined) {
                return undefined;
            }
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
        case "int_range": {
            const { min, max, default_value: def } = domain;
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
        case "float_range": {
            const { min, max, default_value: def } = domain;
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
        case "string_list": {
            const maxItems = domain.max_items;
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
    }
}

function toParamValue(state: ParamState): ParamValue {
    switch (state.kind) {
        case "bool":
            return { case: "bool", value: state.value };
        case "choice":
            return { case: "str", value: state.value };
        case "int":
            return { case: "int", value: Math.round(state.value) };
        case "float":
            return { case: "float", value: state.value };
        case "list":
            return { case: "strings", value: state.value };
    }
}

function keepChoice(
    value: string | undefined,
    allowed: readonly string[],
): string | undefined {
    return value !== undefined && allowed.includes(value) ? value : undefined;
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
