import type { TFunction } from "i18next";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useStore } from "zustand";

import { AutoSaveStatus } from "@/store/AutoSaveStatus";
import { FailureNotice } from "@/store/failure-notice";
import { LoadFailure } from "@/store/LoadFailure";
import { useAutoSave } from "@/store/useAutoSave";
import {
    SettingsPage,
    SettingsSection,
    Skeleton,
    UnsavedChangesGuard,
} from "@/ui";

import { isWebProviderActive } from "../store";
import type { WebProvider } from "../store";
import { useWebProviders } from "../useWebProviders";
import {
    createWebProviderDrafts,
    webProviderEdits,
} from "../web-provider-edits";
import { WebProviderDetail } from "./WebProviderDetail";
import { WebProviderOrder } from "./WebProviderOrder";

/** Web search and fetch backend configuration and priority settings page. */
export function WebProviderPanel() {
    const { t } = useTranslation();
    const store = useWebProviders();
    const autoSave = useAutoSave();
    const [drafts] = useState(createWebProviderDrafts);
    const { keys, orders } = useStore(drafts);
    const edits = webProviderEdits(autoSave.queue, drafts);
    const searchProviders = inOrder(
        store.list.filter((provider) => provider.kind !== "native"),
        ({ searchRank }) => searchRank,
        orders.search,
    );
    const fetchProviders = inOrder(
        store.list,
        ({ fetchRank }) => fetchRank,
        orders.fetch,
    );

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
                <LoadFailure
                    layout="page"
                    onRetry={() => void store.refresh()}
                >
                    <FailureNotice
                        cause={store.loadState.error}
                        t={t}
                    />
                </LoadFailure>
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
                                draftKey={keys[provider.id] ?? provider.apiKey}
                                onDraftChange={(key) =>
                                    edits.typeKey(provider.id, key)
                                }
                                onCommitKey={() => edits.commitKey(provider.id)}
                                onToggle={(enabled) =>
                                    void edits.setEnabled(provider.id, enabled)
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
                            onReorder={(ids) => edits.reorder("search", ids)}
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
                            onReorder={(ids) => edits.reorder("fetch", ids)}
                        />
                    </SettingsSection>
                </>
            )}
            <UnsavedChangesGuard
                edits={edits}
                description={t("provider.discardDesc")}
            />
            <AutoSaveStatus
                autoSave={autoSave}
                onRevert={edits.discard}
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

/** `providers` as the user ordered them, or by their stored rank. */
function inOrder(
    providers: WebProvider[],
    rank: (provider: WebProvider) => number,
    order: readonly string[] | undefined,
): WebProvider[] {
    const position =
        order === undefined
            ? rank
            : (provider: WebProvider) => order.indexOf(provider.id);
    return providers.toSorted((a, b) => position(a) - position(b));
}
