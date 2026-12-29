import PlusIcon from "lucide-react/icons/plus";
import { useTranslation } from "react-i18next";

import { Badge } from "@/ui/primitives/badge";
import { Button } from "@/ui/primitives/button";
import {
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui/primitives/tooltip";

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
        <div className="flex flex-wrap gap-2">
            {entries.map((entry) => {
                const label = t(`modelFeature.${entry.key}.label`);
                return (
                    <Tooltip key={entry.key}>
                        <TooltipTrigger
                            render={
                                <Button
                                    type="button"
                                    variant="outline"
                                    size="sm"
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
                            <Badge mono>{entry.wire}</Badge>
                            <span>{t(`modelFeature.${entry.key}.desc`)}</span>
                        </TooltipContent>
                    </Tooltip>
                );
            })}
        </div>
    );
}
