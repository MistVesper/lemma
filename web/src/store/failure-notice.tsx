import type { TFunction } from "i18next";

import { failureText } from "@/i18n/failure-text";
import { toFailure } from "@/rpc/errors";
import { Button, useCopyText } from "@/ui";

/** `lines` beside a button that copies `detail` when the failure carries one. */
export function FailureLines({
    lines,
    detail,
    t,
}: {
    lines: readonly string[];
    detail: string;
    t: TFunction;
}) {
    const { copied, copy } = useCopyText(t("common.copyFailed"));

    return (
        <span className="flex flex-wrap items-center gap-x-2">
            <span className="whitespace-pre-line">{lines.join("\n")}</span>
            {detail !== "" && (
                <Button
                    type="button"
                    variant="link"
                    size="xs"
                    onClick={() => copy(detail)}
                >
                    {copied ? t("common.copied") : t("common.copyDetails")}
                </Button>
            )}
        </span>
    );
}

/** The text of the failure `cause` carries; a canceled request shows nothing. */
export function FailureNotice({ cause, t }: { cause: unknown; t: TFunction }) {
    const failure = toFailure(cause);
    if (failure === undefined) {
        return null;
    }
    return (
        <FailureLines
            lines={[failureText(failure, t)]}
            detail={failure.detail}
            t={t}
        />
    );
}
