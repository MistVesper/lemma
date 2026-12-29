import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/ui/primitives/button";
import { Empty, EmptyContent, EmptyDescription } from "@/ui/primitives/empty";

/**
 * A failed load with a retry button; `children` names the failure, usually as a
 * `FailureNotice`. `page` centers it in place of the content, and `inline` puts
 * it in one line of a list or dialog.
 */
export function LoadFailure({
    layout,
    onRetry,
    children,
}: {
    layout: "page" | "inline";
    onRetry: () => void;
    children: ReactNode;
}) {
    const { t } = useTranslation();
    const retry = (
        <Button
            type="button"
            variant="outline"
            size={layout === "page" ? "default" : "sm"}
            onClick={onRetry}
        >
            {t("common.retry")}
        </Button>
    );

    if (layout === "inline") {
        return (
            <div className="flex flex-wrap items-center justify-between gap-2 text-small text-text-secondary">
                <div className="min-w-0">{children}</div>
                {retry}
            </div>
        );
    }
    return (
        <Empty>
            <EmptyDescription>{children}</EmptyDescription>
            <EmptyContent>{retry}</EmptyContent>
        </Empty>
    );
}
