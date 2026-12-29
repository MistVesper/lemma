import { useCallback, useEffect, useId, useRef, useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { useShallow } from "zustand/react/shallow";

import type { ModelChoice } from "@/gen/surface/ModelChoice";
import type { TreeRow } from "@/gen/surface/TreeRow";
import type { Provider } from "@/gen/wire/Provider";
import { PickerTrigger } from "@/ui/composites/PickerTrigger";
import { StatusDot } from "@/ui/primitives/status-dot";

import { visibleDock } from "../active-session-chrome";
import { paneParams } from "../param-surfaces";
import { useActiveSessionStore } from "../store";
import type { ActiveSessionState, FollowSession } from "../store";
import { useModelSelection } from "../useModelSelection";
import { useSessionRequest } from "../useSessionRequest";
import { useSessionRightPane } from "../useSessionRightPane";
import { ActiveSessionStageBody } from "./ActiveSessionStageBody";
import { ComposerDock } from "./ComposerDock";
import { ComposerPlusMenu } from "./ComposerPlusMenu";
import { ModelPickerPopover } from "./ModelPickerPopover";
import { RunBar } from "./RunBar";
import { SessionComposer } from "./SessionComposer";
import { SessionRightPane } from "./SessionRightPane";
import { SessionStage } from "./SessionStage";
import { SessionUsageIndicator } from "./SessionUsageIndicator";

export interface ActiveSessionViewProps {
    sessionId: string;
    providers: readonly Provider[];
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
    followSession,
    renderDirectoryControl,
    onOpenProviders,
    onOpenProvider,
    onNewSession,
}: ActiveSessionViewProps) {
    const { t } = useTranslation();
    const drawerId = useId();
    const {
        control,
        run,
        dock,
        pathCount,
        lastModel,
        contextTokens,
        totalUsage,
    } = useActiveSessionStore((state) => state.status);
    const outline = useOutline();
    const {
        submit,
        steer,
        stop,
        takeControl,
        selectLeaf,
        rewind,
        cancelRewind,
    } = useActiveSessionStore(useShallow(selectActions));
    const { model, selectModel } = useModelSelection(providers, lastModel);
    const request = useSessionRequest(sessionId, providers, model);
    const { turnTarget } = request;
    const [modelPickerOpen, setModelPickerOpen] = useState(false);
    const [focusTrigger, setFocusTrigger] = useState(0);
    const rightPane = useSessionRightPane();

    useEffect(() => {
        useActiveSessionStore.getState().open(sessionId, followSession);
    }, [sessionId, followSession]);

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
        if (run !== undefined || control !== "active") {
            return;
        }
        if (row.kind === "answer") {
            selectLeaf(row.id);
            return;
        }
        rewind(row.id);
        setFocusTrigger((count) => count + 1);
        rightPane.close();
    };

    const shownDock = visibleDock(dock, turnTarget !== undefined);
    const failedTurn =
        shownDock?.case === "turnFailed" ? shownDock.value : undefined;

    return (
        <SessionStage
            turns={outline}
            followTrigger={outline.at(-1)?.id ?? null}
            drawerId={drawerId}
            onCloseDrawer={rightPane.close}
            drawer={
                rightPane.pane === undefined ? undefined : (
                    <SessionRightPane
                        pane={rightPane.pane}
                        params={paneParams(
                            request.params,
                            request.webSearchMode,
                        )}
                        onSelectTreeRow={selectTreeRow}
                        onChangeParam={request.setParam}
                        onClose={rightPane.close}
                    />
                )
            }
            composer={
                <SessionComposer
                    sessionKey={sessionId}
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
                    disabled={turnTarget === undefined}
                    dock={
                        shownDock === undefined ? undefined : (
                            <ComposerDock
                                dock={shownDock}
                                retryModel={model?.model ?? ""}
                                onCancelRewind={cancelRewind}
                                onRetry={() => {
                                    if (failedTurn?.questionId !== undefined) {
                                        regenerate(failedTurn.questionId);
                                    }
                                }}
                                onSwitchModel={() => setModelPickerOpen(true)}
                                onOpenProviderSettings={() => {
                                    const failed = providerOf(
                                        providers,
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
                        control === "active"
                            ? undefined
                            : {
                                  takingControl: control === "takingControl",
                                  onTakeControl: takeControl,
                              }
                    }
                    footerStart={
                        <>
                            <ComposerPlusMenu
                                webSearchMode={request.webSearchMode}
                                builtinWebSearch={request.builtinWebSearch}
                                onWebSearchModeChange={request.setWebSearchMode}
                                paramsPane={{
                                    open: rightPane.pane?.mode === "params",
                                    onToggle: () => rightPane.toggle("params"),
                                }}
                            />
                            {renderDirectoryControl(
                                control === "active" && run === undefined,
                            )}
                            <PickerTrigger
                                label={t("session.treeButton", {
                                    count: pathCount,
                                })}
                                leading={<StatusDot tone="brand" />}
                                aria-expanded={rightPane.pane?.mode === "tree"}
                                aria-controls={
                                    rightPane.pane === undefined
                                        ? undefined
                                        : drawerId
                                }
                                onClick={() => rightPane.toggle("tree")}
                            />
                            {totalUsage !== undefined && (
                                <SessionUsageIndicator
                                    contextTokens={contextTokens}
                                    contextWindow={contextWindowOf(
                                        providers,
                                        model,
                                    )}
                                    totalUsage={totalUsage}
                                />
                            )}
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
                onInspectStep={rightPane.openStep}
                onInspectCode={rightPane.openCode}
                onRegenerate={turnTarget === undefined ? undefined : regenerate}
            />
        </SessionStage>
    );
}

/** The provider whose endpoint served `choice`, unless it was deleted. */
function providerOf(
    providers: readonly Provider[],
    choice: ModelChoice | undefined,
): Provider | undefined {
    return providers.find(({ endpoints }) =>
        endpoints.some(({ id }) => id === choice?.endpointId),
    );
}

function contextWindowOf(
    providers: readonly Provider[],
    choice: ModelChoice | null,
): number | undefined {
    return providers
        .flatMap(({ endpoints }) => endpoints)
        .find(({ id }) => id === choice?.endpointId)
        ?.models.find(({ id }) => id === choice?.model)?.contextWindow;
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
    };
}

/** The key and question of each turn, unchanged while replies stream. */
function useOutline(): { id: string; label: string }[] {
    const keys = useActiveSessionStore(
        useShallow(({ turns }) => turns.map(({ key }) => key)),
    );
    const questions = useActiveSessionStore(
        useShallow(({ turns }) => turns.map(({ question }) => question)),
    );
    return keys.map((id, index) => ({ id, label: questions[index] ?? "" }));
}
