import { useTranslation } from "react-i18next";

import type { FeatureEntry } from "../model-features";
import { VendorBadges } from "./VendorBadges";

/**
 * A feature's label with its wire field and implementing vendors above a
 * one-line description.
 */
export function FeatureSummary({ entry }: { entry: FeatureEntry }) {
    const { t } = useTranslation();
    return (
        <span className="flex min-w-0 flex-col gap-0.5">
            <span className="flex flex-wrap items-center gap-1.5">
                <span className="text-body font-medium">
                    {t(`modelFeature.${entry.name}.label`)}
                </span>
                <code className="rounded-sm bg-muted px-1 font-mono text-caption font-normal text-muted-foreground">
                    {entry.spec.wire}
                </code>
                <VendorBadges vendors={entry.spec.vendors ?? []} />
            </span>
            <span className="text-small font-normal text-muted-foreground">
                {t(`modelFeature.${entry.name}.desc`)}
            </span>
        </span>
    );
}
