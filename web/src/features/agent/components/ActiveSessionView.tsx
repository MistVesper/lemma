import { PickerTrigger, toast } from "@lemma/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";

import type { ModelProviderGroup } from "@/features/provider";
import { errorText } from "@/i18n/error-text";

import { groupTurns } from "../active-path";
import {
    resolveComposerDock,
    runningComposerStatus,
} from "../active-session-chrome";
import { paneParams } from "../param-surfaces";
import { buildSessionTree } from "../session-tree";
import { useActiveSession } from "../useActiveSession";
import { useModelSelection } from "../useModelSelection";
import type { ModelSelection } from "../useModelSelection";
import { useSessionRequest } from "../useSessionRequest";
import { useSessionRightPane } from "../useSessionRightPane";
import { ComposerDock } from "./ComposerDock";
import { ComposerPlusMenu } from "./ComposerPlusMenu";
import { ModelPickerPopover } from "./ModelPickerPopover";
import { SessionComposer } from "./SessionComposer";
import { SessionDirectoryBadge } from "./SessionDirectoryBadge";
import { SessionRightPane } from "./SessionRightPane";
import { SessionStage } from "./SessionStage";
import { TurnView } from "./TurnView";

export interface ActiveSessionViewProps {
    sessionId: string;
    directory?: string | undefined;
    modelOptions: ModelSelection[];
    providers: ModelProviderGroup[];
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
    const request = useSessionRequest(sessionId, providers, model);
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
        selection: ModelSelection,
        content: string,
        explicitParentId?: string,
    ) =>
        runAction(
            session.send(
                request.turnTarget(selection),
                content,
                explicitParentId,
            ),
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
                        params={paneParams(
                            request.params,
                            request.webSearchMode,
                        )}
                        onSelectTreeRow={handleSelectTreeRow}
                        onSaveLabel={(id, label) =>
                            runAction(session.labelMessage(id, label))
                        }
                        onChangeParam={request.setParam}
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
                            : (text) => sendBranch(model, text)
                    }
                    onSteer={
                        model === null
                            ? undefined
                            : (text) =>
                                  runAction(
                                      session.steer(
                                          request.turnTarget(model),
                                          text,
                                      ),
                                  )
                    }
                    streaming={session.streaming}
                    focusTrigger={focusTrigger}
                    disabled={model === null}
                    dock={
                        dockState === undefined ? undefined : (
                            <ComposerDock state={dockState} />
                        )
                    }
                    running={runningComposerStatus(session, t)}
                    footerStart={
                        <>
                            <ComposerPlusMenu
                                webSearchMode={request.webSearchMode}
                                builtinWebSearch={request.builtinWebSearch}
                                onWebSearchModeChange={request.setWebSearchMode}
                                paramsPane={{
                                    open: rightPane.isParamsOpen,
                                    onToggle: rightPane.toggleParams,
                                }}
                            />
                            {directory !== undefined && (
                                <SessionDirectoryBadge directory={directory} />
                            )}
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
                        </>
                    }
                    modelControl={
                        <ModelPickerPopover
                            open={modelPickerOpen}
                            onOpenChange={setModelPickerOpen}
                            model={model}
                            providers={providers}
                            params={request.params}
                            onSelectModel={selectModel}
                            onChangeParam={request.setParam}
                            onOpenProviders={onOpenProviders}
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
                            const selection = model ?? {
                                providerId: reply.providerId,
                                model: reply.model,
                            };
                            if (
                                selection.providerId !== "" &&
                                selection.model !== ""
                            ) {
                                sendBranch(
                                    selection,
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
