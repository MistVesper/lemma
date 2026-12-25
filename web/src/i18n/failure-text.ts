import type { ParseKeys, TFunction } from "i18next";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { FailureReason } from "@/gen/wire/FailureReason";
import type { Field } from "@/gen/wire/Field";
import type { FieldRule } from "@/gen/wire/FieldRule";
import type { FieldViolation } from "@/gen/wire/FieldViolation";

type NameOf<Variant> = Variant extends string
    ? Variant
    : Extract<keyof Variant, string>;

/** Name of a request field, without the row it may belong to. */
export type FieldName = NameOf<Field>;

/** Name of a field in the rows of the environment form. */
export type EnvironmentRowField = Extract<
    FieldName,
    | "environment_path"
    | "environment_variable_key"
    | "environment_variable_value"
>;

type PlainReason = Extract<FailureReason, string>;

type ClientReason = Exclude<ClientFailure["case"], "answered">;

type FailureKey<Group extends string> = Extract<
    ParseKeys,
    `failure.${Group}.${string}`
>;

const REASON_KEYS = {
    context_limit: "failure.reason.contextLimit",
    provider_rejected: "failure.reason.providerRejected",
    session_not_found: "failure.reason.sessionNotFound",
    provider_not_found: "failure.reason.providerNotFound",
    message_not_found: "failure.reason.messageNotFound",
    directory_not_found: "failure.reason.directoryNotFound",
    data_dir_forbidden: "failure.reason.dataDirForbidden",
    workspace_not_found: "failure.reason.workspaceNotFound",
    workspace_in_use: "failure.reason.workspaceInUse",
    model_not_found: "failure.reason.modelNotFound",
    session_busy: "failure.reason.sessionBusy",
    session_controlled_elsewhere: "failure.reason.sessionControlledElsewhere",
    api_key_required: "failure.reason.apiKeyRequired",
    endpoint_mismatch: "failure.reason.endpointMismatch",
    api_key_invalid: "failure.reason.apiKeyInvalid",
    provider_denied: "failure.reason.providerDenied",
    rate_limited: "failure.reason.rateLimited",
    quota_exhausted: "failure.reason.quotaExhausted",
    rate_or_quota: "failure.reason.rateOrQuota",
    provider_unreachable: "failure.reason.providerUnreachable",
    provider_failure: "failure.reason.providerFailure",
    provider_timeout: "failure.reason.providerTimeout",
    reply_interrupted: "failure.reason.replyInterrupted",
    internal: "failure.reason.internal",
} as const satisfies Record<PlainReason, FailureKey<"reason">>;

const CLIENT_KEYS = {
    engineDisconnected: "failure.client.engineDisconnected",
    requestTimeout: "failure.client.requestTimeout",
} as const satisfies Record<ClientReason, FailureKey<"client">>;

const FIELD_KEYS = {
    provider_identifier: "failure.field.providerIdentifier",
    provider_base_url: "failure.field.providerBaseUrl",
    provider_api_format: "failure.field.providerApiFormat",
    model_id: "failure.field.modelId",
    model_context_window: "failure.field.modelContextWindow",
    model_param: "failure.field.modelParam",
    session_title: "failure.field.sessionTitle",
    message_content: "failure.field.messageContent",
    model: "failure.field.model",
    workspace_name: "failure.field.workspaceName",
    environment_shell: "failure.field.environmentShell",
    environment_path: "failure.field.environmentPath",
    environment_variable_key: "failure.field.environmentVariableKey",
    environment_variable_value: "failure.field.environmentVariableValue",
} as const satisfies Record<FieldName, FailureKey<"field">>;

const RULE_KEYS = {
    required: "failure.rule.required",
    malformed: "failure.rule.malformed",
    out_of_range: "failure.rule.outOfRange",
    taken: "failure.rule.taken",
} as const satisfies Record<FieldRule, FailureKey<"rule">>;

/** A Latin letter or digit that a Chinese character follows without a space. */
const LATIN_BEFORE_HAN = /[A-Za-z0-9](?=\p{Script=Han})/gu;

/**
 * Localized text of `failure`: one line per field violation, or the text of its
 * reason.
 */
export function failureText(failure: ClientFailure, t: TFunction): string {
    if (failure.case !== "answered") {
        return t(CLIENT_KEYS[failure.case]);
    }
    const { reason } = failure.value;
    if (typeof reason === "string") {
        return t(REASON_KEYS[reason]);
    }
    return reason.invalid_fields.length === 0
        ? t(REASON_KEYS.internal)
        : reason.invalid_fields
              .map((violation) => violationText(violation, t))
              .join("\n");
}

/** English diagnostic of `failure`; empty when its text says everything. */
export function failureDetail(failure: ClientFailure): string {
    return failure.case === "answered" ? failure.value.detail : "";
}

/** Localized lines of the violations of `failure` that name `field`. */
export function fieldViolationTexts(
    failure: ClientFailure,
    field: FieldName,
    t: TFunction,
): string[] {
    return fieldViolations(failure)
        .filter((violation) => fieldName(violation.field) === field)
        .map((violation) => violationText(violation, t));
}

/**
 * Localized lines a surface shows beside the controls it draws: one line per
 * violation that `drawn` marks as belonging to no control on screen, or the
 * text of a failure without violations.
 */
export function surfaceFailureTexts(
    failure: ClientFailure,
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
    failure: ClientFailure,
    fields: readonly FieldName[],
    t: TFunction,
): string[] {
    return surfaceFailureTexts(
        failure,
        (violation) => fields.includes(fieldName(violation.field)),
        t,
    );
}

/**
 * Localized lines of the violations of `failure` that name model row
 * `modelIndex`.
 */
export function modelRowViolationTexts(
    failure: ClientFailure,
    modelIndex: number,
    t: TFunction,
): string[] {
    return fieldViolations(failure)
        .filter((violation) => violatedModelIndex(violation) === modelIndex)
        .map((violation) => violationText(violation, t));
}

/**
 * Localized lines of the violations of `failure` that name `field` of row
 * `index` in the environment form.
 */
export function environmentRowViolationTexts(
    failure: ClientFailure,
    field: EnvironmentRowField,
    index: number,
    t: TFunction,
): string[] {
    return fieldViolations(failure)
        .filter(
            (violation) =>
                violatedEnvironmentIndex(violation) === index &&
                fieldName(violation.field) === field,
        )
        .map((violation) => violationText(violation, t));
}

/** The model row `violation` names, if its field belongs to one. */
export function violatedModelIndex({
    field,
}: FieldViolation): number | undefined {
    if (typeof field === "string") {
        return undefined;
    }
    if ("model_id" in field) {
        return field.model_id.model_index;
    }
    if ("model_context_window" in field) {
        return field.model_context_window.model_index;
    }
    return "model_param" in field ? field.model_param.model_index : undefined;
}

function violatedEnvironmentIndex({
    field,
}: FieldViolation): number | undefined {
    if (typeof field === "string") {
        return undefined;
    }
    if ("environment_path" in field) {
        return field.environment_path.index;
    }
    if ("environment_variable_key" in field) {
        return field.environment_variable_key.index;
    }
    return "environment_variable_value" in field
        ? field.environment_variable_value.index
        : undefined;
}

function fieldViolations(failure: ClientFailure): readonly FieldViolation[] {
    if (failure.case !== "answered") {
        return [];
    }
    const { reason } = failure.value;
    return typeof reason === "string" ? [] : reason.invalid_fields;
}

function violationText({ field, rule }: FieldViolation, t: TFunction): string {
    const text = t(RULE_KEYS[rule], { field: t(FIELD_KEYS[fieldName(field)]) });
    return text.replaceAll(LATIN_BEFORE_HAN, "$& ");
}

function fieldName(field: Field): FieldName {
    if (typeof field === "string") {
        return field;
    }
    if ("model_id" in field) {
        return "model_id";
    }
    if ("model_context_window" in field) {
        return "model_context_window";
    }
    if ("model_param" in field) {
        return "model_param";
    }
    if ("environment_path" in field) {
        return "environment_path";
    }
    return "environment_variable_key" in field
        ? "environment_variable_key"
        : "environment_variable_value";
}
