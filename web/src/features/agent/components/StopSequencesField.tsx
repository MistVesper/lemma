import { useState } from "react";
import type { KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";

import { isImeComposing } from "@/ui/lib/shortcut";
import { Badge } from "@/ui/primitives/badge";
import { Input } from "@/ui/primitives/input";

interface StopSequencesFieldProps {
    label: string;
    value: string[];
    max: number;
    onChange: (value: string[]) => void;
}

/**
 * The stop strings of each turn as removable chips above an input that adds one
 * per Enter, up to `max` distinct strings.
 */
export function StopSequencesField({
    label,
    value,
    max,
    onChange,
}: StopSequencesFieldProps) {
    const { t } = useTranslation();
    const [draft, setDraft] = useState("");
    const full = value.length >= max;

    const handleKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
        if (event.key !== "Enter" || isImeComposing(event.nativeEvent)) {
            return;
        }
        event.preventDefault();
        if (draft !== "" && !value.includes(draft)) {
            onChange([...value, draft]);
        }
        setDraft("");
    };

    return (
        <div className="flex flex-col gap-2">
            {value.length > 0 && (
                <ul
                    aria-label={label}
                    className="flex flex-wrap gap-2"
                >
                    {value.map((stop) => (
                        <li
                            key={stop}
                            className="flex min-w-0"
                        >
                            <Badge
                                mono
                                removeLabel={t("session.removeStop", {
                                    value: stop,
                                })}
                                onRemove={() =>
                                    onChange(
                                        value.filter((item) => item !== stop),
                                    )
                                }
                            >
                                {stop}
                            </Badge>
                        </li>
                    ))}
                </ul>
            )}
            <Input
                aria-label={label}
                value={draft}
                disabled={full}
                placeholder={
                    full
                        ? t("session.stopsFull", { count: max })
                        : t("session.stopPlaceholder")
                }
                onChange={(event) => setDraft(event.currentTarget.value)}
                onKeyDown={handleKeyDown}
            />
        </div>
    );
}
