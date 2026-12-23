import type { AbortSessionRequest } from "@/gen/wire/AbortSessionRequest";
import type { CheckProviderRequest } from "@/gen/wire/CheckProviderRequest";
import type { CreateProviderRequest } from "@/gen/wire/CreateProviderRequest";
import type { CreateSessionRequest } from "@/gen/wire/CreateSessionRequest";
import type { DeleteProviderRequest } from "@/gen/wire/DeleteProviderRequest";
import type { DeleteSessionRequest } from "@/gen/wire/DeleteSessionRequest";
import type { FetchModelsRequest } from "@/gen/wire/FetchModelsRequest";
import type { GetDraftRequest } from "@/gen/wire/GetDraftRequest";
import type { ListMessagesRequest } from "@/gen/wire/ListMessagesRequest";
import type { NewModelsRequest } from "@/gen/wire/NewModelsRequest";
import type { RenameSessionRequest } from "@/gen/wire/RenameSessionRequest";
import type { ResetProviderRequest } from "@/gen/wire/ResetProviderRequest";
import type { SendInputRequest } from "@/gen/wire/SendInputRequest";
import type { SetDraftRequest } from "@/gen/wire/SetDraftRequest";
import type { SetMessageLabelRequest } from "@/gen/wire/SetMessageLabelRequest";
import type { SetSessionLeafRequest } from "@/gen/wire/SetSessionLeafRequest";
import type { SetWebProviderOrderRequest } from "@/gen/wire/SetWebProviderOrderRequest";
import type { UpdateProviderRequest } from "@/gen/wire/UpdateProviderRequest";
import type { UpdateWebProviderRequest } from "@/gen/wire/UpdateWebProviderRequest";
import type { WatchSessionRequest } from "@/gen/wire/WatchSessionRequest";
import { getPlatform } from "@/platform/platform";

import { createTransport } from "./transport";

/** Exceeds the 10 seconds the engine itself waits for a provider. */
const PROVIDER_TIMEOUT_MS = 15_000;

const { call, watch } = createTransport((listener) =>
    getPlatform().openChannel(listener),
);

export const agentClient = {
    sendInput: (params: SendInputRequest, signal?: AbortSignal) =>
        call({ method: "sendInput", params }, signal),
    abortSession: (params: AbortSessionRequest) =>
        call({ method: "abortSession", params }),
    watchSession: (params: WatchSessionRequest, signal: AbortSignal) =>
        watch({ method: "watchSession", params }, signal),
    watchSessionStatuses: (signal: AbortSignal) =>
        watch({ method: "watchSessionStatuses" }, signal),
};

export const sessionClient = {
    listSessions: () => call({ method: "listSessions" }),
    createSession: (params: CreateSessionRequest) =>
        call({ method: "createSession", params }),
    renameSession: (params: RenameSessionRequest) =>
        call({ method: "renameSession", params }),
    deleteSession: (params: DeleteSessionRequest) =>
        call({ method: "deleteSession", params }),
    listMessages: (params: ListMessagesRequest) =>
        call({ method: "listMessages", params }),
    setSessionLeaf: (params: SetSessionLeafRequest) =>
        call({ method: "setSessionLeaf", params }),
    setMessageLabel: (params: SetMessageLabelRequest) =>
        call({ method: "setMessageLabel", params }),
    getDraft: (params: GetDraftRequest) => call({ method: "getDraft", params }),
    setDraft: (params: SetDraftRequest) => call({ method: "setDraft", params }),
};

export const providerClient = {
    listProviders: () => call({ method: "listProviders" }),
    createProvider: (params: CreateProviderRequest) =>
        call({ method: "createProvider", params }),
    updateProvider: (params: UpdateProviderRequest) =>
        call({ method: "updateProvider", params }),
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

function providerDeadline(): AbortSignal {
    return AbortSignal.timeout(PROVIDER_TIMEOUT_MS);
}
