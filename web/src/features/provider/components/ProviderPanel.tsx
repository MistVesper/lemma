import { useState } from "react";
import { useTranslation } from "react-i18next";

import { FailureNotice } from "@/store/failure-notice";
import { showFailureToast } from "@/store/failure-toast";
import {
    Button,
    Empty,
    EmptyContent,
    EmptyDescription,
    EmptyHeader,
    EmptyTitle,
    SettingsPage,
} from "@/ui";

import type { NewProvider } from "../store";
import { useProviders } from "../useProviders";
import type { GuardLeave } from "../useUnsavedGuard";
import { NewProviderForm } from "./NewProviderForm";
import { ProviderDetail } from "./ProviderDetail";
import { ProviderListPane } from "./ProviderListPane";

const leaveNow: GuardLeave = (leave) => leave();

/**
 * Provider settings with `initialSelectedId` open first, or the first provider
 * when absent.
 */
export function ProviderPanel({
    initialSelectedId,
}: {
    initialSelectedId: string | null;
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

    const handleDelete = async (id: string) => {
        await store.remove(id);
        setSelectedId(null);
    };

    const applyPatch = async (update: () => Promise<void>) => {
        try {
            await update();
        } catch (e) {
            showFailureToast(e, t);
        }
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
            onSave={(patch) => store.update(selected.id, patch)}
            onToggleEnabled={(enabled) =>
                void applyPatch(() => store.update(selected.id, { enabled }))
            }
            onModelsChange={(models) =>
                store.update(selected.id, {
                    apiFormat: selected.apiFormat,
                    models,
                })
            }
            onFetchModels={() => store.fetchModels(selected.id)}
            onCheck={(model) => store.checkProvider(selected.id, model)}
            onReset={() => store.reset(selected.id)}
            onDelete={() => handleDelete(selected.id)}
        />
    );
}
