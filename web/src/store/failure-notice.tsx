import type { TFunction } from "i18next";
import { useState } from "react";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import { failureDetail, failureText } from "@/i18n/failure-text";
import { toFailure } from "@/rpc/errors";
import { CodeOutput } from "@/ui/composites/CodeOutput";
import { Disclosure } from "@/ui/composites/Disclosure";
import { useCopyText } from "@/ui/composites/useCopyText";
import { Button } from "@/ui/primitives/button";

/**
 * `lines` beside a toggle that expands `detail` and a button that copies it; a
 * failure that carries no detail shows its lines alone. The toggle belongs to
 * the detail it opened, so another detail starts collapsed.
 */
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
    const [openDetail, setOpenDetail] = useState<string | null>(null);
    const open = openDetail === detail;

    return (
        <div className="flex flex-col gap-1">
            <span className="whitespace-pre-line">{lines.join("\n")}</span>
            {detail !== "" && (
                <Disclosure
                    label={
                        open ? t("common.hideDetails") : t("common.showDetails")
                    }
                    open={open}
                    onOpenChange={(next) => setOpenDetail(next ? detail : null)}
                    action={
                        <Button
                            type="button"
                            variant="quiet"
                            size="sm"
                            onClick={() => copy(detail)}
                        >
                            {copied
                                ? t("common.copied")
                                : t("common.copyDetails")}
                        </Button>
                    }
                >
                    <CodeOutput
                        size="compact"
                        tone="default"
                    >
                        {detail}
                    </CodeOutput>
                </Disclosure>
            )}
        </div>
    );
}

/**
 * One line of localized text for `failure` with its collapsible, copyable
 * detail.
 */
export function FailureLine({
    failure,
    t,
}: {
    failure: ClientFailure;
    t: TFunction;
}) {
    return (
        <FailureLines
            lines={[failureText(failure, t)]}
            detail={failureDetail(failure)}
            t={t}
        />
    );
}

/** The text of the failure `cause` carries; a canceled request shows nothing. */
export function FailureNotice({ cause, t }: { cause: unknown; t: TFunction }) {
    const failure = toFailure(cause);
    if (failure === undefined) {
        return null;
    }
    return (
        <FailureLine
            failure={failure}
            t={t}
        />
    );
}
