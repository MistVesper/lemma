import { useTranslation } from "react-i18next";

import type { ResolvedVendor } from "@/gen/surface/ResolvedVendor";
import { TruncatedText } from "@/ui/composites/TruncatedText";
import { WirePath } from "@/ui/composites/WirePath";

import type { FeatureMeta } from "../model-features";
import { VendorBadges } from "./VendorBadges";

interface FeatureDetailsProps {
    entry: FeatureMeta;
    currentVendor: ResolvedVendor | undefined;
    /** Shows what the field does between its name and its request path. */
    described: boolean;
}

/** Name, vendor scope, and request path of a capability or parameter. */
export function FeatureDetails({
    entry,
    currentVendor,
    described,
}: FeatureDetailsProps) {
    const { t } = useTranslation();
    return (
        <span className="flex min-w-0 flex-col items-start gap-1">
            <span className="flex max-w-full flex-wrap items-center gap-x-2 gap-y-1">
                <span className="text-body font-medium">
                    {t(`modelFeature.${entry.key}.label`)}
                </span>
                <VendorBadges
                    scope={entry.scope}
                    currentVendor={currentVendor}
                />
            </span>
            {described && (
                <span className="max-w-full text-caption text-text-tertiary">
                    <TruncatedText>
                        {t(`modelFeature.${entry.key}.desc`)}
                    </TruncatedText>
                </span>
            )}
            <WirePath path={entry.wire} />
        </span>
    );
}
