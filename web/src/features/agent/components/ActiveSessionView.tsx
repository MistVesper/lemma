import { useCallback, useEffect, useId, useRef, useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { useShallow } from "zustand/react/shallow";

import type { TreeRow } from "@/gen/surface/TreeRow";
import type { ModelChoice } from "@/gen/wire/ModelChoice";
import type { Provider } from "@/gen/wire/Provider";
import type { Loadable } from "@/store/loaded-hook";
import { PickerTrigger } from "@/ui/composites/PickerTrigger";
import { isShortcutIgnored } from "@/ui/lib/shortcut";
import { StatusDot } from "@/ui/primitives/status-dot";

import { visibleDock } from "../active-session-chrome";
import type {
    ActiveSessionState,
    FollowSession,
} from "../active-session-state";
import {
    contextWindowOf,
    offeredProviders,
    providerOf,
} from "../offered-models";
import { paneParams } from "../param-surfaces";
import { selectVisibleRightPane } from "../session-view";
import { useActiveSessionStore } from "../store";
import { useModelSelection } from "../useModelSelection";
import { useSessionOutline } from "../useSessionOutline";
import { useSessionRequest } from "../useSessionRequest";
import { ActiveSessionStageBody } from "./ActiveSessionStageBody";
import { AgentComposer } from "./AgentComposer";
import { ComposerDock } from "./ComposerDock";
import { RunBar } from "./RunBar";
import { SessionRightPane } from "./SessionRightPane";
import { SessionStage } from "./SessionStage";
import { SessionUsageIndicator } from "./SessionUsageIndicator";

interface ActiveSessionViewProps {
    sessionId: string;
    providers: Loadable<readonly Provider[]>;
    defaultModel: ModelChoice | undefined;
    onRetryProviders: () => void;
    followSession: FollowSession;
    renderDirectoryControl: (editable: boolean) => ReactNode;
    onOpenProviders: () => void;
    onOpenProvider: (providerId: string) => void;
    onNewSession: () => void;
}

/**
 * Stage of one open session: its turns, the composer with its status and dock,
 * and the step, code, tree, and parameter pane. It subscribes to the session
 * status and the questions alone; `ActiveSessionStageBody` follows the streamed
 * turns, so their frames never render the composer.
 */
export function ActiveSessionView({
    sessionId,
    providers,
    defaultModel,
    onRetryProviders,
    followSession,
    renderDirectoryControl,
    onOpenProviders,
    onOpenProvider,
    onNewSession,
}: ActiveSessionViewProps) {
    const { t } = useTranslation();
    const drawerId = useId();
    const {
        phase,
        control,
        edit,
        run,
        dock,
        pathCount,
        lastModel,
        contextTokens,
        totalUsage,
    } = useActiveSessionStore((state) => state.status);
    const outline = useSessionOutline();
    const {
        submit,
        steer,
        stop,
        takeControl,
        selectLeaf,
        rewind,
        cancelRewind,
        openStep,
        openCode,
        togglePane,
        closePane,
    } = useActiveSessionStore(useShallow(selectActions));
    const openSessionPicked = useActiveSessionStore(
        (state) => state.openSessionPicked,
    );
    const setOpenSessionPicked = useActiveSessionStore(
        (state) => state.setOpenSessionPicked,
    );
    const offered = offeredProviders(providers);
    const { model, selectModel } = useModelSelection(
        offered,
        lastModel,
        defaultModel,
        openSessionPicked,
        setOpenSessionPicked,
    );
    const request = useSessionRequest(sessionId, offered, model);
    const { turnTarget } = request;
    const isReady = phase.case === "ready";
    const canEdit = edit.case === "available";
    const [modelPickerOpen, setModelPickerOpen] = useState(false);
    const [focusTrigger, setFocusTrigger] = useState(0);
    const rightPane = useActiveSessionStore(selectVisibleRightPane);

    useEffect(() => {
        useActiveSessionStore.getState().open(sessionId, followSession);
    }, [sessionId, followSession]);

    useEffect(() => {
        const handleKeyDown = (event: KeyboardEvent) => {
            if (
                !isShortcutIgnored(event) &&
                (event.metaKey || event.ctrlKey) &&
                !event.altKey &&
                !event.shiftKey &&
                event.key.toLowerCase() === "k"
            ) {
                event.preventDefault();
                togglePane("tree");
            }
        };
        window.addEventListener("keydown", handleKeyDown);
        return () => window.removeEventListener("keydown", handleKeyDown);
    }, [togglePane]);

    const turnTargetRef = useRef(turnTarget);
    useEffect(() => {
        turnTargetRef.current = turnTarget;
    });
    const regenerate = useCallback((questionId: string) => {
        const target = turnTargetRef.current?.();
        if (target !== undefined) {
            useActiveSessionStore.getState().regenerate(questionId, target);
        }
    }, []);

    const selectTreeRow = (row: TreeRow) => {
        if (!canEdit) {
            return;
        }
        if (row.kind === "answer") {
            selectLeaf(row.id);
            return;
        }
        rewind(row.id);
        setFocusTrigger((count) => count + 1);
        closePane();
    };

    const shownDock = visibleDock(dock, {
        retry: turnTarget !== undefined,
        switchModel: providers.status === "ready",
    });
    const failedTurn =
        shownDock?.case === "turnFailed" ? shownDock.value : undefined;

    return (
        <SessionStage
            turns={outline}
            followTrigger={outline.at(-1)?.id ?? null}
            drawerId={drawerId}
            onCloseDrawer={closePane}
            drawer={
                rightPane === undefined ? undefined : (
                    <SessionRightPane
                        pane={rightPane}
                        params={paneParams(
                            request.params,
                            request.webSearchMode,
                        )}
                        onSelectTreeRow={selectTreeRow}
                        onChangeParam={request.setParam}
                        onClose={closePane}
                    />
                )
            }
            composer={
                <AgentComposer
                    sessionKey={sessionId}
                    providers={providers}
                    onRetryProviders={onRetryProviders}
                    model={model}
                    onSelectModel={selectModel}
                    request={request}
                    onOpenProviders={onOpenProviders}
                    onSubmit={
                        turnTarget === undefined
                            ? undefined
                            : (text) => submit(text, turnTarget())
                    }
                    onSteer={
                        turnTarget === undefined
                            ? undefined
                            : (text) => steer(text, turnTarget())
                    }
                    streaming={run !== undefined}
                    focusTrigger={focusTrigger}
                    disabled={turnTarget === undefined || !isReady}
                    dock={
                        shownDock === undefined ? undefined : (
                            <ComposerDock
                                dock={shownDock}
                                retryModel={model?.model}
                                onCancelRewind={cancelRewind}
                                onRetry={() => {
                                    if (failedTurn?.questionId !== undefined) {
                                        regenerate(failedTurn.questionId);
                                    }
                                }}
                                onSwitchModel={() => setModelPickerOpen(true)}
                                onOpenProviderSettings={() => {
                                    const failed = providerOf(
                                        offered,
                                        failedTurn?.model,
                                    );
                                    if (failed === undefined) {
                                        onOpenProviders();
                                    } else {
                                        onOpenProvider(failed.id);
                                    }
                                }}
                                onNewSession={onNewSession}
                            />
                        )
                    }
                    runBar={
                        run === undefined ? undefined : (
                            <RunBar
                                run={run}
                                onStop={stop}
                            />
                        )
                    }
                    lock={
                        isReady && control !== "active"
                            ? {
                                  takingControl: control === "takingControl",
                                  onTakeControl: takeControl,
                              }
                            : undefined
                    }
                    paramsPane={{
                        open: rightPane?.mode === "params",
                        onToggle: () => togglePane("params"),
                    }}
                    footerControls={
                        <>
                            {renderDirectoryControl(canEdit)}
                            <PickerTrigger
                                label={t("session.treeButton", {
                                    count: pathCount,
                                })}
                                leading={<StatusDot tone="brand" />}
                                aria-expanded={rightPane?.mode === "tree"}
                                aria-controls={
                                    rightPane === undefined
                                        ? undefined
                                        : drawerId
                                }
                                onClick={() => togglePane("tree")}
                            />
                            {totalUsage !== undefined && (
                                <SessionUsageIndicator
                                    contextTokens={contextTokens}
                                    contextWindow={contextWindowOf(
                                        offered,
                                        model,
                                    )}
                                    totalUsage={totalUsage}
                                />
                            )}
                        </>
                    }
                    modelPickerOpen={modelPickerOpen}
                    onModelPickerOpenChange={setModelPickerOpen}
                />
            }
        >
            <ActiveSessionStageBody
                onInspectStep={openStep}
                onInspectCode={openCode}
                onRegenerate={turnTarget === undefined ? undefined : regenerate}
            />
        </SessionStage>
    );
}

function selectActions(state: ActiveSessionState) {
    return {
        submit: state.submit,
        steer: state.steer,
        stop: state.stop,
        takeControl: state.takeControl,
        selectLeaf: state.selectLeaf,
        rewind: state.rewind,
        cancelRewind: state.cancelRewind,
        openStep: state.openStep,
        openCode: state.openCode,
        togglePane: state.togglePane,
        closePane: state.closePane,
    };
}
