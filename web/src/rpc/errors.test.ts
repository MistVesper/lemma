import type { MessageInitShape } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { expect, it } from "vitest";

import {
    FailureSchema,
    Internal_Reason,
    NotFound_Resource,
    Unavailable_Reason,
} from "@/gen/lemma/v1/errors_pb";

import { toFailure } from "./errors";

const sessionGone: MessageInitShape<typeof FailureSchema> = {
    kind: { case: "notFound", value: { resource: NotFound_Resource.SESSION } },
    detail: "session gone",
};

const withFailure = (
    code: Code,
    value: MessageInitShape<typeof FailureSchema>,
): ConnectError =>
    new ConnectError("answered", code, undefined, [
        { desc: FailureSchema, value },
    ]);

it("returns the failure a Connect error carries", () => {
    const failure = toFailure(withFailure(Code.NotFound, sessionGone));

    expect(failure?.kind).toMatchObject({
        case: "notFound",
        value: { resource: NotFound_Resource.SESSION },
    });
    expect(failure?.detail).toBe("session gone");
});

it("returns the failure a canceled Connect error carries", () => {
    const failure = toFailure(withFailure(Code.Canceled, sessionGone));

    expect(failure?.kind).toMatchObject({
        case: "notFound",
        value: { resource: NotFound_Resource.SESSION },
    });
});

it("returns no failure for a canceled request", () => {
    expect(
        toFailure(new ConnectError("canceled", Code.Canceled)),
    ).toBeUndefined();
});

it("reads an unavailable code as a dropped connection", () => {
    expect(
        toFailure(new ConnectError("offline", Code.Unavailable)),
    ).toMatchObject({
        kind: {
            case: "unavailable",
            value: { reason: Unavailable_Reason.ENGINE_DISCONNECTED },
        },
        detail: "offline",
    });
});

it("reads an unknown code caused by a failed fetch as a dropped connection", () => {
    expect(
        toFailure(
            new ConnectError(
                "Failed to fetch",
                Code.Unknown,
                undefined,
                undefined,
                new TypeError("Failed to fetch"),
            ),
        ),
    ).toMatchObject({
        kind: {
            case: "unavailable",
            value: { reason: Unavailable_Reason.ENGINE_DISCONNECTED },
        },
        detail: "Failed to fetch",
    });
});

it("reads an unknown code without a network cause as an internal failure", () => {
    expect(
        toFailure(new ConnectError("malformed response", Code.Unknown)),
    ).toMatchObject({
        kind: { case: "internal", value: { reason: Internal_Reason.GENERAL } },
        detail: "malformed response",
    });
});

it("reads a deadline as a request timeout", () => {
    expect(
        toFailure(new ConnectError("too slow", Code.DeadlineExceeded)),
    ).toMatchObject({
        kind: {
            case: "unavailable",
            value: { reason: Unavailable_Reason.REQUEST_TIMEOUT },
        },
        detail: "too slow",
    });
});

it("reads anything else as an internal failure", () => {
    expect(toFailure(new ConnectError("boom", Code.Internal))).toMatchObject({
        kind: { case: "internal", value: { reason: Internal_Reason.GENERAL } },
        detail: "boom",
    });
    expect(toFailure(new Error("boom"))).toMatchObject({ detail: "boom" });
    expect(toFailure("boom")).toMatchObject({ detail: "boom" });
});
