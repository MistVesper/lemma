import type { TFunction } from "i18next";
import type { ReactNode } from "react";

import type { Failure } from "@/gen/lemma/v1/errors_pb";

import { FailureLines } from "./failure-notice";

/**
 * The node a form shows for `lines` of `failure`, or undefined while the form
 * has no such lines.
 */
export function failureLinesNode(
    failure: Failure | undefined,
    lines: readonly string[],
    t: TFunction,
): ReactNode | undefined {
    if (failure === undefined || lines.length === 0) {
        return undefined;
    }
    return (
        <FailureLines
            lines={lines}
            detail={failure.detail}
            t={t}
        />
    );
}
