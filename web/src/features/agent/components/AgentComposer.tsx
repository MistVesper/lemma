import { useState } from "react";
import type { ReactNode } from "react";

import type { ModelChoice } from "@/gen/surface/ModelChoice";
import type { ParamState } from "@/gen/surface/ParamState";
import type { Provider } from "@/gen/wire/Provider";
import type { WebSearchMode } from "@/gen/wire/WebSearchMode";

import type { RequestParam } from "../param-surfaces";
import type { ComposerLock } from "./ComposerLockOverlay";
import { ComposerPlusMenu } from "./ComposerPlusMenu";
import { ModelPickerPopover } from "./ModelPickerPopover";
import { SessionComposer } from "./SessionComposer";

interface AgentRequestControls {
    webSearchMode: WebSearchMode;
    builtinWebSearch: boolean;
    params: readonly RequestParam[];
    setWebSearchMode: (mode: WebSearchMode) => void;
    setParam: (name: string, state: ParamState) => void;
}

interface AgentComposerProps {
    sessionKey: string;
    providers: readonly Provider[];
    model: ModelChoice | null;
    onSelectModel: (choice: ModelChoice) => void;
    request: AgentRequestControls;
    onOpenProviders: () => void;
    onSubmit?: ((trimmedText: string) => void) | undefined;
    onSteer?: ((trimmedText: string) => void) | undefined;
    streaming: boolean;
    focusTrigger?: number | undefined;
    disabled: boolean;
    dock?: ReactNode;
    runBar?: ReactNode;
    lock?: ComposerLock | undefined;
    paramsPane?: { open: boolean; onToggle: () => void } | undefined;
    footerControls: ReactNode;
    modelPickerOpen?: boolean | undefined;
    onModelPickerOpenChange?: ((open: boolean) => void) | undefined;
}

/**
 * Composes `SessionComposer` with `ComposerPlusMenu` and `ModelPickerPopover`.
 * Manages `ModelPickerPopover` open state internally unless controlled via
 * `modelPickerOpen` and `onModelPickerOpenChange`.
 */
export function AgentComposer({
    sessionKey,
    providers,
    model,
    onSelectModel,
    request,
    onOpenProviders,
    onSubmit,
    onSteer,
    streaming,
    focusTrigger,
    disabled,
    dock,
    runBar,
    lock,
    paramsPane,
    footerControls,
    modelPickerOpen,
    onModelPickerOpenChange,
}: AgentComposerProps) {
    const [uncontrolledOpen, setUncontrolledOpen] = useState(false);
    const pickerOpen = modelPickerOpen ?? uncontrolledOpen;
    const handlePickerOpenChange = (nextOpen: boolean) => {
        if (modelPickerOpen === undefined) {
            setUncontrolledOpen(nextOpen);
        }
        onModelPickerOpenChange?.(nextOpen);
    };

    return (
        <SessionComposer
            sessionKey={sessionKey}
            onSubmit={onSubmit}
            onSteer={onSteer}
            streaming={streaming}
            focusTrigger={focusTrigger}
            disabled={disabled}
            dock={dock}
            runBar={runBar}
            lock={lock}
            footerStart={
                <>
                    <ComposerPlusMenu
                        webSearchMode={request.webSearchMode}
                        builtinWebSearch={request.builtinWebSearch}
                        onWebSearchModeChange={request.setWebSearchMode}
                        paramsPane={paramsPane}
                    />
                    {footerControls}
                </>
            }
            modelControl={
                <ModelPickerPopover
                    open={pickerOpen}
                    onOpenChange={handlePickerOpenChange}
                    model={model}
                    providers={providers}
                    params={request.params}
                    onSelectModel={onSelectModel}
                    onChangeParam={request.setParam}
                    onOpenProviders={onOpenProviders}
                />
            }
        />
    );
}
