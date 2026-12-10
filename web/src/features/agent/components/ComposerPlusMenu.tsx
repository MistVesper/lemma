import {
    Button,
    DropdownMenu,
    DropdownMenuCheckboxItem,
    DropdownMenuContent,
    DropdownMenuGroup,
    DropdownMenuLabel,
    DropdownMenuRadioGroup,
    DropdownMenuRadioItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
    PlusIcon,
    SlidersHorizontalIcon,
} from "@lemma/ui";
import { useTranslation } from "react-i18next";

import { WebSearchMode } from "@/gen/lemma/v1/agent_pb";

interface ComposerPlusMenuProps {
    webSearchMode: WebSearchMode;
    builtinWebSearch: boolean;
    onWebSearchModeChange: (mode: WebSearchMode) => void;
    paramsPane?: { open: boolean; onToggle: () => void } | undefined;
}

/**
 * The composer's `+` menu: the session's web search and fetch mode, whose
 * built-in option needs a model that mounts built-in search, and the switch of
 * the advanced parameter pane when the session has one.
 */
export function ComposerPlusMenu({
    webSearchMode,
    builtinWebSearch,
    onWebSearchModeChange,
    paramsPane,
}: ComposerPlusMenuProps) {
    const { t } = useTranslation();
    return (
        <DropdownMenu>
            <DropdownMenuTrigger
                render={
                    <Button
                        type="button"
                        variant="ghost"
                        size="icon-sm"
                        aria-label={t("session.composerMenu")}
                    />
                }
            >
                <PlusIcon />
            </DropdownMenuTrigger>
            <DropdownMenuContent
                side="top"
                className="w-64"
            >
                <DropdownMenuGroup>
                    <DropdownMenuLabel>
                        {t("session.webSearch")}
                    </DropdownMenuLabel>
                    <DropdownMenuRadioGroup
                        value={webSearchMode}
                        onValueChange={(mode: WebSearchMode) =>
                            onWebSearchModeChange(mode)
                        }
                    >
                        <DropdownMenuRadioItem
                            value={WebSearchMode.OFF}
                            closeOnClick
                        >
                            {t("session.webSearchOff")}
                        </DropdownMenuRadioItem>
                        <DropdownMenuRadioItem
                            value={WebSearchMode.BUILTIN}
                            disabled={!builtinWebSearch}
                            closeOnClick
                        >
                            {t("session.webSearchBuiltin")}
                        </DropdownMenuRadioItem>
                        <DropdownMenuRadioItem
                            value={WebSearchMode.TOOL}
                            closeOnClick
                        >
                            {t("session.webSearchTool")}
                        </DropdownMenuRadioItem>
                    </DropdownMenuRadioGroup>
                    {!builtinWebSearch && (
                        <p className="px-2 pb-1.5 text-caption text-subtle-foreground">
                            {t("session.webSearchBuiltinUnavailable")}
                        </p>
                    )}
                </DropdownMenuGroup>
                {paramsPane !== undefined && (
                    <>
                        <DropdownMenuSeparator />
                        <DropdownMenuCheckboxItem
                            checked={paramsPane.open}
                            onCheckedChange={paramsPane.onToggle}
                            closeOnClick
                        >
                            <SlidersHorizontalIcon />
                            {t("session.requestParams")}
                        </DropdownMenuCheckboxItem>
                    </>
                )}
            </DropdownMenuContent>
        </DropdownMenu>
    );
}
