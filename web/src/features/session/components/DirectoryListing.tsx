import ChevronUpIcon from "lucide-react/icons/chevron-up";
import FolderIcon from "lucide-react/icons/folder";
import { useTranslation } from "react-i18next";

import type { ListDirectoriesReply } from "@/gen/wire/ListDirectoriesReply";
import { IconButton } from "@/ui/composites/IconButton";
import { PaneSection } from "@/ui/composites/PaneSection";
import { Button } from "@/ui/primitives/button";
import { ScrollArea } from "@/ui/primitives/scroll-area";
import { Surface } from "@/ui/primitives/surface";

interface DirectoryListingProps {
    listing: ListDirectoriesReply;
    /** Whether no place lies above the listed one. */
    atTop: boolean;
    loading: boolean;
    selected: readonly string[];
    onOpen: (path: string | undefined) => void;
    onAdd: (directory: string) => void;
}

/** One place of the engine's host: its path, the way up, and its directories. */
export function DirectoryListing({
    listing: { current, parent, entries },
    atTop,
    loading,
    selected,
    onOpen,
    onAdd,
}: DirectoryListingProps) {
    const { t } = useTranslation();
    return (
        <Surface
            variant="inset"
            render={
                <section
                    aria-label={t("session.addDirectory")}
                    aria-busy={loading}
                />
            }
            className="flex min-w-0 flex-col"
        >
            <PaneSection divider="bottom">
                <div className="flex items-center gap-2">
                    <IconButton
                        label={t("session.parentDirectory")}
                        disabled={atTop}
                        onClick={() => onOpen(parent)}
                    >
                        <ChevronUpIcon />
                    </IconButton>
                    <span className="min-w-0 flex-1 font-mono text-caption wrap-anywhere text-text-secondary">
                        {current}
                    </span>
                    <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        disabled={
                            current === undefined || selected.includes(current)
                        }
                        onClick={() => {
                            if (current !== undefined) {
                                onAdd(current);
                            }
                        }}
                    >
                        {t("session.addCurrentDirectory")}
                    </Button>
                </div>
            </PaneSection>
            <ScrollArea
                key={current}
                fade
                className="h-56"
            >
                <div className="p-1">
                    {entries.map(({ name, path }) => (
                        <Button
                            key={path}
                            type="button"
                            variant="row"
                            onClick={() => onOpen(path)}
                        >
                            <span className="shrink-0 text-text-tertiary">
                                <FolderIcon />
                            </span>
                            <span className="min-w-0 truncate">{name}</span>
                        </Button>
                    ))}
                    {entries.length === 0 && (
                        <p className="px-2 py-6 text-center text-small text-text-secondary">
                            {t("session.noSubdirectories")}
                        </p>
                    )}
                </div>
            </ScrollArea>
        </Surface>
    );
}
