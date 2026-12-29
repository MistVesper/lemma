import type { ReactNode } from "react";

import { ScrollArea } from "@/ui/primitives/scroll-area";

import { TruncatedText } from "./TruncatedText";

/**
 * A scrolling settings page: one centered 840px column, or a 1040px two-pane
 * workbench when `index` supplies a 220px sticky directory before the detail
 * canvas. `titleBadge` follows the title outside the heading, and `description`
 * stands under both.
 */
export function SettingsPage({
    index,
    title,
    titleBadge,
    actions,
    description,
    children,
}: {
    index?: ReactNode;
    title?: ReactNode;
    titleBadge?: ReactNode;
    actions?: ReactNode;
    description?: ReactNode;
    children: ReactNode;
}) {
    const hasHeader = title !== undefined || actions !== undefined;

    const detail = (
        <>
            {hasHeader && (
                <header className="mb-6 flex min-h-9 flex-col justify-center gap-2">
                    <div className="flex items-center gap-4">
                        {title !== undefined && (
                            <div className="flex min-w-0 items-center gap-2">
                                <h1 className="min-w-0 truncate text-display">
                                    {typeof title === "string" ? (
                                        <TruncatedText>{title}</TruncatedText>
                                    ) : (
                                        title
                                    )}
                                </h1>
                                {titleBadge}
                            </div>
                        )}
                        {actions !== undefined && (
                            <div className="ml-auto flex shrink-0 items-center gap-2">
                                {actions}
                            </div>
                        )}
                    </div>
                    {description !== undefined && (
                        <p className="text-small text-text-secondary">
                            {description}
                        </p>
                    )}
                </header>
            )}
            <div className="flex flex-col gap-6">{children}</div>
        </>
    );

    return (
        <ScrollArea
            fade={false}
            className="min-w-0 flex-1"
        >
            {index === undefined ? (
                <div
                    data-slot="settings-page"
                    className="mx-auto flex w-full max-w-210 flex-col px-4 pt-4 pb-16 md:px-8 md:pt-12"
                >
                    {detail}
                </div>
            ) : (
                <div
                    data-slot="settings-page"
                    className="mx-auto flex w-full max-w-260 flex-col gap-6 px-4 pt-4 pb-16 md:px-8 md:pt-12 lg:flex-row lg:items-start lg:gap-10"
                >
                    <div className="w-full shrink-0 lg:sticky lg:top-0 lg:w-55">
                        {index}
                    </div>
                    <div
                        data-slot="settings-detail"
                        className="flex min-w-0 flex-1 flex-col"
                    >
                        {detail}
                    </div>
                </div>
            )}
        </ScrollArea>
    );
}
