import type { TFunction } from "i18next";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useStore } from "zustand";

import type { WebProvider } from "@/gen/wire/WebProvider";
import { AutoSaveStatus } from "@/store/AutoSaveStatus";
import { FailureNotice } from "@/store/failure-notice";
import { readyValue } from "@/store/loaded-hook";
import { LoadFailure } from "@/store/LoadFailure";
import { useAutoSave } from "@/store/useAutoSave";
import { SettingsPage } from "@/ui/composites/SettingsPage";
import { SettingsSection } from "@/ui/composites/SettingsSection";
import { UnsavedChangesGuard } from "@/ui/composites/UnsavedChangesGuard";
import { Skeleton } from "@/ui/primitives/skeleton";

import { isWebProviderActive, useWebProviders } from "../store";
import {
    createWebProviderDrafts,
    webProviderEdits,
} from "../web-provider-edits";
import { WebProviderDetail } from "./WebProviderDetail";
import { WebProviderOrder } from "./WebProviderOrder";

/** Web search and fetch backend configuration and priority settings page. */
export function WebProviderPanel() {
    const { t } = useTranslation();
    const { data, refresh } = useWebProviders();
    const autoSave = useAutoSave();
    const [drafts] = useState(createWebProviderDrafts);
    const { keys, orders } = useStore(drafts);
    const edits = webProviderEdits(autoSave.queue, drafts);
    const providers = readyValue(data) ?? [];
    const searchProviders = inOrder(
        providers.filter((provider) => provider.kind !== "native"),
        ({ searchRank }) => searchRank,
        orders.search,
    );
    const fetchProviders = inOrder(
        providers,
        ({ fetchRank }) => fetchRank,
        orders.fetch,
    );

    return (
        <SettingsPage title={t("settings.web")}>
            {data.status === "loading" && (
                <output
                    aria-label={t("common.loading")}
                    className="flex flex-col gap-4"
                >
                    <Skeleton className="h-32 w-full" />
                    <Skeleton className="h-32 w-full" />
                    <Skeleton className="h-24 w-full" />
                </output>
            )}
            {data.status === "error" && (
                <LoadFailure
                    layout="page"
                    onRetry={() => void refresh()}
                >
                    <FailureNotice
                        cause={data.error}
                        t={t}
                    />
                </LoadFailure>
            )}
            {data.status === "ready" && (
                <>
                    <SettingsSection title={t("provider.webBackends")}>
                        {providers.map((provider) => (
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
                        meta={inactiveMeta(searchProviders, t)}
                    >
                        <WebProviderOrder
                            fn="search"
                            providers={searchProviders}
                            onReorder={(ids) => edits.reorder("search", ids)}
                        />
                    </SettingsSection>
                    <SettingsSection
                        title={t("provider.webFetchOrder")}
                        meta={inactiveMeta(fetchProviders, t)}
                    >
                        <WebProviderOrder
                            fn="fetch"
                            providers={fetchProviders}
                            onReorder={(ids) => edits.reorder("fetch", ids)}
                        />
                    </SettingsSection>
                </>
            )}
            <UnsavedChangesGuard edits={edits} />
            <AutoSaveStatus
                autoSave={autoSave}
                onRevert={edits.discard}
            />
        </SettingsPage>
    );
}

function inactiveMeta(
    providers: WebProvider[],
    t: TFunction,
): string | undefined {
    return providers.some(isWebProviderActive)
        ? undefined
        : t("provider.webInactiveTool");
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
