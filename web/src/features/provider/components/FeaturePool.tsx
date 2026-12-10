import {
    Button,
    PlusIcon,
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@lemma/ui";
import { useTranslation } from "react-i18next";

import type { FeatureEntry } from "../model-features";
import { VendorBadges } from "./VendorBadges";

interface FeaturePoolProps {
    entries: FeatureEntry[];
    onMount: (entry: FeatureEntry) => void;
}

/**
 * Unmounted request features of a model as compact chips; a click mounts the
 * feature, and the tooltip shows its wire field and description.
 */
export function FeaturePool({ entries, onMount }: FeaturePoolProps) {
    const { t } = useTranslation();
    return (
        <div className="flex flex-wrap gap-1.5">
            {entries.map((entry) => {
                const label = t(`modelFeature.${entry.name}.label`);
                return (
                    <Tooltip key={entry.name}>
                        <TooltipTrigger
                            render={
                                <Button
                                    type="button"
                                    variant="outline"
                                    size="xs"
                                    aria-label={t("provider.mountFeature", {
                                        name: label,
                                    })}
                                    onClick={() => onMount(entry)}
                                />
                            }
                        >
                            <PlusIcon />
                            {label}
                            <VendorBadges vendors={entry.spec.vendors ?? []} />
                        </TooltipTrigger>
                        <TooltipContent className="flex-col items-start">
                            <code className="rounded-sm bg-background/15 px-1 font-mono">
                                {entry.spec.wire}
                            </code>
                            <span>{t(`modelFeature.${entry.name}.desc`)}</span>
                        </TooltipContent>
                    </Tooltip>
                );
            })}
        </div>
    );
}
