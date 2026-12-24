import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { listDirectories } from "@/features/session";
import type { ListDirectoriesReply } from "@/gen/wire/ListDirectoriesReply";
import { showFailureToast } from "@/store/failure-toast";
import { Button, ChevronUpIcon, FolderIcon, Skeleton } from "@/ui";

interface DirectoryBrowserProps {
    selected: readonly string[];
    onAdd: (directory: string) => void;
}

/** One request for the directories in `path`; a new visit lists them again. */
interface Visit {
    path: string | undefined;
}

const START: Visit = { path: undefined };

/**
 * Walks the directories of the engine's host from its start place and adds the
 * one on screen. A place that cannot be listed shows a toast and leaves the
 * list as it is. On Windows, going up from a drive returns to the drives.
 */
export function DirectoryBrowser({ selected, onAdd }: DirectoryBrowserProps) {
    const { t } = useTranslation();
    const [visit, setVisit] = useState(START);
    const [loading, setLoading] = useState(true);
    const [listing, setListing] = useState<ListDirectoriesReply | undefined>(
        undefined,
    );
    const [startsAtDrives, setStartsAtDrives] = useState(false);

    useEffect(() => {
        const leaving = new AbortController();
        const list = async () => {
            try {
                const reply = await listDirectories(visit.path, leaving.signal);
                setListing(reply);
                setStartsAtDrives(
                    (known) => known || reply.current === undefined,
                );
            } catch (error) {
                showFailureToast(error, t);
            }
            if (!leaving.signal.aborted) {
                setLoading(false);
            }
        };
        void list();
        return () => leaving.abort();
    }, [visit, t]);

    const open = (path: string | undefined) => {
        setLoading(true);
        setVisit({ path });
    };

    if (listing === undefined) {
        return loading ? (
            <output aria-label={t("common.loading")}>
                <Skeleton className="h-64 w-full" />
            </output>
        ) : (
            <Button
                type="button"
                variant="outline"
                onClick={() => open(visit.path)}
            >
                {t("common.retry")}
            </Button>
        );
    }

    const { current, parent, entries } = listing;
    const atTop =
        parent === undefined && (current === undefined || !startsAtDrives);

    return (
        <section
            aria-label={t("session.addDirectory")}
            aria-busy={loading}
            className="flex min-w-0 flex-col overflow-hidden rounded-md border border-border"
        >
            <div className="flex items-center gap-2 border-b border-border p-1.5">
                <Button
                    type="button"
                    variant="ghost"
                    size="icon-sm"
                    aria-label={t("session.parentDirectory")}
                    disabled={atTop}
                    onClick={() => open(parent)}
                >
                    <ChevronUpIcon />
                </Button>
                <span className="min-w-0 flex-1 font-mono text-caption wrap-anywhere text-muted-foreground">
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
            <div
                key={current}
                className="h-56 overflow-y-auto p-1"
            >
                {entries.map(({ name, path }) => (
                    <Button
                        key={path}
                        type="button"
                        variant="row"
                        onClick={() => open(path)}
                    >
                        <span className="shrink-0 text-subtle-foreground">
                            <FolderIcon />
                        </span>
                        <span className="min-w-0 truncate">{name}</span>
                    </Button>
                ))}
                {entries.length === 0 && (
                    <p className="px-2 py-6 text-center text-small text-muted-foreground">
                        {t("session.noSubdirectories")}
                    </p>
                )}
            </div>
        </section>
    );
}
