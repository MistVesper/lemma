import { useTranslation } from "react-i18next";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
} from "@/ui/primitives/select";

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
            items={items}
            value={value}
            onValueChange={(next) => {
                if (next !== null && next !== value) {
                    onChange(next);
                }
            }}
        >
            <SelectTrigger
                id={id}
                className="w-full"
            >
                <SelectValue />
            </SelectTrigger>
            <SelectContent>
                {items.map((item) => (
                    <SelectItem
                        key={item.value}
                        value={item.value}
                    >
                        {item.label}
                    </SelectItem>
                ))}
            </SelectContent>
        </Select>
    );
}
