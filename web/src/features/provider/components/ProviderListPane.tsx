import PlusIcon from "lucide-react/icons/plus";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { Provider } from "@/gen/wire/Provider";
import { readyValue } from "@/store/loaded-hook";
import type { Loadable } from "@/store/loaded-hook";
import { ListRow } from "@/ui/composites/ListRow";
import { SearchInput } from "@/ui/composites/SearchInput";
import { Badge } from "@/ui/primitives/badge";
import { Skeleton } from "@/ui/primitives/skeleton";
import { StatusDot } from "@/ui/primitives/status-dot";

interface ProviderListPaneProps {
    providers: Loadable<readonly Provider[]>;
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
    return (
        <div className="flex flex-col gap-1">
            <div className="px-2 text-caption font-medium text-text-tertiary">
                {label}
            </div>
            {providers.map(({ id, name, endpoints }) => {
                const active = id === selectedId;
                const enabledCount = endpoints.filter(
                    ({ enabled }) => enabled,
                ).length;
                return (
                    <ListRow
                        key={id}
                        active={active}
                        leading={
                            <StatusDot tone={enabledCount > 0 ? "on" : "off"} />
                        }
                        title={name}
                        meta={
                            endpoints.length > 1 && enabledCount > 0 ? (
                                <Badge>{`${enabledCount}/${endpoints.length}`}</Badge>
                            ) : undefined
                        }
                        onClick={() => onSelect(id)}
                    />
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
    creating,
    selectedId,
    onSelect,
    onCreate,
}: ProviderListPaneProps) {
    const { t } = useTranslation();
    const [query, setQuery] = useState("");
    const listed = readyValue(providers) ?? [];
    const trimmed = query.trim().toLowerCase();
    const visibleProviders =
        trimmed === ""
            ? listed
            : listed.filter(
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
            {providers.status === "loading" && (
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
            {providers.status === "ready" && (
                <>
                    {listed.length > 0 && (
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
                    <ListRow
                        active={creating}
                        leading={<PlusIcon className="size-3.5" />}
                        title={t("provider.newProvider")}
                        onClick={onCreate}
                    />
                </>
            )}
        </section>
    );
}
