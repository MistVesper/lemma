import { Code, ConnectError } from "@connectrpc/connect";
import { expect, it } from "vitest";

import { isTerminalWatchError } from "./terminal-watch-error";

it("ends the watch on the codes the engine refuses a request with", () => {
    for (const code of [
        Code.NotFound,
        Code.InvalidArgument,
        Code.FailedPrecondition,
        Code.PermissionDenied,
        Code.Unauthenticated,
    ]) {
        expect(isTerminalWatchError(new ConnectError("refused", code))).toBe(
            true,
        );
    }
});

it("keeps retrying every other code", () => {
    for (const code of [
        Code.Unavailable,
        Code.DeadlineExceeded,
        Code.Unknown,
        Code.Internal,
        Code.Canceled,
        Code.ResourceExhausted,
        Code.Aborted,
        Code.AlreadyExists,
        Code.OutOfRange,
        Code.Unimplemented,
        Code.DataLoss,
    ]) {
        expect(isTerminalWatchError(new ConnectError("dropped", code))).toBe(
            false,
        );
    }
});

it("keeps retrying failures that are not Connect errors", () => {
    expect(isTerminalWatchError(new Error("offline"))).toBe(false);
    expect(isTerminalWatchError(undefined)).toBe(false);
});
