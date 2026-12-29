import type { CapabilityCatalogItem } from "@/gen/wire/CapabilityCatalogItem";
import type { ListMessagesReply } from "@/gen/wire/ListMessagesReply";
import type { Message } from "@/gen/wire/Message";
import type { Model } from "@/gen/wire/Model";
import type { ModelCapabilities } from "@/gen/wire/ModelCapabilities";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { Provider } from "@/gen/wire/Provider";
import type { ProviderEndpoint } from "@/gen/wire/ProviderEndpoint";
import type { Session } from "@/gen/wire/Session";
import type { SessionEvent } from "@/gen/wire/SessionEvent";
import type { SessionFrame } from "@/gen/wire/SessionFrame";
import type { SessionListFrame } from "@/gen/wire/SessionListFrame";
import type { WebProvider } from "@/gen/wire/WebProvider";

type Init<T, Required extends keyof T> = Partial<T> & Pick<T, Required>;

/** `enabled` capabilities among otherwise absent ones. */
export const wireCapabilities = (
    enabled: Partial<ModelCapabilities> = {},
): ModelCapabilities => ({
    tools: false,
    image_input: false,
    audio_input: false,
    video_input: false,
    file_input: false,
    developer_role: false,
    stream_include_usage: false,
    prompt_cache_key: false,
    encrypted_reasoning: false,
    deepseek_web_search: false,
    glm_web_search: false,
    google_search: false,
    url_context: false,
    always_replay_reasoning: false,
    thinking_block_binding: false,
    inline_instructions: false,
    ...enabled,
});

/** An enabled model without capabilities, named after its id. */
export const wireModel = ({
    id = "m1",
    ...init
}: Partial<Model> = {}): Model => ({
    id,
    name: id,
    enabled: true,
    contextWindow: 128_000,
    vendor: "",
    releaseDate: "",
    capabilities: wireCapabilities(),
    params: [],
    ...init,
});

/** `wireModel` whose context window is unknown. */
export const wireModelWithoutWindow = (init: Partial<Model> = {}): Model => {
    const { contextWindow: _, ...model } = wireModel(init);
    return model;
};

type EndpointInit = Partial<Omit<ProviderEndpoint, "id">>;

/** An enabled OpenAI Chat Completions endpoint of `providerId` without models. */
export const wireEndpoint = (
    providerId: string,
    { apiFormat = "openai-chat-completions", ...init }: EndpointInit = {},
): ProviderEndpoint => ({
    id: `${providerId}:${apiFormat}`,
    apiFormat,
    enabled: true,
    baseUrl: "https://api.example.com",
    apiPath: "",
    apiKey: "",
    models: [],
    ...init,
});

/**
 * A custom provider named after its id, whose only endpoint is a `wireEndpoint`
 * with the remaining fields unless `endpoints` are given.
 */
export const wireProvider = ({
    id,
    name = id,
    builtin = false,
    resettable = false,
    endpoints,
    ...endpoint
}: Init<Provider, "id"> & EndpointInit): Provider => ({
    id,
    name,
    builtin,
    resettable,
    endpoints: endpoints ?? [wireEndpoint(id, endpoint)],
});

/** An OpenAI Chat Completions parameter of the parameter pane. */
export const wireParamItem = (
    init: Init<ParamCatalogItem, "template">,
): ParamCatalogItem => ({
    apiFormat: "openai-chat-completions",
    surface: "params",
    wire: init.template.key,
    group: "",
    vendors: [],
    reasoning: false,
    ...init,
});

/** An OpenAI Chat Completions capability of the capability switches. */
export const wireCapabilityItem = (
    init: Init<CapabilityCatalogItem, "key">,
): CapabilityCatalogItem => ({
    apiFormat: "openai-chat-completions",
    surface: "capability",
    wire: init.key,
    vendors: [],
    ...init,
});

/** An idle session. */
export const wireSession = (init: Init<Session, "id">): Session => ({
    title: "",
    updatedAt: 0,
    directories: [],
    control: "yours",
    draft: "",
    ...init,
});

/** Changed sessions of the list, none of them deleted. */
export const wireSessionListFrame = (
    sessions: Session[],
    init: Partial<SessionListFrame> = {},
): SessionListFrame => ({ reset: false, sessions, deleted: [], ...init });

/** The messages of a session this client controls, without a draft. */
export const wireMessages = (
    init: Partial<ListMessagesReply> = {},
): ListMessagesReply => ({
    messages: [],
    control: "yours",
    draft: "",
    ...init,
});

/** A settled message without content. */
export const wireMessage = (init: Init<Message, "id" | "role">): Message => ({
    blocks: [],
    status: "done",
    createdAt: 0,
    contentFiltered: false,
    ...init,
});

/** Event `seq` of a run. */
export const wireEvent = (
    seq: number,
    kind: SessionEvent["kind"],
    occurredAt = 0,
): SessionEvent => ({ seq, occurredAt, kind });

/** A batch of the first epoch. */
export const wireFrame = (
    events: SessionEvent[],
    init: Partial<SessionFrame> = {},
): SessionFrame => ({ events, epoch: 1, reset: false, ...init });

/** A disabled web provider without an API key, named after its id. */
export const wireWebProvider = (
    init: Init<WebProvider, "id" | "kind">,
): WebProvider => ({
    name: init.id,
    enabled: false,
    apiKey: "",
    searchRank: 0,
    fetchRank: 0,
    ...init,
});
