import type { TFunction } from "i18next";
import { useState } from "react";

import { failureText } from "@/i18n/failure-text";
import { toFailure } from "@/rpc/errors";
import type { ClientFailure } from "@/rpc/errors";
import {
    Button,
    Collapsible,
    CollapsibleContent,
    CollapsibleTrigger,
    useCopyText,
} from "@/ui";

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
    const detailText = (
        <pre
            // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- a scrollable region must be focusable so keyboard users can scroll the detail
            tabIndex={0}
            className="mt-1 max-h-40 overflow-auto rounded-sm bg-muted p-2 font-mono text-caption wrap-break-word whitespace-pre-wrap text-muted-foreground"
        >
            {detail}
        </pre>
    );

    return (
        <Collapsible
            open={open}
            onOpenChange={(next) => setOpenDetail(next ? detail : null)}
        >
            <span className="flex flex-wrap items-center gap-x-2">
                <span className="whitespace-pre-line">{lines.join("\n")}</span>
                {detail !== "" && (
                    <>
                        <CollapsibleTrigger
                            render={
                                <Button
                                    type="button"
                                    variant="link"
                                    size="xs"
                                />
                            }
                        >
                            {open
                                ? t("common.hideDetails")
                                : t("common.showDetails")}
                        </CollapsibleTrigger>
                        <Button
                            type="button"
                            variant="link"
                            size="xs"
                            onClick={() => copy(detail)}
                        >
                            {copied
                                ? t("common.copied")
                                : t("common.copyDetails")}
                        </Button>
                    </>
                )}
            </span>
            {detail !== "" && (
                <CollapsibleContent>{detailText}</CollapsibleContent>
            )}
        </Collapsible>
    );
}

/**
 * One line of localized text for `failure` with its collapsible, copyable
 * detail; an absent failure reads as the general internal text.
 */
export function FailureLine({
    failure,
    t,
}: {
    failure: ClientFailure | undefined;
    t: TFunction;
}) {
    return (
        <FailureLines
            lines={[failureText(failure, t)]}
            detail={failure?.detail ?? ""}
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
