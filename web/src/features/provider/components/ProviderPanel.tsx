import { useState } from "react";
import { useTranslation } from "react-i18next";

import { FailureNotice } from "@/store/failure-notice";
import { showFailureToast } from "@/store/failure-toast";
import type { LoadState } from "@/store/loaded-hook";
import {
    Button,
    Empty,
    EmptyContent,
    EmptyDescription,
    EmptyHeader,
    EmptyTitle,
    SettingsPage,
} from "@/ui";

import type { Provider } from "../store";
import { useProviders } from "../useProviders";
import { NewProviderForm } from "./NewProviderForm";
import type { NewProviderData } from "./NewProviderForm";
import { ProviderDetail } from "./ProviderDetail";
import { ProviderListPane } from "./ProviderListPane";

type PanelView =
    | { kind: "loading" }
    | { kind: "error"; error: unknown }
    | { kind: "creating" }
    | { kind: "empty" }
    | { kind: "detail"; provider: Provider };

function resolvePanelView(
    creating: boolean,
    loadState: LoadState,
    selected: Provider | null,
): PanelView {
    if (loadState.status === "loading") {
        return { kind: "loading" };
    }
    if (loadState.status === "error") {
        return { kind: "error", error: loadState.error };
    }
    if (creating) {
        return { kind: "creating" };
    }
    if (selected === null) {
        return { kind: "empty" };
    }
    return { kind: "detail", provider: selected };
}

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
    const view = resolvePanelView(creating, store.loadState, selected);

    const handleSaveNew = async (data: NewProviderData) => {
        const provider = await store.create({
            apiFormat: data.apiFormat,
            identifier: data.identifier,
            name: data.name,
            baseUrl: data.baseUrl,
            apiKey: data.apiKey,
            apiPath: data.apiPath,
            modelsPath: data.modelsPath,
        });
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

    const listPane = (
        <ProviderListPane
            providers={store.list}
            loadState={store.loadState}
            creating={creating}
            selectedId={creating ? null : effectiveSelectedId}
            onSelect={(id) => {
                setCreating(false);
                setSelectedId(id);
            }}
            onCreate={() => setCreating(true)}
        />
    );

    if (view.kind === "creating") {
        return (
            <NewProviderForm
                index={listPane}
                onSave={handleSaveNew}
                onCancel={() => setCreating(false)}
            />
        );
    }

    if (view.kind === "detail") {
        const { provider } = view;
        return (
            <ProviderDetail
                key={provider.id}
                index={listPane}
                provider={provider}
                capabilityCatalog={store.capabilityCatalog}
                paramCatalog={store.paramCatalog}
                onNewModels={(apiFormat, baseUrl, ids) =>
                    store.newModels(apiFormat, baseUrl, ids)
                }
                onSave={(patch) => store.update(provider.id, patch)}
                onToggleEnabled={(enabled) =>
                    void applyPatch(() =>
                        store.update(provider.id, { enabled }),
                    )
                }
                onModelsChange={(models) =>
                    store.update(provider.id, { models })
                }
                onFetchModels={() => store.fetchModels(provider.id)}
                onCheck={(model) => store.checkProvider(provider.id, model)}
                onReset={() => store.reset(provider.id)}
                onDelete={() => handleDelete(provider.id)}
            />
        );
    }

    return (
        <SettingsPage index={listPane}>
            {view.kind === "error" && (
                <Empty>
                    <EmptyDescription>
                        <FailureNotice
                            cause={view.error}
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
            {view.kind === "empty" && (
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
            )}
        </SettingsPage>
    );
}
