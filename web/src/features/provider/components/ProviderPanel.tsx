import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { StoreApi } from "zustand";

import { AutoSaveStatus } from "@/store/AutoSaveStatus";
import { FailureNotice } from "@/store/failure-notice";
import { LoadFailure } from "@/store/LoadFailure";
import type { SaveQueue } from "@/store/save-queue";
import { useAutoSave } from "@/store/useAutoSave";
import {
    Button,
    Empty,
    EmptyContent,
    EmptyDescription,
    EmptyHeader,
    EmptyTitle,
    SettingsPage,
} from "@/ui";
import type { GuardLeave } from "@/ui";

import { createProviderDrafts, providerEdits } from "../provider-edits";
import type { ProviderDrafts } from "../provider-edits";
import type { NewProvider } from "../store";
import { useProviders } from "../useProviders";
import { NewProviderForm } from "./NewProviderForm";
import { ProviderDetail } from "./ProviderDetail";
import { ProviderListPane } from "./ProviderListPane";

const leaveNow: GuardLeave = (leave) => leave();

/**
 * Provider settings with `initialSelectedId` open first, or the first provider
 * when absent. The save status stays in place while providers are switched.
 */
export function ProviderPanel({
    initialSelectedId,
}: {
    initialSelectedId: string | null;
}) {
    const autoSave = useAutoSave();
    const [drafts] = useState(createProviderDrafts);
    const { queue } = autoSave;

    return (
        <>
            <ProviderPage
                initialSelectedId={initialSelectedId}
                queue={queue}
                drafts={drafts}
            />
            <AutoSaveStatus
                autoSave={autoSave}
                onRevert={() => {
                    queue.discard();
                    drafts.setState(drafts.getInitialState());
                }}
            />
        </>
    );
}

function ProviderPage({
    initialSelectedId,
    queue,
    drafts,
}: {
    initialSelectedId: string | null;
    queue: SaveQueue;
    drafts: StoreApi<ProviderDrafts>;
}) {
    const { t } = useTranslation();
    const store = useProviders();
    const [selectedId, setSelectedId] = useState(initialSelectedId);
    const [creating, setCreating] = useState(false);

    const effectiveSelectedId = store.list.some((p) => p.id === selectedId)
        ? selectedId
        : (store.list[0]?.id ?? null);
    const selected =
        store.list.find((p) => p.id === effectiveSelectedId) ?? null;

    const handleSaveNew = async (data: NewProvider) => {
        const provider = await store.create(data);
        setSelectedId(provider.id);
        setCreating(false);
    };

    const renderListPane = (guardLeave: GuardLeave) => (
        <ProviderListPane
            providers={store.list}
            loadState={store.loadState}
            creating={creating}
            selectedId={creating ? null : effectiveSelectedId}
            onSelect={(id) => {
                if (creating || id !== effectiveSelectedId) {
                    guardLeave(() => {
                        setCreating(false);
                        setSelectedId(id);
                    });
                }
            }}
            onCreate={() => {
                if (!creating) {
                    guardLeave(() => setCreating(true));
                }
            }}
        />
    );

    if (store.loadState.status === "loading") {
        return (
            <SettingsPage index={renderListPane(leaveNow)}>{null}</SettingsPage>
        );
    }

    if (store.loadState.status === "error") {
        return (
            <SettingsPage index={renderListPane(leaveNow)}>
                <LoadFailure
                    layout="page"
                    onRetry={() => void store.refresh()}
                >
                    <FailureNotice
                        cause={store.loadState.error}
                        t={t}
                    />
                </LoadFailure>
            </SettingsPage>
        );
    }

    if (creating) {
        return (
            <NewProviderForm
                renderIndex={renderListPane}
                onSave={handleSaveNew}
                onCancel={() => setCreating(false)}
            />
        );
    }

    if (selected === null) {
        return (
            <SettingsPage index={renderListPane(leaveNow)}>
                <Empty>
                    <EmptyHeader>
                        <EmptyTitle>{t("provider.emptyList")}</EmptyTitle>
                        <EmptyDescription>
                            {t("provider.emptyDesc")}
                        </EmptyDescription>
                    </EmptyHeader>
                    <EmptyContent>
                        <Button
                            type="button"
                            onClick={() => setCreating(true)}
                        >
                            {t("provider.newProvider")}
                        </Button>
                    </EmptyContent>
                </Empty>
            </SettingsPage>
        );
    }

    return (
        <ProviderDetail
            key={selected.id}
            renderIndex={renderListPane}
            provider={selected}
            capabilityCatalog={store.capabilityCatalog}
            paramCatalog={store.paramCatalog}
            onNewModels={(apiFormat, baseUrl, ids) =>
                store.newModels(apiFormat, baseUrl, ids)
            }
            edits={providerEdits(selected.id, queue, drafts)}
            drafts={drafts}
            onFetchModels={() => store.fetchModels(selected.id)}
            onCheck={(model) => store.checkProvider(selected.id, model)}
        />
    );
}
