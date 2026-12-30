import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { ParamState } from "@/gen/surface/ParamState";
import type { TreeRow } from "@/gen/surface/TreeRow";

import type { RequestParam } from "../param-surfaces";
import { selectInspectedStep } from "../session-view";
import type { PaneSelection } from "../session-view";
import { stepFailure, stepVerb } from "../step-labels";
import { useActiveSessionStore } from "../store";
import { RequestParamsPane } from "./RequestParamsPane";
import { SessionTreePane } from "./SessionTreePane";
import { StepDetailPane } from "./StepDetailPane";

interface SessionRightPaneProps {
    pane: PaneSelection;
    params: readonly RequestParam[];
    onSelectTreeRow: (row: TreeRow) => void;
    onChangeParam: (name: string, state: ParamState) => void;
    onClose: () => void;
}

/**
 * The step the store inspects, following it while it streams. It keeps the last
 * step on screen once the store inspects none, while the drawer slides out.
 */
function InspectedStepPane({ onClose }: { onClose: () => void }) {
    const { t } = useTranslation();
    const inspected = useActiveSessionStore(selectInspectedStep);
    const inspectedDetail = useActiveSessionStore(
        (state) => state.inspectedDetail,
    );
    const [shown, setShown] = useState({
        step: inspected,
        detail: inspectedDetail,
    });
    if (
        inspected !== undefined &&
        (inspected !== shown.step || inspectedDetail !== shown.detail)
    ) {
        setShown({ step: inspected, detail: inspectedDetail });
    }
    const { step, detail } = shown;
    if (step === undefined) {
        return null;
    }
    return (
        <StepDetailPane
            verb={stepVerb(step.label, t)}
            title={
                step.label.case === "thinking"
                    ? t("agent.thinking")
                    : step.argument
            }
            meta={stepFailure(step, t) ?? step.via}
            detail={detail}
            running={step.state === "running"}
            warn={step.isError}
            onClose={onClose}
        />
    );
}

/**
 * Right-side inspector drawer for timeline steps, code blocks, the session
 * branch tree, and the advanced request parameters.
 */
export function SessionRightPane({
    pane,
    params,
    onSelectTreeRow,
    onChangeParam,
    onClose,
}: SessionRightPaneProps) {
    const { t } = useTranslation();

    switch (pane.mode) {
        case "step":
            return <InspectedStepPane onClose={onClose} />;
        case "code":
            return (
                <StepDetailPane
                    verb={t("agent.verbCode")}
                    title={
                        pane.language === ""
                            ? t("session.codeTitle")
                            : pane.language
                    }
                    meta={undefined}
                    detail={{
                        case: "code",
                        value: { code: pane.code, language: pane.language },
                    }}
                    running={false}
                    warn={false}
                    onClose={onClose}
                />
            );
        case "tree":
            return (
                <SessionTreePane
                    onSelectRow={onSelectTreeRow}
                    onClose={onClose}
                />
            );
        case "params":
            return (
                <RequestParamsPane
                    params={params}
                    onChange={onChangeParam}
                    onClose={onClose}
                />
            );
    }
}
