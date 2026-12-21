import { create } from "@bufbuild/protobuf";
import { expect, it } from "vitest";

import {
    DataLoss_Reason,
    FailedPrecondition_Reason,
    FailureSchema,
    FieldViolation_Field,
    FieldViolation_Rule,
    FieldViolationSchema,
    Internal_Reason,
    InvalidArgument_Reason,
    NotFound_Resource,
    NotFoundSchema,
    PermissionDenied_Reason,
    ResourceExhausted_Reason,
    ResourceExhaustedSchema,
    Unauthenticated_Reason,
    Unavailable_Reason,
} from "@/gen/lemma/v1/errors_pb";
import type { Failure } from "@/gen/lemma/v1/errors_pb";

import {
    failureText,
    fieldViolationTexts,
    formFailureTexts,
    modelRowViolationTexts,
    surfaceFailureTexts,
} from "./failure-text";
import { i18n } from "./index";

const t = i18n.t;

const invalidArgument = (
    fields: readonly {
        field: FieldViolation_Field;
        rule: FieldViolation_Rule;
        modelIndex?: number | undefined;
    }[],
): Failure =>
    create(FailureSchema, {
        kind: {
            case: "invalidArgument",
            value: {
                reason: InvalidArgument_Reason.FIELD,
                fields: [...fields],
            },
        },
    });

const sessionGone = create(FailureSchema, {
    kind: { case: "notFound", value: { resource: NotFound_Resource.SESSION } },
});

it("reads a kind and its reason as the failure text", () => {
    expect(failureText(sessionGone, t)).toBe("This session no longer exists");
    expect(
        failureText(
            create(FailureSchema, {
                kind: {
                    case: "failedPrecondition",
                    value: {
                        reason: FailedPrecondition_Reason.API_KEY_REQUIRED,
                    },
                },
            }),
            t,
        ),
    ).toBe("Save an API key before enabling this provider");
    expect(
        failureText(
            create(FailureSchema, {
                kind: {
                    case: "unavailable",
                    value: { reason: Unavailable_Reason.REQUEST_TIMEOUT },
                },
            }),
            t,
        ),
    ).toBe("The request timed out, try again");
    expect(
        failureText(
            create(FailureSchema, {
                kind: {
                    case: "dataLoss",
                    value: { reason: DataLoss_Reason.API_KEY_UNREADABLE },
                },
            }),
            t,
        ),
    ).toBe("The saved API key can't be read, enter it again");
    expect(
        failureText(
            create(FailureSchema, {
                kind: {
                    case: "internal",
                    value: { reason: Internal_Reason.GENERAL },
                },
            }),
            t,
        ),
    ).toBe("Internal error");
});

it("reads each provider-derived kind and reason as its own text", () => {
    const cases: readonly (readonly [Failure, string])[] = [
        [
            create(FailureSchema, {
                kind: {
                    case: "invalidArgument",
                    value: { reason: InvalidArgument_Reason.CONTEXT_LIMIT },
                },
            }),
            "The conversation is longer than the model's context window, start a new session or switch models",
        ],
        [
            create(FailureSchema, {
                kind: {
                    case: "invalidArgument",
                    value: { reason: InvalidArgument_Reason.PROVIDER_REJECTED },
                },
            }),
            "The provider rejected the request, see the details",
        ],
        [
            create(FailureSchema, {
                kind: {
                    case: "notFound",
                    value: { resource: NotFound_Resource.MODEL },
                },
            }),
            "This model can't be found, choose another one",
        ],
        [
            create(FailureSchema, {
                kind: {
                    case: "failedPrecondition",
                    value: {
                        reason: FailedPrecondition_Reason.ENDPOINT_MISMATCH,
                    },
                },
            }),
            "The provider's answer doesn't match its API format, check the base URL and model ID",
        ],
        [
            create(FailureSchema, {
                kind: {
                    case: "unauthenticated",
                    value: { reason: Unauthenticated_Reason.API_KEY_INVALID },
                },
            }),
            "The API key is invalid, update it in the provider settings",
        ],
        [
            create(FailureSchema, {
                kind: {
                    case: "permissionDenied",
                    value: { reason: PermissionDenied_Reason.PROVIDER_DENIED },
                },
            }),
            "The provider denied access, check the account's permissions, region, or billing",
        ],
        [
            create(FailureSchema, {
                kind: {
                    case: "resourceExhausted",
                    value: { reason: ResourceExhausted_Reason.RATE_LIMITED },
                },
            }),
            "The provider is limiting requests, try again later",
        ],
        [
            create(FailureSchema, {
                kind: {
                    case: "resourceExhausted",
                    value: { reason: ResourceExhausted_Reason.QUOTA_EXHAUSTED },
                },
            }),
            "The provider's quota is used up, top up or switch models",
        ],
        [
            create(FailureSchema, {
                kind: {
                    case: "resourceExhausted",
                    value: { reason: ResourceExhausted_Reason.RATE_OR_QUOTA },
                },
            }),
            "The provider is limiting requests or the quota is used up, try again later or switch models",
        ],
        [
            create(FailureSchema, {
                kind: {
                    case: "unavailable",
                    value: { reason: Unavailable_Reason.PROVIDER_UNREACHABLE },
                },
            }),
            "Can't reach the provider, check the network, proxy, and base URL",
        ],
        [
            create(FailureSchema, {
                kind: {
                    case: "unavailable",
                    value: { reason: Unavailable_Reason.PROVIDER_FAILURE },
                },
            }),
            "The provider failed or is overloaded, try again or switch models",
        ],
        [
            create(FailureSchema, {
                kind: {
                    case: "unavailable",
                    value: { reason: Unavailable_Reason.PROVIDER_TIMEOUT },
                },
            }),
            "The provider didn't answer in time, try again",
        ],
        [
            create(FailureSchema, {
                kind: {
                    case: "unavailable",
                    value: { reason: Unavailable_Reason.REPLY_INTERRUPTED },
                },
            }),
            "The reply was interrupted, try again",
        ],
    ];

    for (const [failure, text] of cases) {
        expect(failureText(failure, t)).toBe(text);
    }
});

it("reads an absent failure as the general internal text", () => {
    expect(failureText(undefined, t)).toBe("Internal error");
});

it("reads an unset kind, an unspecified reason, and an unknown value as the general internal text", () => {
    const unknownResource = create(NotFoundSchema, {
        resource: NotFound_Resource.SESSION,
    });
    Reflect.set(unknownResource, "resource", 999);
    const unknownReason = create(ResourceExhaustedSchema, {
        reason: ResourceExhausted_Reason.RATE_LIMITED,
    });
    Reflect.set(unknownReason, "reason", 999);

    expect(failureText(create(FailureSchema, {}), t)).toBe("Internal error");
    expect(
        failureText(
            create(FailureSchema, {
                kind: {
                    case: "notFound",
                    value: { resource: NotFound_Resource.UNSPECIFIED },
                },
            }),
            t,
        ),
    ).toBe("Internal error");
    expect(
        failureText(
            create(FailureSchema, {
                kind: { case: "notFound", value: unknownResource },
            }),
            t,
        ),
    ).toBe("Internal error");
    expect(
        failureText(
            create(FailureSchema, {
                kind: { case: "resourceExhausted", value: unknownReason },
            }),
            t,
        ),
    ).toBe("Internal error");
});

it("reads one line per field violation", () => {
    const failure = invalidArgument([
        {
            field: FieldViolation_Field.PROVIDER_IDENTIFIER,
            rule: FieldViolation_Rule.REQUIRED,
        },
        {
            field: FieldViolation_Field.PROVIDER_BASE_URL,
            rule: FieldViolation_Rule.MALFORMED,
        },
        {
            field: FieldViolation_Field.MODEL_PARAM,
            rule: FieldViolation_Rule.OUT_OF_RANGE,
        },
    ]);

    expect(failureText(failure, t)).toBe(
        "Provider ID is required\nBase URL is not in a valid format\nModel parameter is out of range",
    );
});

it("reads a violation with an unspecified or unknown rule or field as the general internal text", () => {
    const unknownRule = create(FieldViolationSchema, {
        field: FieldViolation_Field.MODEL,
        rule: FieldViolation_Rule.REQUIRED,
    });
    Reflect.set(unknownRule, "rule", 999);
    const unknownField = create(FieldViolationSchema, {
        field: FieldViolation_Field.MODEL,
        rule: FieldViolation_Rule.REQUIRED,
    });
    Reflect.set(unknownField, "field", 999);

    const failure = invalidArgument([
        {
            field: FieldViolation_Field.UNSPECIFIED,
            rule: FieldViolation_Rule.REQUIRED,
        },
        {
            field: FieldViolation_Field.MODEL,
            rule: FieldViolation_Rule.UNSPECIFIED,
        },
        unknownRule,
        unknownField,
    ]);

    expect(failureText(failure, t)).toBe(
        "Internal error\nInternal error\nInternal error\nInternal error",
    );
});

it("reads a field failure without violations and an unspecified reason as the general internal text", () => {
    expect(failureText(invalidArgument([]), t)).toBe("Internal error");
    expect(
        failureText(
            create(FailureSchema, {
                kind: {
                    case: "invalidArgument",
                    value: { reason: InvalidArgument_Reason.UNSPECIFIED },
                },
            }),
            t,
        ),
    ).toBe("Internal error");
});

it("lists the violations that name one field", () => {
    const failure = invalidArgument([
        {
            field: FieldViolation_Field.PROVIDER_IDENTIFIER,
            rule: FieldViolation_Rule.REQUIRED,
        },
        {
            field: FieldViolation_Field.MODEL_ID,
            rule: FieldViolation_Rule.TAKEN,
        },
    ]);

    expect(
        fieldViolationTexts(
            failure,
            FieldViolation_Field.PROVIDER_IDENTIFIER,
            t,
        ),
    ).toEqual(["Provider ID is required"]);
    expect(
        fieldViolationTexts(failure, FieldViolation_Field.MODEL_ID, t),
    ).toEqual(["Model ID is already taken"]);
    expect(
        fieldViolationTexts(failure, FieldViolation_Field.PROVIDER_BASE_URL, t),
    ).toEqual([]);
    expect(
        fieldViolationTexts(sessionGone, FieldViolation_Field.MODEL_ID, t),
    ).toEqual([]);
});

it("lists the lines a form shows beside its inputs", () => {
    const failure = invalidArgument([
        {
            field: FieldViolation_Field.PROVIDER_IDENTIFIER,
            rule: FieldViolation_Rule.REQUIRED,
        },
        {
            field: FieldViolation_Field.MODEL_ID,
            rule: FieldViolation_Rule.TAKEN,
        },
    ]);

    expect(
        formFailureTexts(
            failure,
            [FieldViolation_Field.PROVIDER_IDENTIFIER],
            t,
        ),
    ).toEqual(["Model ID is already taken"]);
    expect(
        formFailureTexts(
            failure,
            [
                FieldViolation_Field.PROVIDER_IDENTIFIER,
                FieldViolation_Field.MODEL_ID,
            ],
            t,
        ),
    ).toEqual([]);
    expect(formFailureTexts(invalidArgument([]), [], t)).toEqual([
        "Internal error",
    ]);
    expect(formFailureTexts(sessionGone, [], t)).toEqual([
        "This session no longer exists",
    ]);
});

it("lists the violations that name one model row", () => {
    const failure = invalidArgument([
        {
            field: FieldViolation_Field.MODEL_ID,
            rule: FieldViolation_Rule.TAKEN,
            modelIndex: 0,
        },
        {
            field: FieldViolation_Field.MODEL_CONTEXT_WINDOW,
            rule: FieldViolation_Rule.REQUIRED,
            modelIndex: 1,
        },
        {
            field: FieldViolation_Field.PROVIDER_BASE_URL,
            rule: FieldViolation_Rule.MALFORMED,
        },
    ]);

    expect(modelRowViolationTexts(failure, 0, t)).toEqual([
        "Model ID is already taken",
    ]);
    expect(modelRowViolationTexts(failure, 1, t)).toEqual([
        "Context window is required",
    ]);
    expect(modelRowViolationTexts(failure, 2, t)).toEqual([]);
    expect(modelRowViolationTexts(sessionGone, 0, t)).toEqual([]);
});

it("lists the lines a surface shows beside the controls it draws", () => {
    const failure = invalidArgument([
        {
            field: FieldViolation_Field.MODEL_CONTEXT_WINDOW,
            rule: FieldViolation_Rule.REQUIRED,
            modelIndex: 0,
        },
        {
            field: FieldViolation_Field.MODEL_ID,
            rule: FieldViolation_Rule.TAKEN,
            modelIndex: 1,
        },
        {
            field: FieldViolation_Field.PROVIDER_BASE_URL,
            rule: FieldViolation_Rule.MALFORMED,
        },
    ]);

    expect(surfaceFailureTexts(failure, () => true, t)).toEqual([]);
    expect(
        surfaceFailureTexts(
            failure,
            (violation) => violation.modelIndex === 0,
            t,
        ),
    ).toEqual([
        "Model ID is already taken",
        "Base URL is not in a valid format",
    ]);
    expect(surfaceFailureTexts(sessionGone, () => true, t)).toEqual([
        "This session no longer exists",
    ]);
    expect(surfaceFailureTexts(invalidArgument([]), () => true, t)).toEqual([
        "Internal error",
    ]);
});
