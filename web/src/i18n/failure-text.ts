import type { TFunction } from "i18next";

import {
    DataLoss_Reason,
    FailedPrecondition_Reason,
    FieldViolation_Field,
    FieldViolation_Rule,
    Internal_Reason,
    InvalidArgument_Reason,
    NotFound_Resource,
    PermissionDenied_Reason,
    ResourceExhausted_Reason,
    Unauthenticated_Reason,
    Unavailable_Reason,
} from "@/gen/lemma/v1/errors_pb";
import type { Failure, FieldViolation } from "@/gen/lemma/v1/errors_pb";

import en from "./locales/en.json";

type LeafKeys<T, Prefix extends string> = {
    [K in keyof T & string]: T[K] extends string
        ? `${Prefix}${K}`
        : LeafKeys<T[K], `${Prefix}${K}.`>;
}[keyof T & string];

type FailureKey = LeafKeys<typeof en.failure, "failure.">;

type RuleKey = Extract<FailureKey, `failure.rule.${string}`>;

type FieldKey = Extract<FailureKey, `failure.field.${string}`>;

type EnumNames = Readonly<Record<number, string | undefined>>;

const GENERAL_KEY = "failure.internal.general";

const FAILURE_TEXTS: Record<string, Record<string, string>> = en.failure;

const TEXT_KEYS: ReadonlySet<string> = new Set(
    Object.entries(FAILURE_TEXTS).flatMap(([group, texts]) =>
        Object.keys(texts).map((name) => `failure.${group}.${name}`),
    ),
);

const RULE_KEYS: ReadonlySet<string> = new Set(
    Object.keys(en.failure.rule).map((name) => `failure.rule.${name}`),
);

const FIELD_KEYS: ReadonlySet<string> = new Set(
    Object.keys(en.failure.field).map((name) => `failure.field.${name}`),
);

/**
 * Localized text of `failure`: one line per field violation, or the text of its
 * kind and reason; an absent failure reads as the general internal text.
 */
export function failureText(
    failure: Failure | undefined,
    t: TFunction,
): string {
    const lines = fieldViolations(failure).map((violation) =>
        violationText(violation, t),
    );
    return lines.length === 0 ? t(kindTextKey(failure)) : lines.join("\n");
}

/** Localized lines of the violations of `failure` that name `field`. */
export function fieldViolationTexts(
    failure: Failure,
    field: FieldViolation_Field,
    t: TFunction,
): string[] {
    return fieldViolations(failure)
        .filter((violation) => violation.field === field)
        .map((violation) => violationText(violation, t));
}

/**
 * Localized lines a surface shows beside the controls it draws: one line per
 * violation that `drawn` marks as belonging to no control on screen, or the
 * text of a failure without violations.
 */
export function surfaceFailureTexts(
    failure: Failure,
    drawn: (violation: FieldViolation) => boolean,
    t: TFunction,
): string[] {
    const violations = fieldViolations(failure);
    const unbound = violations.filter((violation) => !drawn(violation));
    if (unbound.length > 0) {
        return unbound.map((violation) => violationText(violation, t));
    }
    return violations.length > 0 ? [] : [failureText(failure, t)];
}

/**
 * Localized lines a form shows beside its inputs: one line per violation that
 * names none of `fields`, the inputs the form shows on screen, or the text of a
 * failure that names no field.
 */
export function formFailureTexts(
    failure: Failure,
    fields: readonly FieldViolation_Field[],
    t: TFunction,
): string[] {
    return surfaceFailureTexts(
        failure,
        (violation) => fields.includes(violation.field),
        t,
    );
}

/**
 * Localized lines of the violations of `failure` that name model row
 * `modelIndex`.
 */
export function modelRowViolationTexts(
    failure: Failure,
    modelIndex: number,
    t: TFunction,
): string[] {
    return fieldViolations(failure)
        .filter((violation) => violation.modelIndex === modelIndex)
        .map((violation) => violationText(violation, t));
}

function fieldViolations(
    failure: Failure | undefined,
): readonly FieldViolation[] {
    const kind = failure?.kind;
    return kind?.case === "invalidArgument" &&
        kind.value.reason === InvalidArgument_Reason.FIELD
        ? kind.value.fields
        : [];
}

function kindTextKey(failure: Failure | undefined): FailureKey {
    const kind = failure?.kind;
    if (kind === undefined) {
        return GENERAL_KEY;
    }
    const reason = reasonName(kind);
    if (kind.case === undefined || reason === undefined) {
        return GENERAL_KEY;
    }
    const key = `failure.${kind.case}.${reason}`;
    return isTextKey(key) ? key : GENERAL_KEY;
}

function violationText(violation: FieldViolation, t: TFunction): string {
    const rule = enumName(FieldViolation_Rule, violation.rule);
    const field = enumName(FieldViolation_Field, violation.field);
    if (rule === undefined || field === undefined) {
        return t(GENERAL_KEY);
    }
    const ruleKey = `failure.rule.${rule}`;
    const fieldKey = `failure.field.${field}`;
    if (!isRuleKey(ruleKey) || !isFieldKey(fieldKey)) {
        return t(GENERAL_KEY);
    }
    return t(ruleKey, { field: t(fieldKey) });
}

function reasonName(kind: Failure["kind"]): string | undefined {
    switch (kind.case) {
        case "invalidArgument":
            return enumName(InvalidArgument_Reason, kind.value.reason);
        case "notFound":
            return enumName(NotFound_Resource, kind.value.resource);
        case "failedPrecondition":
            return enumName(FailedPrecondition_Reason, kind.value.reason);
        case "unauthenticated":
            return enumName(Unauthenticated_Reason, kind.value.reason);
        case "permissionDenied":
            return enumName(PermissionDenied_Reason, kind.value.reason);
        case "resourceExhausted":
            return enumName(ResourceExhausted_Reason, kind.value.reason);
        case "unavailable":
            return enumName(Unavailable_Reason, kind.value.reason);
        case "dataLoss":
            return enumName(DataLoss_Reason, kind.value.reason);
        case "internal":
            return enumName(Internal_Reason, kind.value.reason);
        case undefined:
            return undefined;
    }
}

function enumName(enumNames: EnumNames, value: number): string | undefined {
    const name = enumNames[value];
    return name === undefined ? undefined : lowerCamel(name);
}

function lowerCamel(name: string): string {
    return name
        .toLowerCase()
        .replaceAll(/_(\w)/gu, (_match, letter: string) =>
            letter.toUpperCase(),
        );
}

function isTextKey(key: string): key is FailureKey {
    return TEXT_KEYS.has(key);
}

function isRuleKey(key: string): key is RuleKey {
    return RULE_KEYS.has(key);
}

function isFieldKey(key: string): key is FieldKey {
    return FIELD_KEYS.has(key);
}
