import { useTranslation } from "react-i18next";

import type { ParamState } from "@/gen/surface/ParamState";
import { DrawerHeader } from "@/ui/composites/DrawerLayout";
import { ScrollArea } from "@/ui/primitives/scroll-area";

import type { RequestParam } from "../param-surfaces";
import { RequestParamRow } from "./RequestParamRow";

interface RequestParamsPaneProps {
    params: readonly RequestParam[];
    onChange: (name: string, state: ParamState) => void;
    onClose: () => void;
}

/**
 * Drawer of the selected model's request parameters; a switched-on parameter
 * sends its value with every following turn.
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
                title={t("session.requestParams")}
                closeLabel={t("common.close")}
                onClose={onClose}
            />
            <ScrollArea
                fade
                className="flex-1"
            >
                <div className="flex flex-col gap-4 p-4">
                    {params.length === 0 ? (
                        <p className="py-2 text-center text-small text-text-secondary">
                            {t("session.noRequestParams")}
                        </p>
                    ) : (
                        params.map((param, index) => (
                            <RequestParamRow
                                key={param.name}
                                param={param}
                                divider={index === 0 ? "none" : "top"}
                                onChange={(state) =>
                                    onChange(param.name, state)
                                }
                            />
                        ))
                    )}
                </div>
            </ScrollArea>
        </div>
    );
}
