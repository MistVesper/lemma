import { useTranslation } from "react-i18next";

import { toFailure } from "@/rpc/errors";
import { SaveStatusPill } from "@/ui/composites/SaveStatusPill";

import { FailureLine } from "./failure-notice";
import { fieldFailure } from "./save-queue";
import type { AutoSave } from "./useAutoSave";

/**
 * The floating save status of a settings page. A failure opens its reasons,
 * each once, with a retry unless every cause names refused fields; `onRevert`
 * restores the stored values.
 */
export function AutoSaveStatus({
    autoSave: { queue, status },
    onRevert,
}: {
    autoSave: AutoSave;
    onRevert: () => void;
}) {
    const { t } = useTranslation();
    const causes = status.state === "failed" ? [...status.causes.values()] : [];
    const reasons = new Map(
        causes.map((cause) => {
            const failure = toFailure(cause);
            return [JSON.stringify(failure), failure];
        }),
    );

    return (
        <SaveStatusPill
            state={status.state}
            retryable={causes.some(
                (cause) => fieldFailure(cause) === undefined,
            )}
            onRetry={queue.retry}
            onRevert={onRevert}
        >
            {[...reasons].map(
                ([key, failure]) =>
                    failure !== undefined && (
                        <FailureLine
                            key={key}
                            failure={failure}
                            t={t}
                        />
                    ),
            )}
        </SaveStatusPill>
    );
}
