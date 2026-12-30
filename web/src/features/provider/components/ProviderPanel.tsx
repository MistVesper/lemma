import { useRef, useState } from "react";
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

interface ProviderView {
    case: "provider";
    providerId: string | null;
    format?: FormatSelection | undefined;
}

type ViewSelection =
    | ProviderView
    /** `returnTo` opens again once the user cancels. */
    | { case: "creating"; attemptId: number; returnTo: ProviderView };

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
    const [view, setView] = useState<ViewSelection>({
        case: "provider",
        providerId: initialSelectedId,
    });
    const latestAttempt = useRef(0);

    const creating = view.case === "creating";
    const opened = creating ? view.returnTo : view;
    const providers = mapReady(store.data, ({ list }) => list);
    const listed = readyValue(providers) ?? [];
    const selected =
        listed.find(({ id }) => id === opened.providerId) ?? listed[0] ?? null;
    const openId = selected?.id ?? null;
    const format =
        opened.format?.providerId === openId ? opened.format : undefined;

    const openFormat = (selection: FormatSelection) =>
        setView((current) =>
            current.case === "provider" &&
            (current.providerId === selection.providerId ||
                !listed.some(({ id }) => id === current.providerId))
                ? {
                      case: "provider",
                      providerId: selection.providerId,
                      format: selection,
                  }
                : current,
        );

    const startCreating = () => {
        latestAttempt.current += 1;
        setView({
            case: "creating",
            attemptId: latestAttempt.current,
            returnTo: opened,
        });
    };

    const handleSaveNew = async (attemptId: number, data: NewProvider) => {
        const provider = await store.create(data);
        setView((current) =>
            current.case === "creating" && current.attemptId === attemptId
                ? { case: "provider", providerId: provider.id }
                : current,
        );
    };

    const renderListPane = (guardLeave: GuardLeave) => (
        <ProviderListPane
            providers={providers}
            creating={creating}
            selectedId={creating ? null : openId}
            onSelect={(id) => {
                if (creating || id !== openId || format !== undefined) {
                    guardLeave(() =>
                        setView({ case: "provider", providerId: id }),
                    );
                }
            }}
            onCreate={() => {
                if (!creating) {
                    guardLeave(startCreating);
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

    if (view.case === "creating") {
        const { attemptId, returnTo } = view;
        return (
            <NewProviderForm
                key={attemptId}
                renderIndex={renderListPane}
                onSave={(data) => handleSaveNew(attemptId, data)}
                onCancel={() => setView(returnTo)}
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
                            onClick={startCreating}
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
            selection={format}
            onSelect={openFormat}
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
