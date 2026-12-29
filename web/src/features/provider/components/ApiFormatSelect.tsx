import { useTranslation } from "react-i18next";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import { Select } from "@/ui/composites/Select";

import { API_FORMAT_I18N_KEYS } from "../api-format";

interface ApiFormatSelectProps {
    id: string;
    formats: readonly ApiFormat[];
    value: ApiFormat;
    onChange: (apiFormat: ApiFormat) => void;
}

/** Select of one API format among `formats`. */
export function ApiFormatSelect({
    id,
    formats,
    value,
    onChange,
}: ApiFormatSelectProps) {
    const { t } = useTranslation();
    const items = formats.map((format) => ({
        value: format,
        label: t(API_FORMAT_I18N_KEYS[format]),
    }));

    return (
        <Select
            id={id}
            items={items}
            value={value}
            width="full"
            onValueChange={(next) => {
                if (next !== value) {
                    onChange(next);
                }
            }}
        />
    );
}
