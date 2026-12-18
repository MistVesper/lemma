import { useState } from "react";
import type { KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";

import { Input, isImeComposing, XIcon } from "@/ui";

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
                    className="flex flex-wrap gap-1.5"
                >
                    {value.map((stop) => (
                        <li
                            key={stop}
                            className="flex items-center gap-0.5 rounded-sm bg-muted py-0.5 pr-0.5 pl-1.5 font-mono text-caption text-foreground"
                        >
                            {stop}
                            <button
                                type="button"
                                aria-label={t("session.removeStop", {
                                    value: stop,
                                })}
                                onClick={() =>
                                    onChange(
                                        value.filter((item) => item !== stop),
                                    )
                                }
                                className="inline-flex cursor-pointer rounded-sm p-0.5 text-muted-foreground transition-colors outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-brand/60"
                            >
                                <XIcon size={12} />
                            </button>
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
