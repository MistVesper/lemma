import { useTranslation } from "react-i18next";

import {
    CheckIcon,
    InputGroup,
    InputGroupAddon,
    InputGroupButton,
    InputGroupInput,
    isImeComposing,
    XIcon,
} from "@/ui";

interface AddModelFieldProps {
    value: string;
    pending: boolean;
    onChange: (value: string) => void;
    onConfirm: () => void;
    onCancel: () => void;
}

const focusOnMount = (input: HTMLElement | null) => input?.focus();

/**
 * Manual model addition: the ID of a model the engine builds, confirmed with
 * Enter or the check button while the field stays open during composition. The
 * input takes focus as the field opens, and a hint shows while `pending`.
 */
export function AddModelField({
    value,
    pending,
    onChange,
    onConfirm,
    onCancel,
}: AddModelFieldProps) {
    const { t } = useTranslation();
    return (
        <div className="flex flex-col gap-1.5">
            <InputGroup>
                <InputGroupInput
                    ref={focusOnMount}
                    aria-label={t("provider.addModel")}
                    value={value}
                    onChange={(e) => onChange(e.target.value)}
                    placeholder={t("provider.modelPlaceholder")}
                    onKeyDown={(e) => {
                        if (isImeComposing(e.nativeEvent)) {
                            return;
                        }
                        if (e.key === "Enter") {
                            e.preventDefault();
                            onConfirm();
                        } else if (e.key === "Escape") {
                            onCancel();
                        }
                    }}
                />
                <InputGroupAddon align="inline-end">
                    <InputGroupButton
                        size="icon-xs"
                        aria-label={t("provider.addModel")}
                        onClick={onConfirm}
                        loading={pending}
                        disabled={value.trim() === ""}
                    >
                        <CheckIcon />
                    </InputGroupButton>
                    <InputGroupButton
                        size="icon-xs"
                        aria-label={t("common.cancel")}
                        onClick={onCancel}
                    >
                        <XIcon />
                    </InputGroupButton>
                </InputGroupAddon>
            </InputGroup>
            {pending && (
                <output className="text-small text-muted-foreground">
                    {t("provider.loadingModelMetadata")}
                </output>
            )}
        </div>
    );
}
