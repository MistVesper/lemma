import { cjk } from "@streamdown/cjk";
import { createContext, memo, useContext } from "react";
import type { ComponentProps, ReactNode } from "react";
import { useTranslation } from "react-i18next";
import {
    CodeBlockCopyButton,
    defaultComponents,
    Streamdown,
    CodeBlock as StreamdownCodeBlock,
    StreamdownContext,
    useIsCodeFenceIncomplete,
} from "streamdown";

import { cn } from "@/ui/lib/cn";
import { codeHighlighter } from "@/ui/lib/code-highlighter";

type CodeActions = (block: { code: string; language: string }) => ReactNode;

const PLUGINS = { code: codeHighlighter, cjk };
const STREAMING_ANIMATION = {
    animation: "answerFadeIn",
    duration: 120,
    easing: "var(--motion-easing-enter)",
    stagger: 0,
} as const;
const CONTROLS = { table: false, code: { copy: true, download: false } };
const LANGUAGE_RE = /language-([^\s]+)/u;
const START_LINE_RE = /startLine=(\d+)/u;
const NO_LINE_NUMBERS_RE = /\bnoLineNumbers\b/u;

const CodeActionsContext = createContext<CodeActions | undefined>(undefined);

function MarkdownCode({
    node,
    className,
    children,
    ...rest
}: ComponentProps<typeof defaultComponents.code>) {
    const codeActions = useContext(CodeActionsContext);
    const { lineNumbers } = useContext(StreamdownContext);
    const isIncomplete = useIsCodeFenceIncomplete();
    const language = className?.match(LANGUAGE_RE)?.at(1) ?? "";

    if (
        !("data-block" in rest) ||
        language === "mermaid" ||
        codeActions === undefined
    ) {
        const DefaultCode = defaultComponents.code;
        return (
            <DefaultCode
                node={node}
                className={className}
                {...rest}
            >
                {children}
            </DefaultCode>
        );
    }

    const text = typeof children === "string" ? children : "";
    const metastring =
        typeof node?.properties.metastring === "string"
            ? node.properties.metastring
            : "";
    const startLine = Number(START_LINE_RE.exec(metastring)?.[1] ?? 0);

    return (
        <StreamdownCodeBlock
            code={text}
            isIncomplete={isIncomplete}
            language={language}
            lineNumbers={lineNumbers && !NO_LINE_NUMBERS_RE.test(metastring)}
            {...(className === undefined ? {} : { className })}
            {...(startLine >= 1 ? { startLine } : {})}
        >
            <CodeBlockCopyButton />
            {codeActions({ code: text, language })}
        </StreamdownCodeBlock>
    );
}

const COMPONENTS = { code: MarkdownCode };

/**
 * Markdown in the reading type role with highlighted code and CJK-aware
 * emphasis; code blocks show at their full height. While `streaming`, new text
 * fades in from half opacity all at once behind a pulsing caret, so a fast
 * stream stays readable. `endMark` follows the last paragraph on its line, and
 * `renderCodeActions` adds controls beside the copy button of each fenced code
 * block.
 */
export const Markdown = memo(function Markdown({
    children,
    streaming = false,
    endMark,
    renderCodeActions,
}: {
    children: string;
    streaming?: boolean | undefined;
    endMark?: ReactNode;
    renderCodeActions?: CodeActions | undefined;
}) {
    const { t } = useTranslation();
    const body = (
        <Streamdown
            className={cn(
                "markdown [&>*:first-child]:mt-0 [&>*:last-child]:mb-0",
                endMark === undefined
                    ? "size-full"
                    : "has-[>p:last-child]:inline [&>p:last-child]:inline",
            )}
            animated={streaming ? STREAMING_ANIMATION : false}
            caret="circle"
            codeBlockMaxHeight={0}
            controls={CONTROLS}
            isAnimating={streaming}
            plugins={PLUGINS}
            components={COMPONENTS}
            translations={{
                close: t("common.close"),
                copied: t("common.copied"),
                copyCode: t("common.copyCode"),
                copyLink: t("common.copyLink"),
                downloadImage: t("common.downloadImage"),
                externalLinkWarning: t("common.externalLinkWarning"),
                imageNotAvailable: t("common.imageNotAvailable"),
                openExternalLink: t("common.openExternalLink"),
                openLink: t("common.openLink"),
            }}
        >
            {children}
        </Streamdown>
    );

    return (
        <CodeActionsContext value={renderCodeActions}>
            {endMark === undefined ? (
                body
            ) : (
                <div className="inline">
                    {body}
                    <span className="ml-2 whitespace-nowrap">{endMark}</span>
                </div>
            )}
        </CodeActionsContext>
    );
});
