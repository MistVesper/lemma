import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { DrawerLayout } from "@/ui/composites/DrawerLayout";
import { FollowScroll } from "@/ui/composites/FollowScroll";
import { ScrollOutline } from "@/ui/composites/ScrollOutline";
import { useFollowScroll } from "@/ui/composites/useFollowScroll";

interface StageTurn {
    id: string;
    label: string;
}

function TurnOutline({ turns }: { turns: StageTurn[] }) {
    const { t } = useTranslation();
    const { scrollIntoView } = useFollowScroll();

    return (
        <ScrollOutline
            label={t("session.outlineLabel")}
            items={turns.map(({ id, label }, index) => ({
                id,
                name: t("session.jumpToTurn", { index: index + 1 }),
                preview: label,
            }))}
            onSelect={(id) =>
                scrollIntoView(`[data-turn-id="${CSS.escape(id)}"]`)
            }
        />
    );
}

function StageComposer({ children }: { children: ReactNode }) {
    return (
        <div className="shrink-0 px-4 pb-4 md:px-6">
            <div className="mx-auto w-full max-w-192">{children}</div>
        </div>
    );
}

/**
 * Centered reading stage with a 720px text column that follows new turns, with
 * right-edge ticks that jump to each turn, the composer at the bottom, and
 * `drawer` sliding in from the right while set.
 */
export function SessionStage({
    turns,
    followTrigger,
    drawer,
    drawerId,
    onCloseDrawer,
    composer,
    children,
}: {
    turns: StageTurn[];
    followTrigger: unknown;
    drawer: ReactNode | undefined;
    drawerId: string;
    onCloseDrawer: () => void;
    composer: ReactNode;
    children: ReactNode;
}) {
    const { t } = useTranslation();

    return (
        <DrawerLayout
            drawer={drawer}
            drawerId={drawerId}
            onClose={onCloseDrawer}
        >
            <FollowScroll
                followTrigger={followTrigger}
                scrollToBottomLabel={t("session.scrollToBottom")}
                overlay={
                    drawer === undefined && turns.length > 0 ? (
                        <TurnOutline turns={turns} />
                    ) : undefined
                }
            >
                <div className="mx-auto w-full max-w-192 px-4 pt-6 pb-8 md:px-6">
                    {children}
                </div>
            </FollowScroll>
            <StageComposer>{composer}</StageComposer>
        </DrawerLayout>
    );
}
