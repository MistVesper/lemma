import type { TFunction } from "i18next";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { FailureNotice } from "@/store/failure-notice";
import { showFailureToast } from "@/store/failure-toast";
import {
    Button,
    Empty,
    EmptyContent,
    EmptyDescription,
    SettingsPage,
    SettingsSection,
    Skeleton,
    UnsavedChangesGuard,
} from "@/ui";

import { isWebProviderActive } from "../store";
import type { WebFunction, WebProvider } from "../store";
import { isUnsavedKey } from "../unsaved-key";
import { useWebProviders } from "../useWebProviders";
import { WebProviderDetail } from "./WebProviderDetail";
import { WebProviderOrder } from "./WebProviderOrder";

/** Web search and fetch backend configuration and priority settings page. */
export function WebProviderPanel() {
    const { t } = useTranslation();
    const store = useWebProviders();
    const [draftKeys, setDraftKeys] = useState<
        Readonly<Record<string, string | null>>
    >({});
    const draftKeyOf = (provider: WebProvider) =>
        draftKeys[provider.id] ?? provider.apiKey;
    const searchProviders = store.list
        .filter((provider) => provider.kind !== "native")
        .toSorted((a, b) => a.searchRank - b.searchRank);
    const fetchProviders = store.list.toSorted(
        (a, b) => a.fetchRank - b.fetchRank,
    );

    const reorder = async (fn: WebFunction, ids: string[]) => {
        try {
            await store.setOrder(fn, ids);
        } catch (e) {
            showFailureToast(e, t);
        }
    };

    return (
        <SettingsPage title={t("settings.web")}>
            {store.loadState.status === "loading" && (
                <output
                    aria-label={t("common.loading")}
                    className="flex flex-col gap-4"
                >
                    <Skeleton className="h-32 w-full" />
                    <Skeleton className="h-32 w-full" />
                    <Skeleton className="h-24 w-full" />
                </output>
            )}
            {store.loadState.status === "error" && (
                <Empty>
                    <EmptyDescription>
                        <FailureNotice
                            cause={store.loadState.error}
                            t={t}
                        />
                    </EmptyDescription>
                    <EmptyContent>
                        <Button
                            type="button"
                            variant="outline"
                            onClick={() => void store.refresh()}
                        >
                            {t("common.retry")}
                        </Button>
                    </EmptyContent>
                </Empty>
            )}
            {store.loadState.status === "ready" && (
                <>
                    <SettingsSection
                        title={t("provider.webBackends")}
                        description={t("provider.webBackendsDesc")}
                    >
                        {store.list.map((provider) => (
                            <WebProviderDetail
                                key={provider.id}
                                provider={provider}
                                draftKey={draftKeyOf(provider)}
                                onDraftChange={(draft) =>
                                    setDraftKeys((drafts) => ({
                                        ...drafts,
                                        [provider.id]: draft,
                                    }))
                                }
                                onUpdate={(patch) =>
                                    store.update(provider.id, patch)
                                }
                            />
                        ))}
                    </SettingsSection>
                    <SettingsSection
                        title={t("provider.webSearchOrder")}
                        description={t("provider.webSearchOrderDesc")}
                        meta={activeChainMeta("web_search", searchProviders, t)}
                    >
                        <WebProviderOrder
                            fn="search"
                            providers={searchProviders}
                            onReorder={(ids) => void reorder("search", ids)}
                        />
                    </SettingsSection>
                    <SettingsSection
                        title={t("provider.webFetchOrder")}
                        description={t("provider.webFetchOrderDesc")}
                        meta={activeChainMeta("web_fetch", fetchProviders, t)}
                    >
                        <WebProviderOrder
                            fn="fetch"
                            providers={fetchProviders}
                            onReorder={(ids) => void reorder("fetch", ids)}
                        />
                    </SettingsSection>
                </>
            )}
            <UnsavedChangesGuard
                unsaved={store.list.some((provider) =>
                    isUnsavedKey(draftKeyOf(provider), provider),
                )}
                description={t("provider.discardDesc")}
            />
        </SettingsPage>
    );
}

function activeChainMeta(
    tool: string,
    providers: WebProvider[],
    t: TFunction,
): string {
    const names = providers
        .filter(isWebProviderActive)
        .map((provider) => provider.name);
    if (names.length === 0) {
        return t("provider.webInactiveTool", { tool });
    }
    return t("provider.webActiveChain", { tool, chain: names.join(" → ") });
}
