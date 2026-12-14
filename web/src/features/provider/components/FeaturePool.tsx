import { useTranslation } from "react-i18next";

import {
    Button,
    PlusIcon,
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui";

import type { ExtendedFeatureEntry } from "../model-features";
import { VendorBadges } from "./VendorBadges";

interface FeaturePoolProps {
    entries: readonly ExtendedFeatureEntry[];
    onMount: (entry: ExtendedFeatureEntry) => void;
}

/**
 * Unmounted optional web capabilities and request parameters as compact chips;
 * clicking a chip enables it on the model.
 */
export function FeaturePool({ entries, onMount }: FeaturePoolProps) {
    const { t } = useTranslation();
    return (
        <div className="flex flex-wrap gap-1.5">
            {entries.map((entry) => {
                const label = t(`modelFeature.${entry.key}.label`);
                return (
                    <Tooltip key={entry.key}>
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
                            <VendorBadges vendors={entry.vendors} />
                        </TooltipTrigger>
                        <TooltipContent className="flex-col items-start">
                            <code className="rounded-sm bg-background/15 px-1 font-mono">
                                {entry.wire}
                            </code>
                            <span>{t(`modelFeature.${entry.key}.desc`)}</span>
                        </TooltipContent>
                    </Tooltip>
                );
            })}
        </div>
    );
}
