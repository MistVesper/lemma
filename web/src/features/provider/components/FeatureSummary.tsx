import { useTranslation } from "react-i18next";

import type { FeatureSummaryMeta } from "../model-features";
import { VendorBadges } from "./VendorBadges";

/**
 * A capability or parameter label with its wire field and implementing vendors
 * above a one-line description.
 */
export function FeatureSummary({ entry }: { entry: FeatureSummaryMeta }) {
    const { t } = useTranslation();
    return (
        <span className="flex min-w-0 flex-col gap-0.5">
            <span className="flex flex-wrap items-center gap-1.5">
                <span className="text-body font-medium">
                    {t(`modelFeature.${entry.key}.label`)}
                </span>
                <code className="rounded-sm border border-border bg-fill px-1 font-mono text-caption font-normal text-text-secondary">
                    {entry.wire}
                </code>
                <VendorBadges vendors={entry.vendors} />
            </span>
            <span className="text-small font-normal text-text-secondary">
                {t(`modelFeature.${entry.key}.desc`)}
            </span>
        </span>
    );
}
