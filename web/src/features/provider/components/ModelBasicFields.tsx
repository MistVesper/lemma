import { useId } from "react";
import { useTranslation } from "react-i18next";

import type { Model } from "@/gen/wire/Model";
import { Input } from "@/ui/primitives/input";

import { ContextWindowField } from "./ContextWindowField";
import { EditorField } from "./EditorField";
import { ModelVendorSelect } from "./ModelVendorSelect";

interface ModelBasicFieldsProps {
    model: Model;
    baseUrl: string;
    onChange: (model: Model) => void;
}

/**
 * Editable metadata of a model draft: display name, vendor, release date, and
 * context window.
 */
export function ModelBasicFields({
    model,
    baseUrl,
    onChange,
}: ModelBasicFieldsProps) {
    const { t } = useTranslation();
    const nameField = useId();
    const vendorField = useId();
    const dateField = useId();
    const patch = (fields: Partial<Model>) => onChange({ ...model, ...fields });
    const setContextWindow = (contextWindow: number | undefined) => {
        const { contextWindow: _, ...rest } = model;
        onChange(
            contextWindow === undefined ? rest : { ...rest, contextWindow },
        );
    };
    return (
        <div className="flex flex-col gap-4">
            <div className="grid gap-4 sm:grid-cols-3">
                <EditorField
                    label={t("provider.modelName")}
                    htmlFor={nameField}
                >
                    <Input
                        id={nameField}
                        value={model.name}
                        placeholder={model.id}
                        onChange={(e) => patch({ name: e.target.value })}
                    />
                </EditorField>
                <EditorField
                    label={t("provider.modelVendor")}
                    htmlFor={vendorField}
                >
                    <ModelVendorSelect
                        id={vendorField}
                        modelId={model.id}
                        baseUrl={baseUrl}
                        vendor={model.vendor}
                        onChange={(vendor) => patch({ vendor })}
                    />
                </EditorField>
                <EditorField
                    label={t("provider.releaseDate")}
                    htmlFor={dateField}
                >
                    <Input
                        id={dateField}
                        type="date"
                        value={model.releaseDate}
                        onChange={(e) => patch({ releaseDate: e.target.value })}
                    />
                </EditorField>
            </div>
            <ContextWindowField
                value={model.contextWindow}
                onChange={setContextWindow}
            />
        </div>
    );
}
