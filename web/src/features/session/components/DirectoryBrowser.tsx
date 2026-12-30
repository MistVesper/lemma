import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { ListDirectoriesReply } from "@/gen/wire/ListDirectoriesReply";
import { showFailureToast } from "@/store/failure-toast";
import { PaneSection } from "@/ui/composites/PaneSection";
import { Button } from "@/ui/primitives/button";
import { Skeleton } from "@/ui/primitives/skeleton";

import { listDirectories } from "../store";
import { DirectoryListing } from "./DirectoryListing";

interface DirectoryBrowserProps {
    selected: readonly string[];
    onAdd: (directory: string) => void;
}

/** One request for the directories in `path`; a new visit lists them again. */
interface Visit {
    path: string | undefined;
}

type BrowserState =
    | { status: "initialLoading"; visit: Visit }
    | { status: "initialFailed"; visit: Visit }
    | {
          status: "listed";
          /** The last request; `listing` answers it unless `navigating`. */
          visit: Visit;
          listing: ListDirectoriesReply;
          /** Whether the start place of the host lists drives. */
          startsAtDrives: boolean;
          navigating: boolean;
      };

const START: BrowserState = {
    status: "initialLoading",
    visit: { path: undefined },
};

/**
 * Walks the directories of the engine's host from its start place and adds the
 * one on screen; it shows nothing on a host that lets no start place be read. A
 * place that cannot be listed shows a toast and leaves the list as it is. On
 * Windows, going up from a drive returns to the drives.
 */
export function DirectoryBrowser({ selected, onAdd }: DirectoryBrowserProps) {
    const { t } = useTranslation();
    const [state, setState] = useState(START);
    const { visit } = state;

    useEffect(() => {
        const leaving = new AbortController();
        const list = async () => {
            try {
                const listing = await listDirectories(
                    visit.path,
                    leaving.signal,
                );
                if (!leaving.signal.aborted) {
                    setState((left) =>
                        left.visit === visit ? arrived(left, listing) : left,
                    );
                }
            } catch (error) {
                showFailureToast(error, t);
                if (!leaving.signal.aborted) {
                    setState((left) =>
                        left.visit === visit ? refused(left) : left,
                    );
                }
            }
        };
        void list();
        return () => leaving.abort();
    }, [visit, t]);

    const open = (path: string | undefined) =>
        setState((left) =>
            left.status === "listed"
                ? { ...left, visit: { path }, navigating: true }
                : { status: "initialLoading", visit: { path } },
        );

    if (
        state.status === "listed" &&
        state.listing.current === undefined &&
        state.listing.entries.length === 0
    ) {
        return null;
    }

    const renderContent = (): ReactNode => {
        switch (state.status) {
            case "initialLoading":
                return (
                    <output aria-label={t("common.loading")}>
                        <Skeleton className="h-64 w-full" />
                    </output>
                );
            case "initialFailed":
                return (
                    <Button
                        type="button"
                        variant="outline"
                        onClick={() => open(visit.path)}
                    >
                        {t("common.retry")}
                    </Button>
                );
            case "listed":
                return (
                    <DirectoryListing
                        listing={state.listing}
                        atTop={
                            state.listing.parent === undefined &&
                            (state.listing.current === undefined ||
                                !state.startsAtDrives)
                        }
                        loading={state.navigating}
                        selected={selected}
                        onOpen={open}
                        onAdd={onAdd}
                    />
                );
        }
    };

    return (
        <PaneSection
            title={t("session.hostDirectories")}
            divider="none"
        >
            {renderContent()}
        </PaneSection>
    );
}

/** `left` once its visit is answered with `listing`. */
function arrived(
    left: BrowserState,
    listing: ListDirectoriesReply,
): BrowserState {
    return {
        status: "listed",
        visit: left.visit,
        listing,
        startsAtDrives:
            listing.current === undefined ||
            (left.status === "listed" && left.startsAtDrives),
        navigating: false,
    };
}

/** `left` once its visit cannot be listed; a listing on screen stays. */
function refused(left: BrowserState): BrowserState {
    return left.status === "listed"
        ? { ...left, navigating: false }
        : { status: "initialFailed", visit: left.visit };
}
