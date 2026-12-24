import { useTranslation } from "react-i18next";

import type { ParamState } from "@/gen/surface/ParamState";
import { DrawerHeader } from "@/ui";

import type { RequestParam } from "../param-surfaces";
import { RequestParamRow } from "./RequestParamRow";

interface RequestParamsPaneProps {
    params: readonly RequestParam[];
    onChange: (name: string, state: ParamState) => void;
    onClose: () => void;
}

/**
 * Drawer of the selected model's advanced request parameters; a switched-on
 * parameter sends its value with every following turn.
 */
export function RequestParamsPane({
    params,
    onChange,
    onClose,
}: RequestParamsPaneProps) {
    const { t } = useTranslation();
    return (
        <div className="flex min-h-0 flex-1 flex-col">
            <DrawerHeader
                verb={t("session.paramsVerb")}
                title={t("session.requestParams")}
                closeLabel={t("common.close")}
                onClose={onClose}
            />
            <div className="min-h-0 flex-1 overflow-y-auto px-4">
                {params.length === 0 ? (
                    <p className="py-6 text-center text-small text-muted-foreground">
                        {t("session.noRequestParams")}
                    </p>
                ) : (
                    params.map((param) => (
                        <RequestParamRow
                            key={param.name}
                            param={param}
                            onChange={(state) => onChange(param.name, state)}
                        />
                    ))
                )}
            </div>
        </div>
    );
}
