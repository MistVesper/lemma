import { memo } from "react";
import { useTranslation } from "react-i18next";

import type { StepDetail } from "@/gen/surface/StepDetail";
import { CodeBlock } from "@/ui/composites/CodeBlock";
import { CodeOutput } from "@/ui/composites/CodeOutput";
import { CopyButton } from "@/ui/composites/CopyButton";
import { DrawerHeader } from "@/ui/composites/DrawerLayout";
import { Markdown } from "@/ui/composites/Markdown";
import { TruncatedText } from "@/ui/composites/TruncatedText";
import { ExternalLink } from "@/ui/primitives/external-link";
import { ScrollArea } from "@/ui/primitives/scroll-area";
import { Surface } from "@/ui/primitives/surface";

/** Memoized, so frames that leave the detail alone do not render it again. */
const DetailBody = memo(function DetailBody({
    detail,
    running,
    warn,
}: {
    detail: StepDetail;
    running: boolean;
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
                        <Surface
                            key={key}
                            variant="inset"
                            render={<ExternalLink href={source.url} />}
                        >
                            <span className="flex flex-col gap-1">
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
                            </span>
                        </Surface>
                    ))}
                </div>
            );
        }
        case "output":
            if (running && detail.value === "") {
                return (
                    <p className="text-small text-text-secondary">
                        {t("agent.toolCall.waiting")}
                    </p>
                );
            }
            return (
                <CodeOutput
                    size="full"
                    tone={warn ? "danger" : "default"}
                >
                    {detail.value}
                </CodeOutput>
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
    running,
    warn,
    onClose,
}: {
    verb: string;
    title: string;
    meta: string | undefined;
    detail: StepDetail | null;
    running: boolean;
    warn: boolean;
    onClose: () => void;
}) {
    const { t } = useTranslation();

    return (
        <div className="flex min-h-0 flex-1 flex-col">
            <DrawerHeader
                verb={verb}
                title={<TruncatedText>{title}</TruncatedText>}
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
                            running={running}
                            warn={warn}
                        />
                    )}
                </div>
            </ScrollArea>
        </div>
    );
}
