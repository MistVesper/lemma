import type { ParamDomain } from "@/gen/wire/ParamDomain";

import { formatContextWindow } from "./model-capabilities";

/** Count from which a bound takes its short form. */
const SHORT_FORM_START = 10_000;

/** The value domain of kind `Kind`. */
export type DomainOf<Kind extends ParamDomain["kind"]> = Extract<
    ParamDomain,
    { kind: Kind }
>;

/** A numeric domain with the bounds a model accepts. */
export type RangeDomain = DomainOf<"int_range" | "float_range">;

/** `bound` in full, or as a count such as `128K` from ten thousand on. */
export function formatBound(bound: number): string {
    return bound < SHORT_FORM_START
        ? String(bound)
        : formatContextWindow(bound);
}

/** The default value field of a domain, absent without a `value`. */
export function defaultOf<Value>(value: Value | undefined): {
    default_value?: Value;
} {
    return value === undefined ? {} : { default_value: value };
}
