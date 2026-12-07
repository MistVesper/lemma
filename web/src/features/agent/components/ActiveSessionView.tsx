import { PickerTrigger, toast } from "@lemma/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";

import { errorText } from "@/i18n/error-text";

import { groupTurns } from "../active-path";
import {
    resolveComposerDock,
    runningComposerStatus,
} from "../active-session-chrome";
import { buildSessionTree } from "../session-tree";
import { useActiveSession } from "../useActiveSession";
import { useModelSelection } from "../useModelSelection";
import type { ModelSelection } from "../useModelSelection";
import { useSessionRightPane } from "../useSessionRightPane";
import { ComposerDock } from "./ComposerDock";
import { SessionComposer } from "./SessionComposer";
import type { SessionProviderGroup } from "./SessionComposer";
import { SessionDirectoryBadge } from "./SessionDirectoryBadge";
import { SessionRightPane } from "./SessionRightPane";
import { SessionStage } from "./SessionStage";
import { TurnView } from "./TurnView";

export interface ActiveSessionViewProps {
    sessionId: string;
    directory?: string | undefined;
    modelOptions: ModelSelection[];
    providers: SessionProviderGroup[];
    onOpenProviders: () => void;
}

/**
 * Active session stage with turns, step/code/tree right pane, rewind,
 * regenerate, and error retry.
 */
export function ActiveSessionView({
    sessionId,
    directory,
    modelOptions,
    providers,
    onOpenProviders,
}: ActiveSessionViewProps) {
    const { t } = useTranslation();
    const drawerId = useId();
    const session = useActiveSession(sessionId);
    const { model, selectModel } = useModelSelection(modelOptions);
    const [modelPickerOpen, setModelPickerOpen] = useState(false);
    const [focusTrigger, setFocusTrigger] = useState(0);

    const turns = groupTurns(session.items);
    const tree = buildSessionTree(session.treeMessages, session.leafId);
    const rightPane = useSessionRightPane(sessionId, turns, tree);

    const runAction = (promise: Promise<void>) => {
        void promise.catch((error: unknown) =>
            toast.error(errorText(error, t)),
        );
    };
    const sendBranch = (
        providerId: string,
        selectedModel: string,
        content: string,
        explicitParentId?: string,
    ) =>
        runAction(
            session.send(providerId, selectedModel, content, explicitParentId),
        );

    const handleSelectTreeRow = (id: string) => {
        if (session.streaming) {
            return;
        }
        if (tree.rows.some((row) => row.id === id && row.kind === "question")) {
            session.startRewind(id);
            setFocusTrigger((count) => count + 1);
            rightPane.close();
            return;
        }
        runAction(session.switchLeaf(id));
    };

    const lastTurn = turns.at(-1);
    const dockState = resolveComposerDock({
        streaming: session.streaming,
        hasRewind: session.rewind !== null,
        lastTurn,
        model,
        onRestore: () => session.cancelRewind(),
        onRetry: sendBranch,
        onSwitchModel: () => setModelPickerOpen(true),
    });

    return (
        <SessionStage
            turns={turns.map((turn) => ({
                id: turn.id,
                label: turn.userMessage.content,
            }))}
            followTrigger={lastTurn?.id ?? null}
            drawerId={drawerId}
            onCloseDrawer={rightPane.close}
            drawer={
                rightPane.activePane === undefined ? undefined : (
                    <SessionRightPane
                        pane={rightPane.activePane}
                        onSelectTreeRow={handleSelectTreeRow}
                        onSaveLabel={(id, label) =>
                            runAction(session.labelMessage(id, label))
                        }
                        onClose={rightPane.close}
                    />
                )
            }
            composer={
                <SessionComposer
                    sessionKey={sessionId}
                    onSubmit={
                        model === null
                            ? undefined
                            : (text) =>
                                  sendBranch(
                                      model.providerId,
                                      model.model,
                                      text,
                                  )
                    }
                    onSteer={
                        model === null
                            ? undefined
                            : (text) =>
                                  runAction(
                                      session.steer(
                                          model.providerId,
                                          model.model,
                                          text,
                                      ),
                                  )
                    }
                    streaming={session.streaming}
                    focusTrigger={focusTrigger}
                    model={model}
                    providers={providers}
                    modelPickerOpen={modelPickerOpen}
                    onModelPickerOpenChange={setModelPickerOpen}
                    onSelectModel={selectModel}
                    onOpenProviders={onOpenProviders}
                    dock={
                        dockState === undefined ? undefined : (
                            <ComposerDock state={dockState} />
                        )
                    }
                    running={runningComposerStatus(session, t)}
                    directorySlot={
                        directory === undefined ? null : (
                            <SessionDirectoryBadge directory={directory} />
                        )
                    }
                    trailingFooter={
                        <PickerTrigger
                            label={t("session.treeButton", {
                                count: tree.pathCount,
                            })}
                            leading={
                                <span className="size-1.5 rounded-full bg-brand" />
                            }
                            aria-expanded={rightPane.isTreeOpen}
                            aria-controls={
                                rightPane.activePane === undefined
                                    ? undefined
                                    : drawerId
                            }
                            onClick={rightPane.toggleTree}
                        />
                    }
                />
            }
        >
            <div className="flex flex-col gap-6">
                {turns.map((turn) => (
                    <TurnView
                        key={turn.id}
                        turn={turn}
                        activePaneStepId={rightPane.inspectedStepId}
                        streaming={session.streaming}
                        onInspectStep={(step) => rightPane.openStep(step.id)}
                        onInspectCode={rightPane.openCode}
                        onRegenerate={(targetTurn, reply) => {
                            const p = model?.providerId ?? reply.providerId;
                            const m = model?.model ?? reply.model;
                            if (p !== "" && m !== "") {
                                sendBranch(
                                    p,
                                    m,
                                    targetTurn.userMessage.content,
                                    targetTurn.userMessage.parentId ?? "",
                                );
                            }
                        }}
                    />
                ))}
                {session.reconnectingOffset !== null && (
                    <p className="text-small text-warning">
                        {t("agent.reconnecting", {
                            offset: session.reconnectingOffset,
                        })}
                    </p>
                )}
            </div>
        </SessionStage>
    );
}
