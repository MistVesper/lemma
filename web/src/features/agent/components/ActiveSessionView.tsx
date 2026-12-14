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
import { errorText } from "@/i18n/error-text";
import { PickerTrigger, toast } from "@/ui";

import type { ConversationTurn } from "../active-path";
import {
    resolveComposerDock,
    runningComposerStatus,
} from "../active-session-chrome";
import { paneParams } from "../param-surfaces";
import { countSessionPaths } from "../session-tree";
import type { TurnStep } from "../step-details";
import type { UiMessage } from "../ui-message";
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

    const pathCount = useMemo(
        () => countSessionPaths(session.treeMessages),
        [session.treeMessages],
    );
    const rightPane = useSessionRightPane(
        sessionId,
        session.settledTurns,
        session.liveTurn,
        session.treeMessages,
        session.leafId,
    );

    const runAction = useCallback(
        (promise: Promise<void>) => {
            void promise.catch((error: unknown) =>
                toast.error(errorText(error, t)),
            );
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
        (targetTurn: ConversationTurn, reply: UiMessage) => {
            const current = regenerateRef.current;
            const selection = current.model ?? {
                providerId: reply.providerId,
                model: reply.model,
            };
            if (selection.providerId !== "" && selection.model !== "") {
                current.sendBranch(
                    selection,
                    targetTurn.userMessage.content,
                    targetTurn.userMessage.parentId ?? "",
                );
            }
        },
        [],
    );

    const handleSelectTreeRow = (id: string) => {
        if (session.streaming) {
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

    const lastTurn = session.liveTurn ?? session.settledTurns.at(-1);
    const outlineTurns = useMemo(() => {
        const base = session.settledTurns.map((turn) => ({
            id: turn.id,
            label: turn.userMessage.content,
        }));
        return session.liveTurn === null
            ? base
            : [
                  ...base,
                  {
                      id: session.liveTurn.id,
                      label: session.liveTurn.userMessage.content,
                  },
              ];
    }, [session.settledTurns, session.liveTurn]);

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
                    streaming={session.streaming}
                    focusTrigger={focusTrigger}
                    disabled={model === null}
                    dock={
                        dockState === undefined ? undefined : (
                            <ComposerDock state={dockState} />
                        )
                    }
                    running={runningComposerStatus(
                        session,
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
                settledTurns={session.settledTurns}
                liveTurn={session.liveTurn}
                inspectedStepId={rightPane.inspectedStepId}
                streaming={session.streaming}
                reconnecting={session.reconnecting}
                onRetryLoad={() => void session.open(sessionId)}
                onInspectStep={handleInspectStep}
                onInspectCode={rightPane.openCode}
                onRegenerate={handleRegenerate}
            />
        </SessionStage>
    );
}
