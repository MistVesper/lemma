import { create } from "@bufbuild/protobuf";
import { expect, it } from "vitest";

import { FailureSchema } from "@/gen/lemma/v1/errors_pb";
import type { Failure } from "@/gen/lemma/v1/errors_pb";

import { isTerminalWatchFailure } from "./terminal-watch-error";

const terminal: readonly Failure[] = [
    create(FailureSchema, { kind: { case: "invalidArgument", value: {} } }),
    create(FailureSchema, { kind: { case: "notFound", value: {} } }),
    create(FailureSchema, { kind: { case: "failedPrecondition", value: {} } }),
    create(FailureSchema, { kind: { case: "dataLoss", value: {} } }),
    create(FailureSchema, {}),
];

it("keeps retrying an unavailable or internal failure", () => {
    expect(
        isTerminalWatchFailure(
            create(FailureSchema, { kind: { case: "unavailable", value: {} } }),
        ),
    ).toBe(false);
    expect(
        isTerminalWatchFailure(
            create(FailureSchema, { kind: { case: "internal", value: {} } }),
        ),
    ).toBe(false);
});

it("ends the watch on every other failure", () => {
    for (const failure of terminal) {
        expect(isTerminalWatchFailure(failure)).toBe(true);
    }
});
