import { expect, it } from "vitest";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { FailureReason } from "@/gen/wire/FailureReason";
import type { FieldViolation } from "@/gen/wire/FieldViolation";

import {
    environmentRowViolationTexts,
    failureDetail,
    failureText,
    fieldViolationTexts,
    formFailureTexts,
    modelRowViolationTexts,
    surfaceFailureTexts,
    violatedModelIndex,
} from "./failure-text";
import { i18n } from "./index";

const t = i18n.t;

const answered = (reason: FailureReason, detail = ""): ClientFailure => ({
    case: "answered",
    value: { reason, detail },
});

const invalidFields = (invalid_fields: FieldViolation[]) =>
    answered({ invalid_fields });

const sessionGone = answered("session_not_found");

const identifierRequired: FieldViolation = {
    field: "provider_identifier",
    rule: "required",
};
const baseUrlMalformed: FieldViolation = {
    field: "provider_base_url",
    rule: "malformed",
};
const modelIdTaken = (model_index: number): FieldViolation => ({
    field: { model_id: { model_index } },
    rule: "taken",
});
const contextWindowRequired = (model_index: number): FieldViolation => ({
    field: { model_context_window: { model_index } },
    rule: "required",
});
const paramOutOfRange = (model_index: number): FieldViolation => ({
    field: { model_param: { model_index, param_key: "temperature" } },
    rule: "out_of_range",
});
const pathMalformed = (index: number): FieldViolation => ({
    field: { environment_path: { index } },
    rule: "malformed",
});
const variableKeyTaken = (index: number): FieldViolation => ({
    field: { environment_variable_key: { index } },
    rule: "taken",
});
const variableValueMalformed = (index: number): FieldViolation => ({
    field: { environment_variable_value: { index } },
    rule: "malformed",
});

it.each([
    [
        "context_limit",
        "The conversation is longer than the model's context window, start a new session or switch models",
    ],
    ["provider_rejected", "The provider rejected the request, see the details"],
    ["session_not_found", "This session no longer exists"],
    ["provider_not_found", "This provider no longer exists"],
    ["message_not_found", "This message no longer exists"],
    ["directory_not_found", "This directory doesn't exist, choose another one"],
    [
        "data_dir_forbidden",
        "Lemma's internal data outside workspaces can't be added to a session, choose another directory",
    ],
    ["workspace_not_found", "This workspace no longer exists"],
    [
        "workspace_in_use",
        "A session uses this workspace, remove it from the session's directories or delete the session first",
    ],
    ["model_not_found", "This model can't be found, choose another one"],
    ["session_busy", "Wait for the current reply to finish"],
    ["api_key_required", "Save an API key before enabling this provider"],
    [
        "endpoint_mismatch",
        "The provider's answer doesn't match its API format, check the base URL and model ID",
    ],
    [
        "api_key_invalid",
        "The API key is invalid, update it in the provider settings",
    ],
    [
        "provider_denied",
        "The provider denied access, check the account's permissions, region, or billing",
    ],
    ["rate_limited", "The provider is limiting requests, try again later"],
    [
        "quota_exhausted",
        "The provider's quota is used up, top up or switch models",
    ],
    [
        "rate_or_quota",
        "The provider is limiting requests or the quota is used up, try again later or switch models",
    ],
    [
        "provider_unreachable",
        "Can't reach the provider, check the network, proxy, and base URL",
    ],
    [
        "provider_failure",
        "The provider failed or is overloaded, try again or switch models",
    ],
    ["provider_timeout", "The provider didn't answer in time, try again"],
    ["reply_interrupted", "The reply was interrupted, try again"],
    ["internal", "Internal error"],
] as const)("reads %s as its own text", (reason, text) => {
    expect(failureText(answered(reason), t)).toBe(text);
});

it.each([
    ["engineDisconnected", "Connection failed, try again"],
    ["requestTimeout", "The request timed out, try again"],
] as const)("reads %s of the client as its own text", (kind, text) => {
    expect(failureText({ case: kind }, t)).toBe(text);
    expect(failureDetail({ case: kind })).toBe("");
});

it("reads a failure without violations as the general internal text", () => {
    expect(failureText(invalidFields([]), t)).toBe("Internal error");
});

it("keeps the diagnostic of an answered failure", () => {
    expect(failureDetail(answered("internal", "db: closed"))).toBe(
        "db: closed",
    );
});

it("reads one line per field violation", () => {
    const failure = invalidFields([
        identifierRequired,
        baseUrlMalformed,
        { field: "provider_api_format", rule: "out_of_range" },
        modelIdTaken(0),
        contextWindowRequired(0),
        paramOutOfRange(0),
        { field: "session_title", rule: "required" },
        { field: "message_content", rule: "required" },
        { field: "model", rule: "required" },
        { field: "workspace_name", rule: "taken" },
        pathMalformed(0),
        variableKeyTaken(0),
        variableValueMalformed(0),
    ]);

    expect(failureText(failure, t).split("\n")).toEqual([
        "Provider ID is required",
        "Base URL is not in a valid format",
        "API format is out of range",
        "Model ID is already taken",
        "Context window is required",
        "Model parameter is out of range",
        "Title is required",
        "Message is required",
        "Model is required",
        "Workspace name is already taken",
        "PATH directory is not in a valid format",
        "Variable name is already taken",
        "Variable value is not in a valid format",
    ]);
});

it("lists the violations that name one field", () => {
    const failure = invalidFields([identifierRequired, modelIdTaken(0)]);

    expect(fieldViolationTexts(failure, "provider_identifier", t)).toEqual([
        "Provider ID is required",
    ]);
    expect(fieldViolationTexts(failure, "model_id", t)).toEqual([
        "Model ID is already taken",
    ]);
    expect(fieldViolationTexts(failure, "provider_base_url", t)).toEqual([]);
    expect(fieldViolationTexts(sessionGone, "model_id", t)).toEqual([]);
});

it("lists the lines a form shows beside its inputs", () => {
    const failure = invalidFields([identifierRequired, modelIdTaken(0)]);

    expect(formFailureTexts(failure, ["provider_identifier"], t)).toEqual([
        "Model ID is already taken",
    ]);
    expect(
        formFailureTexts(failure, ["provider_identifier", "model_id"], t),
    ).toEqual([]);
    expect(formFailureTexts(invalidFields([]), [], t)).toEqual([
        "Internal error",
    ]);
    expect(formFailureTexts(sessionGone, [], t)).toEqual([
        "This session no longer exists",
    ]);
});

it("lists the violations that name one model row", () => {
    const failure = invalidFields([
        modelIdTaken(0),
        contextWindowRequired(1),
        paramOutOfRange(1),
        baseUrlMalformed,
    ]);

    expect(modelRowViolationTexts(failure, 0, t)).toEqual([
        "Model ID is already taken",
    ]);
    expect(modelRowViolationTexts(failure, 1, t)).toEqual([
        "Context window is required",
        "Model parameter is out of range",
    ]);
    expect(modelRowViolationTexts(failure, 2, t)).toEqual([]);
    expect(modelRowViolationTexts(sessionGone, 0, t)).toEqual([]);
});

it("lists the violations that name one field of one environment row", () => {
    const failure = invalidFields([
        pathMalformed(0),
        variableKeyTaken(1),
        variableValueMalformed(1),
        modelIdTaken(1),
        baseUrlMalformed,
    ]);

    expect(
        environmentRowViolationTexts(failure, "environment_path", 0, t),
    ).toEqual(["PATH directory is not in a valid format"]);
    expect(
        environmentRowViolationTexts(failure, "environment_path", 1, t),
    ).toEqual([]);
    expect(
        environmentRowViolationTexts(failure, "environment_variable_key", 1, t),
    ).toEqual(["Variable name is already taken"]);
    expect(
        environmentRowViolationTexts(
            failure,
            "environment_variable_value",
            1,
            t,
        ),
    ).toEqual(["Variable value is not in a valid format"]);
    expect(
        environmentRowViolationTexts(failure, "environment_variable_key", 0, t),
    ).toEqual([]);
    expect(
        environmentRowViolationTexts(sessionGone, "environment_path", 0, t),
    ).toEqual([]);
    expect(modelRowViolationTexts(failure, 1, t)).toEqual([
        "Model ID is already taken",
    ]);
});

it("lists the lines a surface shows beside the controls it draws", () => {
    const failure = invalidFields([
        contextWindowRequired(0),
        modelIdTaken(1),
        baseUrlMalformed,
    ]);

    expect(surfaceFailureTexts(failure, () => true, t)).toEqual([]);
    expect(
        surfaceFailureTexts(
            failure,
            (violation) => violatedModelIndex(violation) === 0,
            t,
        ),
    ).toEqual([
        "Model ID is already taken",
        "Base URL is not in a valid format",
    ]);
    expect(surfaceFailureTexts(sessionGone, () => true, t)).toEqual([
        "This session no longer exists",
    ]);
    expect(surfaceFailureTexts(invalidFields([]), () => true, t)).toEqual([
        "Internal error",
    ]);
});

it("separates a Latin field name from the Chinese rule after it", () => {
    const chinese = i18n.getFixedT("zh");
    const violations: FieldViolation[] = [
        identifierRequired,
        modelIdTaken(0),
        baseUrlMalformed,
        { field: "environment_shell", rule: "malformed" },
    ];

    expect(failureText(invalidFields(violations), chinese)).toBe(
        [
            "服务商 ID 不能为空",
            "模型 ID 已被占用",
            "接口地址格式不正确",
            "终端格式不正确",
        ].join("\n"),
    );
});
