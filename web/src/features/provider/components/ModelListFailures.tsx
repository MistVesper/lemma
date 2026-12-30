import { useTranslation } from "react-i18next";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import { FailureLine, FailureLines } from "@/store/failure-notice";

/** The failures that belong to no row of the model list, one after another. */
export function ModelListFailures({
    fetchFailure,
    addFailure,
    saveLines,
    saveDetail,
}: {
    fetchFailure: ClientFailure | undefined;
    /** Why the typed model could not be built. */
    addFailure: ClientFailure | undefined;
    /** What the last save refused outside the rows. */
    saveLines: readonly string[];
    saveDetail: string;
}) {
    const { t } = useTranslation();
    return (
        <div className="flex flex-col gap-2">
            {fetchFailure !== undefined && (
                <FailureLine
                    failure={fetchFailure}
                    t={t}
                />
            )}
            {addFailure !== undefined && (
                <FailureLine
                    failure={addFailure}
                    t={t}
                />
            )}
            {saveLines.length > 0 && (
                <FailureLines
                    lines={saveLines}
                    detail={saveDetail}
                    t={t}
                />
            )}
        </div>
    );
}
