import WrapTextIcon from "lucide-react/icons/text-wrap";
import { createContext, useContext, useMemo, useState } from "react";
import type { ReactNode } from "react";
import { Streamdown, CodeBlock as StreamdownCodeBlock } from "streamdown";

import { codeHighlighter } from "@/ui/lib/code-highlighter";
import { Button } from "@/ui/primitives/button";
import {
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui/primitives/tooltip";

const PLUGINS = { code: codeHighlighter };
const COMPONENTS = { code: HostedBlock };
const EMPTY_FENCE = "```\n```";

const HostedBlockContext = createContext<ReactNode>(undefined);

/**
 * A highlighted, line-numbered code block outside Markdown at its full height,
 * with `actions` and a line-wrap toggle labeled `wrapLabel` in its header.
 * Streamdown exports no provider for the plugin that highlights code, so an
 * empty fence hosts the block.
 */
export function CodeBlock({
    code,
    language,
    actions,
    wrapLabel,
}: {
    code: string;
    language: string;
    actions: ReactNode;
    wrapLabel: string;
}) {
    const [wrapped, setWrapped] = useState(false);

    const block = useMemo(
        () => (
            <StreamdownCodeBlock
                code={code}
                language={language}
                lineNumbers
            >
                <Tooltip>
                    <TooltipTrigger
                        render={
                            <Button
                                type="button"
                                variant="ghost"
                                size="icon-sm"
                                aria-label={wrapLabel}
                                aria-pressed={wrapped}
                                className="aria-pressed:text-text"
                                onClick={() => setWrapped(!wrapped)}
                            />
                        }
                    >
                        <WrapTextIcon />
                    </TooltipTrigger>
                    <TooltipContent>{wrapLabel}</TooltipContent>
                </Tooltip>
                {actions}
            </StreamdownCodeBlock>
        ),
        [actions, code, language, wrapLabel, wrapped],
    );

    return (
        <div
            data-slot="code-block"
            data-wrapped={wrapped ? "" : undefined}
        >
            <HostedBlockContext value={block}>
                <Streamdown
                    mode="static"
                    codeBlockMaxHeight={0}
                    components={COMPONENTS}
                    plugins={PLUGINS}
                >
                    {EMPTY_FENCE}
                </Streamdown>
            </HostedBlockContext>
        </div>
    );
}

function HostedBlock() {
    return useContext(HostedBlockContext);
}
