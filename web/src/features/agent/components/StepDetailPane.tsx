import { memo } from "react";
import { useTranslation } from "react-i18next";

import type { StepDetail } from "@/gen/surface/StepDetail";
import {
    cn,
    CodeBlock,
    CopyButton,
    DrawerHeader,
    Markdown,
    ScrollArea,
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui";

/** Memoized, so frames that leave the detail alone do not render it again. */
const DetailBody = memo(function DetailBody({
    detail,
    warn,
}: {
    detail: StepDetail;
    warn: boolean;
}) {
    const { t } = useTranslation();

    switch (detail.case) {
        case "prose":
            return (
                <div className="text-reading text-text">
                    <Markdown>{detail.value}</Markdown>
                </div>
            );
        case "code":
            return (
                <CodeBlock
                    code={detail.value.code}
                    language={detail.value.language ?? ""}
                    actions={
                        <CopyButton
                            text={detail.value.code}
                            label={t("common.copyCode")}
                            copiedLabel={t("common.copied")}
                            failedLabel={t("common.copyFailed")}
                        />
                    }
                    wrapLabel={t("common.wrapLines")}
                />
            );
        case "web": {
            const { note } = detail.value;
            const sources = detail.value.sources.map((source, index) => ({
                key: `${index}:${source.url}`,
                source,
            }));
            return (
                <div className="flex flex-col gap-2">
                    {note !== undefined && (
                        <p className="text-small text-text-secondary">{note}</p>
                    )}
                    {sources.map(({ key, source }) => (
                        <a
                            key={key}
                            href={source.url}
                            target="_blank"
                            rel="noreferrer"
                            className="flex flex-col gap-1 rounded-md border border-border p-3 transition-colors duration-fast hover:bg-hover"
                        >
                            <span className="text-body font-medium text-text">
                                {source.title}
                            </span>
                            <span className="truncate font-mono text-caption text-brand">
                                {source.url}
                            </span>
                            {source.snippet !== "" && (
                                <span className="text-small text-text-secondary">
                                    {source.snippet}
                                </span>
                            )}
                        </a>
                    ))}
                </div>
            );
        }
        case "output":
            return (
                <pre
                    className={cn(
                        "overflow-x-auto rounded-md border border-border bg-fill p-3 font-mono text-small whitespace-pre-wrap",
                        warn ? "text-danger" : "text-text",
                    )}
                >
                    {detail.value}
                </pre>
            );
    }
});

/**
 * Drawer contents for a timeline step or a reply's code block: the header, then
 * prose, code, web sources, or output once `detail` is known.
 */
export function StepDetailPane({
    verb,
    title,
    meta,
    detail,
    warn,
    onClose,
}: {
    verb: string;
    title: string;
    meta: string | undefined;
    detail: StepDetail | null;
    warn: boolean;
    onClose: () => void;
}) {
    const { t } = useTranslation();

    return (
        <div className="flex min-h-0 flex-1 flex-col">
            <DrawerHeader
                verb={verb}
                title={
                    <Tooltip>
                        <TooltipTrigger
                            render={<span className="block truncate" />}
                        >
                            {title}
                        </TooltipTrigger>
                        <TooltipContent>{title}</TooltipContent>
                    </Tooltip>
                }
                closeLabel={t("common.close")}
                meta={
                    meta === undefined ? undefined : (
                        <span className="text-caption text-text-tertiary tabular-nums">
                            {meta}
                        </span>
                    )
                }
                onClose={onClose}
            />
            <ScrollArea
                fade
                className="flex-1"
            >
                <div className="p-4">
                    {detail !== null && (
                        <DetailBody
                            detail={detail}
                            warn={warn}
                        />
                    )}
                </div>
            </ScrollArea>
        </div>
    );
}
