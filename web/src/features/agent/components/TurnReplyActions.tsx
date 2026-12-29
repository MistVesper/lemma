import RefreshCwIcon from "lucide-react/icons/refresh-cw";
import { useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { CopyButton } from "@/ui/composites/CopyButton";
import { IconButton } from "@/ui/composites/IconButton";
import { SpinOnce } from "@/ui/primitives/spin-once";

import { useActiveSessionStore } from "../store";

function RegenerateButton({ onRegenerate }: { onRegenerate: () => void }) {
    const { t } = useTranslation();
    const [spins, setSpins] = useState(0);
    const disabled = useActiveSessionStore(
        ({ status }) => status.run !== undefined || status.control !== "active",
    );

    return (
        <IconButton
            label={t("session.regenerate")}
            disabled={disabled}
            onClick={() => {
                setSpins((count) => count + 1);
                onRegenerate();
            }}
        >
            <SpinOnce turns={spins}>
                <RefreshCwIcon />
            </SpinOnce>
        </IconButton>
    );
}

/**
 * Actions of a settled reply: copy, regenerate (its icon spins once per click,
 * and it stays disabled while the session runs or another client may be writing
 * in it), and `meta`. Only the regenerate button follows the session status, so
 * turns keep their rendering when it changes.
 */
export function TurnReplyActions({
    text,
    meta,
    onRegenerate,
}: {
    text: string;
    meta: ReactNode;
    onRegenerate: (() => void) | undefined;
}) {
    const { t } = useTranslation();

    return (
        <>
            {text !== "" && (
                <CopyButton
                    text={text}
                    label={t("common.copy")}
                    copiedLabel={t("common.copied")}
                    failedLabel={t("common.copyFailed")}
                />
            )}
            {onRegenerate !== undefined && (
                <RegenerateButton onRegenerate={onRegenerate} />
            )}
            {meta}
        </>
    );
}
