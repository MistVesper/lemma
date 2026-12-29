import { useTranslation } from "react-i18next";

import { Badge } from "@/ui/primitives/badge";

import type { FeatureSummaryMeta } from "../model-features";
import { VendorBadges } from "./VendorBadges";

/** A capability or parameter label with its wire field and implementing vendors. */
export function FeatureSummary({ entry }: { entry: FeatureSummaryMeta }) {
    const { t } = useTranslation();
    return (
        <span className="flex min-w-0 flex-wrap items-center gap-2">
            <span className="text-body font-medium">
                {t(`modelFeature.${entry.key}.label`)}
            </span>
            <Badge mono>{entry.wire}</Badge>
            <VendorBadges vendors={entry.vendors} />
        </span>
    );
}
