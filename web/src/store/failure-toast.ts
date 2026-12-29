import type { TFunction } from "i18next";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import { failureDetail, failureText } from "@/i18n/failure-text";
import { toFailure } from "@/rpc/errors";
import { copyText } from "@/ui/composites/useCopyText";
import { toast } from "@/ui/primitives/sonner";

/**
 * Shows the failure a request answered with as an error toast; a canceled
 * request shows nothing, and a failure with a detail offers to copy it.
 */
export function showFailureToast(cause: unknown, t: TFunction): void {
    const failure = toFailure(cause);
    if (failure !== undefined) {
        showFailureTextToast(failure, failureText(failure, t), t);
    }
}

/**
 * Shows `text`, which names `failure`, as an error toast, offering to copy the
 * failure detail when the failure carries one; a toast showing the same text
 * and detail is replaced instead of stacked.
 */
export function showFailureTextToast(
    failure: ClientFailure,
    text: string,
    t: TFunction,
): void {
    const detail = failureDetail(failure);
    const id = `${text}\n${detail}`;
    if (detail === "") {
        toast.error(text, { id });
        return;
    }
    toast.error(text, {
        id,
        action: {
            label: t("common.copyDetails"),
            onClick: () => {
                void copyText(detail, t("common.copyFailed"));
            },
        },
    });
}
