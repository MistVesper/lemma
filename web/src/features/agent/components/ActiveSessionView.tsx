import {
    useCallback,
    useEffect,
    useId,
    useMemo,
    useRef,
    useState,
} from "react";
import { useTranslation } from "react-i18next";

import type { ModelProviderGroup, ParamCatalogItem } from "@/features/provider";
import type { Message } from "@/gen/lemma/v1/session_pb";
import { showFailureToast } from "@/store/failure-toast";
import { PickerTrigger } from "@/ui";

import {
    resolveComposerDock,
    runningComposerStatus,
} from "../active-session-chrome";
import { settledLeafId } from "../conversation";
import type { ConversationTurn } from "../conversation";
import { messageText } from "../message-text";
import { paneParams } from "../param-surfaces";
import { countSessionPaths } from "../session-tree";
import type { TurnStep } from "../step-details";
import { useActiveSession } from "../useActiveSession";
import { useModelSelection } from "../useModelSelection";
import type { ModelSelection } from "../useModelSelection";
import { useSessionRequest } from "../useSessionRequest";
import { useSessionRightPane } from "../useSessionRightPane";
import { ActiveSessionStageBody } from "./ActiveSessionStageBody";
import { ComposerDock } from "./ComposerDock";
import { ComposerPlusMenu } from "./ComposerPlusMenu";
import { ModelPickerPopover } from "./ModelPickerPopover";
import { SessionComposer } from "./SessionComposer";
import { SessionDirectoryBadge } from "./SessionDirectoryBadge";
import { SessionRightPane } from "./SessionRightPane";
import { SessionStage } from "./SessionStage";

export interface ActiveSessionViewProps {
    sessionId: string;
    directory?: string | undefined;
    modelOptions: ModelSelection[];
    providers: ModelProviderGroup[];
    paramCatalog: readonly ParamCatalogItem[];
    onOpenProviders: () => void;
    onOpenProvider: (providerId: string) => void;
    onNewSession: () => void;
}

/**
 * Active session stage with physically isolated settled vs. live turn
 * rendering, step/code/tree right pane, rewind, regenerate, and retryable load
 * errors.
 */
export function ActiveSessionView({
    sessionId,
    directory,
    modelOptions,
    providers,
    paramCatalog,
    onOpenProviders,
    onOpenProvider,
    onNewSession,
}: ActiveSessionViewProps) {
    const { t } = useTranslation();
    const drawerId = useId();
    const session = useActiveSession(sessionId);
    const { model, selectModel } = useModelSelection(modelOptions);
    const request = useSessionRequest(
        sessionId,
        providers,
        paramCatalog,
        model,
    );
    const [modelPickerOpen, setModelPickerOpen] = useState(false);
    const [focusTrigger, setFocusTrigger] = useState(0);

    const { live, conversation } = session;
    const { settledTurns, liveTurn } = conversation;
    const streaming = live !== null;
    const pathCount = useMemo(
        () => countSessionPaths(session.messages),
        [session.messages],
    );
    const rightPane = useSessionRightPane(
        sessionId,
        conversation,
        session.messages,
        settledLeafId(session.leafId, live?.unsettled ?? []),
    );

    const runAction = useCallback(
        (promise: Promise<void>) => {
            void promise.catch((error: unknown) => showFailureToast(error, t));
        },
        [t],
    );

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

    const regenerateRef = useRef({ model, sendBranch });
    useEffect(() => {
        regenerateRef.current = { model, sendBranch };
    });

    const openStep = rightPane.openStep;
    const handleInspectStep = useCallback(
        (step: TurnStep) => openStep(step.id),
        [openStep],
    );

    const handleRegenerate = useCallback(
        (targetTurn: ConversationTurn, reply: Message) => {
            const current = regenerateRef.current;
            const selection = current.model ?? {
                providerId: reply.providerId,
                model: reply.model,
            };
            if (selection.providerId !== "" && selection.model !== "") {
                current.sendBranch(
                    selection,
                    messageText(targetTurn.userMessage),
                    targetTurn.userMessage.parentId ?? "",
                );
            }
        },
        [],
    );

    const handleSelectTreeRow = (id: string) => {
        if (streaming) {
            return;
        }
        if (
            rightPane.treeRows.some(
                (row) => row.id === id && row.kind === "question",
            )
        ) {
            session.startRewind(id);
            setFocusTrigger((count) => count + 1);
            rightPane.close();
            return;
        }
        runAction(session.switchLeaf(id));
    };

    const lastTurn = liveTurn ?? settledTurns.at(-1);
    const outlineTurns = useMemo(
        () =>
            (liveTurn === null
                ? settledTurns
                : [...settledTurns, liveTurn]
            ).map((turn) => ({
                id: turn.id,
                label: messageText(turn.userMessage),
            })),
        [settledTurns, liveTurn],
    );

    const dockState = resolveComposerDock({
        streaming,
        hasRewind: session.rewind !== null,
        lastTurn,
        model,
        onRestore: () => session.cancelRewind(),
        onRetry: sendBranch,
        onSwitchModel: () => setModelPickerOpen(true),
        onOpenProviderSettings: onOpenProvider,
        onNewSession,
    });

    return (
        <SessionStage
            turns={outlineTurns}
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
                    streaming={streaming}
                    focusTrigger={focusTrigger}
                    disabled={model === null}
                    dock={
                        dockState === undefined ? undefined : (
                            <ComposerDock state={dockState} />
                        )
                    }
                    running={runningComposerStatus(
                        live,
                        liveTurn,
                        () => runAction(session.abort()),
                        t,
                    )}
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
                                    count: pathCount,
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
            <ActiveSessionStageBody
                loadState={session.loadState}
                settledTurns={settledTurns}
                liveTurn={liveTurn}
                inspectedStepId={rightPane.inspectedStepId}
                reconnecting={live?.reconnecting === true}
                onRetryLoad={() => void session.open(sessionId)}
                onInspectStep={handleInspectStep}
                onInspectCode={rightPane.openCode}
                onRegenerate={handleRegenerate}
            />
        </SessionStage>
    );
}
