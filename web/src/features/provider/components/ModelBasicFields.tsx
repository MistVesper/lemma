import { useId } from "react";
import { useTranslation } from "react-i18next";

import type { Model } from "@/gen/wire/Model";
import { Input, SettingsField } from "@/ui";

import { ContextWindowField } from "./ContextWindowField";
import { ModelVendorSelect } from "./ModelVendorSelect";

interface ModelBasicFieldsProps {
    model: Model;
    onChange: (model: Model) => void;
}

/**
 * Identity fields of a model draft: its fixed ID, display name, vendor, release
 * date, and context window.
 */
export function ModelBasicFields({ model, onChange }: ModelBasicFieldsProps) {
    const { t } = useTranslation();
    const idField = useId();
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
        <>
            <div className="grid gap-x-4 sm:grid-cols-2">
                <SettingsField
                    label={t("provider.modelId")}
                    htmlFor={idField}
                    description={t("provider.modelIdDesc")}
                >
                    <Input
                        id={idField}
                        value={model.id}
                        readOnly
                    />
                </SettingsField>
                <SettingsField
                    label={t("provider.modelName")}
                    htmlFor={nameField}
                    description={t("provider.modelNameDesc")}
                >
                    <Input
                        id={nameField}
                        value={model.name}
                        placeholder={model.id}
                        onChange={(e) => patch({ name: e.target.value })}
                    />
                </SettingsField>
                <SettingsField
                    label={t("provider.modelVendor")}
                    htmlFor={vendorField}
                    description={t("provider.modelVendorDesc")}
                >
                    <ModelVendorSelect
                        id={vendorField}
                        vendor={model.vendor}
                        onChange={(vendor) => patch({ vendor })}
                    />
                </SettingsField>
                <SettingsField
                    label={t("provider.releaseDate")}
                    htmlFor={dateField}
                >
                    <Input
                        id={dateField}
                        type="date"
                        value={model.releaseDate}
                        onChange={(e) => patch({ releaseDate: e.target.value })}
                    />
                </SettingsField>
            </div>
            <ContextWindowField
                value={model.contextWindow}
                onChange={setContextWindow}
            />
        </>
    );
}
