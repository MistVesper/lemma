/** Where a mounted model feature surfaces in a session. */
export type FeatureSurface = "capability" | "web" | "pill" | "params";

/** Badge marking a feature that only some vendors of an API format implement. */
export type VendorTag =
    | "openai"
    | "deepseek"
    | "glm"
    | "kimi"
    | "qwen"
    | "generic"
    | "legacy";

/** Proto enum values of a feature paired with the strings the daemon sends. */
export type EnumChoices = readonly (readonly [value: number, wire: string])[];

interface SpecBase {
    surface: FeatureSurface;
    wire: string;
    vendors?: readonly VendorTag[];
}

/** How one wire-field feature is declared on a model and sent per turn. */
export type FeatureSpec =
    | (SpecBase & { kind: "flag" | "bool" | "seed" | "maxUses" })
    | (SpecBase & {
          kind: "enum" | "thinkingTypes" | "searchContext" | "cacheTtl";
          choices: EnumChoices;
      })
    | (SpecBase & { kind: "limit" | "stop"; mountMax: number })
    | (SpecBase & {
          kind: "range";
          integer: boolean;
          min: number;
          max: number;
          step: number;
          initial: number;
      })
    | (SpecBase & {
          kind: "promptCache";
          modes: EnumChoices;
          choices: EnumChoices;
      });

/** One spec per field of a format's features message, in proto field order. */
export type FeatureSpecs<Features> = Record<
    Exclude<keyof Features, "$typeName" | "$unknown">,
    FeatureSpec
>;

/** The proto values and wire strings of an enum, keyed by proto value. */
export function enumChoices(wire: Record<number, string>): EnumChoices {
    return Object.entries(wire).map(([value, name]) => [Number(value), name]);
}
