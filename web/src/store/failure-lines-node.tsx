import type { TFunction } from "i18next";
import type { ReactNode } from "react";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import { failureDetail } from "@/i18n/failure-text";

import { FailureLines } from "./failure-notice";

/**
 * The node a form shows for `lines` of `failure`, or undefined while the form
 * has no such lines.
 */
export function failureLinesNode(
    failure: ClientFailure | undefined,
    lines: readonly string[],
    t: TFunction,
): ReactNode | undefined {
    if (failure === undefined || lines.length === 0) {
        return undefined;
    }
    return (
        <FailureLines
            lines={lines}
            detail={failureDetail(failure)}
            t={t}
        />
    );
}
