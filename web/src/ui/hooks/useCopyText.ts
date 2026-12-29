import { useCallback, useEffect, useState } from "react";

import { toast } from "@/ui/primitives/sonner";

const COPIED_MS = 1500;

/**
 * Copies `text` to the clipboard; a rejected copy shows `failedLabel` as an
 * error toast and answers false.
 */
export async function copyText(
    text: string,
    failedLabel: string,
): Promise<boolean> {
    try {
        await navigator.clipboard.writeText(text);
        return true;
    } catch {
        toast.error(failedLabel);
        return false;
    }
}

/**
 * Copies text to the clipboard; `copied` stays true for 1.5 s after a
 * successful copy, and a rejected copy shows `failedLabel` as an error toast.
 */
export function useCopyText(failedLabel: string): {
    copied: boolean;
    copy: (text: string) => void;
} {
    const [copied, setCopied] = useState(false);

    useEffect(() => {
        if (!copied) {
            return;
        }
        const timer = window.setTimeout(() => setCopied(false), COPIED_MS);
        return () => window.clearTimeout(timer);
    }, [copied]);

    const copy = useCallback(
        (text: string) => {
            void (async () => {
                if (await copyText(text, failedLabel)) {
                    setCopied(true);
                }
            })();
        },
        [failedLabel],
    );

    return { copied, copy };
}
