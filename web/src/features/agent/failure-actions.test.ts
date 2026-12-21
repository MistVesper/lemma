import { create } from "@bufbuild/protobuf";
import type { MessageInitShape } from "@bufbuild/protobuf";
import { expect, it } from "vitest";

import {
    DataLoss_Reason,
    FailedPrecondition_Reason,
    FailureSchema,
    Internal_Reason,
    InvalidArgument_Reason,
    NotFound_Resource,
    PermissionDenied_Reason,
    ResourceExhausted_Reason,
    ResourceExhaustedSchema,
    Unauthenticated_Reason,
    Unavailable_Reason,
} from "@/gen/lemma/v1/errors_pb";
import type { Failure } from "@/gen/lemma/v1/errors_pb";

import { failureActions } from "./failure-actions";
import type { FailureAction } from "./failure-actions";

const failure = (
    kind: NonNullable<MessageInitShape<typeof FailureSchema>["kind"]>,
): Failure => create(FailureSchema, { kind });

it("offers the actions of every row of the action table", () => {
    const rows: readonly (readonly [string, Failure, FailureAction[]])[] = [
        [
            "unauthenticated",
            failure({
                case: "unauthenticated",
                value: { reason: Unauthenticated_Reason.API_KEY_INVALID },
            }),
            ["openProviderSettings"],
        ],
        [
            "permission denied",
            failure({
                case: "permissionDenied",
                value: { reason: PermissionDenied_Reason.PROVIDER_DENIED },
            }),
            ["openProviderSettings"],
        ],
        [
            "endpoint mismatch",
            failure({
                case: "failedPrecondition",
                value: { reason: FailedPrecondition_Reason.ENDPOINT_MISMATCH },
            }),
            ["openProviderSettings"],
        ],
        [
            "provider unreachable",
            failure({
                case: "unavailable",
                value: { reason: Unavailable_Reason.PROVIDER_UNREACHABLE },
            }),
            ["retry", "openProviderSettings"],
        ],
        [
            "provider failure",
            failure({
                case: "unavailable",
                value: { reason: Unavailable_Reason.PROVIDER_FAILURE },
            }),
            ["retry", "switchModel"],
        ],
        [
            "provider timeout",
            failure({
                case: "unavailable",
                value: { reason: Unavailable_Reason.PROVIDER_TIMEOUT },
            }),
            ["retry"],
        ],
        [
            "reply interrupted",
            failure({
                case: "unavailable",
                value: { reason: Unavailable_Reason.REPLY_INTERRUPTED },
            }),
            ["retry"],
        ],
        [
            "rate limited",
            failure({
                case: "resourceExhausted",
                value: { reason: ResourceExhausted_Reason.RATE_LIMITED },
            }),
            ["retry"],
        ],
        [
            "rate or quota",
            failure({
                case: "resourceExhausted",
                value: { reason: ResourceExhausted_Reason.RATE_OR_QUOTA },
            }),
            ["retry"],
        ],
        [
            "quota exhausted",
            failure({
                case: "resourceExhausted",
                value: { reason: ResourceExhausted_Reason.QUOTA_EXHAUSTED },
            }),
            ["switchModel"],
        ],
        [
            "model not found",
            failure({
                case: "notFound",
                value: { resource: NotFound_Resource.MODEL },
            }),
            ["switchModel"],
        ],
        [
            "context limit",
            failure({
                case: "invalidArgument",
                value: { reason: InvalidArgument_Reason.CONTEXT_LIMIT },
            }),
            ["newSession", "switchModel"],
        ],
    ];

    for (const [label, failed, actions] of rows) {
        expect({ label, actions: failureActions(failed) }).toEqual({
            label,
            actions,
        });
    }
});

it("offers every action of an unspecified reason of the kinds that take any reason", () => {
    expect(
        failureActions(
            failure({
                case: "unauthenticated",
                value: { reason: Unauthenticated_Reason.UNSPECIFIED },
            }),
        ),
    ).toEqual(["openProviderSettings"]);
    expect(
        failureActions(
            failure({
                case: "permissionDenied",
                value: { reason: PermissionDenied_Reason.UNSPECIFIED },
            }),
        ),
    ).toEqual(["openProviderSettings"]);
});

it("offers none for a failure no row names", () => {
    const unknownReason = create(ResourceExhaustedSchema, {
        reason: ResourceExhausted_Reason.RATE_LIMITED,
    });
    Reflect.set(unknownReason, "reason", 999);
    const unnamed: readonly Failure[] = [
        failure({
            case: "invalidArgument",
            value: { reason: InvalidArgument_Reason.PROVIDER_REJECTED },
        }),
        failure({
            case: "invalidArgument",
            value: { reason: InvalidArgument_Reason.FIELD },
        }),
        failure({
            case: "notFound",
            value: { resource: NotFound_Resource.SESSION },
        }),
        failure({
            case: "failedPrecondition",
            value: { reason: FailedPrecondition_Reason.SESSION_BUSY },
        }),
        failure({
            case: "unavailable",
            value: { reason: Unavailable_Reason.ENGINE_DISCONNECTED },
        }),
        failure({
            case: "unavailable",
            value: { reason: Unavailable_Reason.REQUEST_TIMEOUT },
        }),
        failure({
            case: "dataLoss",
            value: { reason: DataLoss_Reason.API_KEY_UNREADABLE },
        }),
        failure({
            case: "internal",
            value: { reason: Internal_Reason.GENERAL },
        }),
        failure({
            case: "resourceExhausted",
            value: { reason: ResourceExhausted_Reason.UNSPECIFIED },
        }),
        failure({ case: "resourceExhausted", value: unknownReason }),
        create(FailureSchema, {}),
    ];

    for (const failed of unnamed) {
        expect(failureActions(failed)).toEqual([]);
    }
    expect(failureActions(undefined)).toEqual([]);
});
