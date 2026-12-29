import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { LoadState } from "@/store/loaded-hook";
import {
    Button,
    PlusIcon,
    SearchInput,
    Skeleton,
    StatusDot,
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui";

import { API_FORMAT_I18N_KEYS } from "../api-format";
import type { Provider } from "../store";

interface ProviderListPaneProps {
    providers: Provider[];
    loadState: LoadState;
    creating: boolean;
    selectedId: string | null;
    onSelect: (id: string) => void;
    onCreate: () => void;
}

function ProviderGroup({
    label,
    providers,
    selectedId,
    onSelect,
}: {
    label: string;
    providers: Provider[];
    selectedId: string | null;
    onSelect: (id: string) => void;
}) {
    const { t } = useTranslation();
    return (
        <div className="flex flex-col gap-1">
            <div className="px-2 text-caption font-medium text-text-tertiary">
                {label}
            </div>
            {providers.map((provider) => {
                const active = provider.id === selectedId;
                return (
                    <Tooltip key={provider.id}>
                        <TooltipTrigger
                            render={
                                <Button
                                    type="button"
                                    variant="row"
                                    data-active={active ? "" : undefined}
                                    aria-pressed={active}
                                    onClick={() => onSelect(provider.id)}
                                />
                            }
                        >
                            <StatusDot
                                tone={
                                    provider.endpoints.some(
                                        ({ enabled }) => enabled,
                                    )
                                        ? "on"
                                        : "off"
                                }
                            />
                            <span className="min-w-0 flex-1 truncate">
                                {provider.name}
                            </span>
                            <span className="shrink-0 text-caption text-text-tertiary tabular-nums">
                                {provider.endpoints.reduce(
                                    (count, { models }) =>
                                        count + models.length,
                                    0,
                                )}
                            </span>
                        </TooltipTrigger>
                        <TooltipContent side="right">
                            {provider.name}
                            <span className="text-text-secondary">
                                {provider.endpoints
                                    .map(({ apiFormat }) =>
                                        t(API_FORMAT_I18N_KEYS[apiFormat]),
                                    )
                                    .join(" · ")}
                            </span>
                        </TooltipContent>
                    </Tooltip>
                );
            })}
        </div>
    );
}

const SKELETON_ROW_WIDTHS = ["w-3/5", "w-2/5", "w-1/2"];

/**
 * Sticky 220px provider directory grouping predefined and custom providers
 * above the create action.
 */
export function ProviderListPane({
    providers,
    loadState,
    creating,
    selectedId,
    onSelect,
    onCreate,
}: ProviderListPaneProps) {
    const { t } = useTranslation();
    const [query, setQuery] = useState("");
    const trimmed = query.trim().toLowerCase();
    const visibleProviders =
        trimmed === ""
            ? providers
            : providers.filter(
                  ({ id, name }) =>
                      name.toLowerCase().includes(trimmed) ||
                      id.includes(trimmed),
              );
    const predefinedProviders = visibleProviders.filter(
        ({ builtin }) => builtin,
    );
    const customProviders = visibleProviders.filter(({ builtin }) => !builtin);

    return (
        <section
            aria-label={t("settings.aiProviders")}
            className="flex flex-col gap-4"
        >
            {loadState.status === "loading" && (
                <output
                    aria-label={t("common.loading")}
                    className="flex flex-col gap-1 px-2 py-1"
                >
                    {SKELETON_ROW_WIDTHS.map((width) => (
                        <div
                            key={width}
                            className="flex h-8 items-center gap-2"
                        >
                            <Skeleton
                                shape="circle"
                                className="size-1.5"
                            />
                            <div className={width}>
                                <Skeleton className="h-3.5" />
                            </div>
                        </div>
                    ))}
                </output>
            )}
            {loadState.status === "ready" && (
                <>
                    {providers.length > 0 && (
                        <SearchInput
                            value={query}
                            onChange={(e) => setQuery(e.target.value)}
                            placeholder={t("provider.searchPlaceholder")}
                        />
                    )}
                    {predefinedProviders.length > 0 && (
                        <ProviderGroup
                            label={t("provider.predefinedGroup")}
                            providers={predefinedProviders}
                            selectedId={selectedId}
                            onSelect={onSelect}
                        />
                    )}
                    {customProviders.length > 0 && (
                        <ProviderGroup
                            label={t("provider.customGroup")}
                            providers={customProviders}
                            selectedId={selectedId}
                            onSelect={onSelect}
                        />
                    )}
                    <Button
                        type="button"
                        variant="row"
                        data-active={creating ? "" : undefined}
                        aria-pressed={creating}
                        onClick={onCreate}
                    >
                        <PlusIcon className="size-3.5 shrink-0" />
                        <span className="truncate">
                            {t("provider.newProvider")}
                        </span>
                    </Button>
                </>
            )}
        </section>
    );
}
