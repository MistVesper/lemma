import type { AddProviderEndpointRequest } from "@/gen/wire/AddProviderEndpointRequest";
import type { CheckProviderRequest } from "@/gen/wire/CheckProviderRequest";
import type { CreateProviderRequest } from "@/gen/wire/CreateProviderRequest";
import type { CreateSessionRequest } from "@/gen/wire/CreateSessionRequest";
import type { CreateWorkspaceRequest } from "@/gen/wire/CreateWorkspaceRequest";
import type { DeleteProviderRequest } from "@/gen/wire/DeleteProviderRequest";
import type { DeleteSessionRequest } from "@/gen/wire/DeleteSessionRequest";
import type { DeleteWorkspaceRequest } from "@/gen/wire/DeleteWorkspaceRequest";
import type { FetchModelsRequest } from "@/gen/wire/FetchModelsRequest";
import type { GetDraftRequest } from "@/gen/wire/GetDraftRequest";
import type { ListDirectoriesRequest } from "@/gen/wire/ListDirectoriesRequest";
import type { NewModelsRequest } from "@/gen/wire/NewModelsRequest";
import type { ReleaseControlRequest } from "@/gen/wire/ReleaseControlRequest";
import type { RemoveProviderEndpointRequest } from "@/gen/wire/RemoveProviderEndpointRequest";
import type { RenameSessionRequest } from "@/gen/wire/RenameSessionRequest";
import type { ResetProviderRequest } from "@/gen/wire/ResetProviderRequest";
import type { SetDraftRequest } from "@/gen/wire/SetDraftRequest";
import type { SetSessionDirectoriesRequest } from "@/gen/wire/SetSessionDirectoriesRequest";
import type { SetWebProviderOrderRequest } from "@/gen/wire/SetWebProviderOrderRequest";
import type { UpdateEnvironmentRequest } from "@/gen/wire/UpdateEnvironmentRequest";
import type { UpdateProviderEndpointRequest } from "@/gen/wire/UpdateProviderEndpointRequest";
import type { UpdateProviderRequest } from "@/gen/wire/UpdateProviderRequest";
import type { UpdateWebProviderRequest } from "@/gen/wire/UpdateWebProviderRequest";
import type { WatchSessionRequest } from "@/gen/wire/WatchSessionRequest";
import { getPlatform } from "@/platform/platform";

import { createTransport } from "./transport";

/** Exceeds the 10 seconds the engine itself waits for a provider. */
const PROVIDER_TIMEOUT_MS = 15_000;

const { call, execute, watch } = createTransport((listener) =>
    getPlatform().openChannel(listener),
);

export const agentClient = {
    execute,
    watchSession: (params: WatchSessionRequest, signal: AbortSignal) =>
        watch({ method: "watchSession", params }, signal),
};

export const sessionClient = {
    watchSessions: (signal: AbortSignal) =>
        watch({ method: "watchSessions" }, signal),
    createSession: (params: CreateSessionRequest) =>
        call({ method: "createSession", params }),
    setSessionDirectories: (params: SetSessionDirectoriesRequest) =>
        call({ method: "setSessionDirectories", params }),
    listDirectories: (params: ListDirectoriesRequest, signal: AbortSignal) =>
        call({ method: "listDirectories", params }, signal),
    listWorkspaces: () => call({ method: "listWorkspaces" }),
    createWorkspace: (params: CreateWorkspaceRequest) =>
        call({ method: "createWorkspace", params }),
    deleteWorkspace: (params: DeleteWorkspaceRequest) =>
        call({ method: "deleteWorkspace", params }),
    renameSession: (params: RenameSessionRequest) =>
        call({ method: "renameSession", params }),
    deleteSession: (params: DeleteSessionRequest) =>
        call({ method: "deleteSession", params }),
    releaseControl: (params: ReleaseControlRequest) =>
        call({ method: "releaseControl", params }),
    getDraft: (params: GetDraftRequest) => call({ method: "getDraft", params }),
    setDraft: (params: SetDraftRequest) => call({ method: "setDraft", params }),
};

export const providerClient = {
    listProviders: () => call({ method: "listProviders" }),
    createProvider: (params: CreateProviderRequest) =>
        call({ method: "createProvider", params }),
    updateProvider: (params: UpdateProviderRequest) =>
        call({ method: "updateProvider", params }),
    updateProviderEndpoint: (params: UpdateProviderEndpointRequest) =>
        call({ method: "updateProviderEndpoint", params }),
    addProviderEndpoint: (params: AddProviderEndpointRequest) =>
        call({ method: "addProviderEndpoint", params }),
    removeProviderEndpoint: (params: RemoveProviderEndpointRequest) =>
        call({ method: "removeProviderEndpoint", params }),
    resetProvider: (params: ResetProviderRequest) =>
        call({ method: "resetProvider", params }),
    deleteProvider: (params: DeleteProviderRequest) =>
        call({ method: "deleteProvider", params }),
    fetchModels: (params: FetchModelsRequest) =>
        call({ method: "fetchModels", params }, providerDeadline()),
    newModels: (params: NewModelsRequest) =>
        call({ method: "newModels", params }, providerDeadline()),
    checkProvider: (params: CheckProviderRequest) =>
        call({ method: "checkProvider", params }, providerDeadline()),
    listWebProviders: () => call({ method: "listWebProviders" }),
    updateWebProvider: (params: UpdateWebProviderRequest) =>
        call({ method: "updateWebProvider", params }),
    setWebProviderOrder: (params: SetWebProviderOrderRequest) =>
        call({ method: "setWebProviderOrder", params }),
};

export const environmentClient = {
    getEnvironment: () => call({ method: "getEnvironment" }),
    updateEnvironment: (params: UpdateEnvironmentRequest) =>
        call({ method: "updateEnvironment", params }),
};

function providerDeadline(): AbortSignal {
    return AbortSignal.timeout(PROVIDER_TIMEOUT_MS);
}
