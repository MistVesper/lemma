import CopyIcon from "lucide-react/icons/copy";

import { useCopyText } from "@/ui/hooks/useCopyText";
import { DrawnCheck } from "@/ui/primitives/drawn-check";

import { IconButton } from "./IconButton";
import { IconSwap } from "./IconSwap";

/**
 * Ghost icon button that copies `text`; the icon dissolves into a drawn check
 * and the button is named `copiedLabel` for a moment, while a rejected copy
 * shows `failedLabel` as an error toast.
 */
export function CopyButton({
    text,
    label,
    copiedLabel,
    failedLabel,
}: {
    text: string;
    label: string;
    copiedLabel: string;
    failedLabel: string;
}) {
    const { copied, copy } = useCopyText(failedLabel);

    return (
        <IconButton
            label={copied ? copiedLabel : label}
            onClick={() => copy(text)}
        >
            <IconSwap
                icon={<CopyIcon />}
                alternate={<DrawnCheck key={copied ? "copied" : "copy"} />}
                swapped={copied}
            />
        </IconButton>
    );
}
