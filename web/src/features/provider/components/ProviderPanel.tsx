import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { StoreApi } from "zustand";

import { AutoSaveStatus } from "@/store/AutoSaveStatus";
import { FailureNotice } from "@/store/failure-notice";
import { mapReady, readyValue } from "@/store/loaded-hook";
import { LoadFailure } from "@/store/LoadFailure";
import type { SaveQueue } from "@/store/save-queue";
import { useAutoSave } from "@/store/useAutoSave";
import { SettingsPage } from "@/ui/composites/SettingsPage";
import type { GuardLeave } from "@/ui/hooks/useUnsavedGuard";
import { Button } from "@/ui/primitives/button";
import {
    Empty,
    EmptyContent,
    EmptyHeader,
    EmptyTitle,
} from "@/ui/primitives/empty";

import type { FormatSelection } from "../open-endpoint";
import { createProviderDrafts } from "../provider-drafts";
import type { ProviderDrafts } from "../provider-drafts";
import { providerEdits } from "../provider-edits";
import { useProviders } from "../store";
import type { NewProvider } from "../store";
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
    const [selection, setSelection] = useState<FormatSelection>();
    const [creating, setCreating] = useState(false);

    const providers = mapReady(store.data, ({ list }) => list);
    const listed = readyValue(providers) ?? [];
    const effectiveSelectedId = listed.some((p) => p.id === selectedId)
        ? selectedId
        : (listed[0]?.id ?? null);
    const selected = listed.find((p) => p.id === effectiveSelectedId) ?? null;
    const openSelection =
        selection?.providerId === effectiveSelectedId ? selection : undefined;

    const handleSaveNew = async (data: NewProvider) => {
        const provider = await store.create(data);
        setSelectedId(provider.id);
        setSelection(undefined);
        setCreating(false);
    };

    const renderListPane = (guardLeave: GuardLeave) => (
        <ProviderListPane
            providers={providers}
            creating={creating}
            selectedId={creating ? null : effectiveSelectedId}
            onSelect={(id) => {
                if (
                    creating ||
                    id !== effectiveSelectedId ||
                    openSelection !== undefined
                ) {
                    guardLeave(() => {
                        setCreating(false);
                        setSelectedId(id);
                        setSelection(undefined);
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

    if (store.data.status === "loading") {
        return (
            <SettingsPage index={renderListPane(leaveNow)}>{null}</SettingsPage>
        );
    }

    if (store.data.status === "error") {
        return (
            <SettingsPage index={renderListPane(leaveNow)}>
                <LoadFailure
                    layout="page"
                    onRetry={() => void store.refresh()}
                >
                    <FailureNotice
                        cause={store.data.error}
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
            selection={openSelection}
            onSelect={setSelection}
            editsOf={(endpointId) =>
                providerEdits(selected.id, endpointId, queue, drafts)
            }
            drafts={drafts}
            requests={{
                capabilityCatalog: store.data.value.capabilityCatalog,
                paramCatalog: store.data.value.paramCatalog,
                onNewModels: store.newModels,
                onFetchModels: store.fetchModels,
                onCheck: store.checkEndpoint,
            }}
        />
    );
}
