import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";

import { listDirectories } from "@/features/session";
import type { ListDirectoriesReply } from "@/gen/wire/ListDirectoriesReply";
import { showFailureToast } from "@/store/failure-toast";
import { Button, Skeleton } from "@/ui";

import { DirectoryListing } from "./DirectoryListing";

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
 * one on screen; it shows nothing on a host that lets no start place be read. A
 * place that cannot be listed shows a toast and leaves the list as it is. On
 * Windows, going up from a drive returns to the drives.
 */
export function DirectoryBrowser({ selected, onAdd }: DirectoryBrowserProps) {
    const { t } = useTranslation();
    const headingId = useId();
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

    if (
        listing !== undefined &&
        listing.current === undefined &&
        listing.entries.length === 0
    ) {
        return null;
    }

    return (
        <section
            aria-labelledby={headingId}
            className="flex min-w-0 flex-col gap-2"
        >
            <h3
                id={headingId}
                className="text-body font-medium"
            >
                {t("session.hostDirectories")}
            </h3>
            {listing !== undefined && (
                <DirectoryListing
                    listing={listing}
                    atTop={
                        listing.parent === undefined &&
                        (listing.current === undefined || !startsAtDrives)
                    }
                    loading={loading}
                    selected={selected}
                    onOpen={open}
                    onAdd={onAdd}
                />
            )}
            {listing === undefined && loading && (
                <output aria-label={t("common.loading")}>
                    <Skeleton className="h-64 w-full" />
                </output>
            )}
            {listing === undefined && !loading && (
                <Button
                    type="button"
                    variant="outline"
                    onClick={() => open(visit.path)}
                >
                    {t("common.retry")}
                </Button>
            )}
        </section>
    );
}
