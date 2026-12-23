import { expect, it } from "vitest";

import type { ClientFailureReason } from "@/rpc/errors";

import { isTerminalWatchFailure } from "./terminal-watch-error";

it.each(["internal", "engineDisconnected", "requestTimeout"] as const)(
    "keeps retrying after %s",
    (reason) => {
        expect(isTerminalWatchFailure({ reason, detail: "" })).toBe(false);
    },
);

const answers: ClientFailureReason[] = [
    "session_not_found",
    "provider_unreachable",
    { invalid_fields: [] },
];

it.each(answers)(
    "ends the watch on any other answer of the engine: %j",
    (reason) => {
        expect(isTerminalWatchFailure({ reason, detail: "" })).toBe(true);
    },
);
