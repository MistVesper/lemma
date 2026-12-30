import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import type { AddProviderEndpointRequest } from "@/gen/wire/AddProviderEndpointRequest";
import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { CapabilityCatalogItem } from "@/gen/wire/CapabilityCatalogItem";
import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { Provider } from "@/gen/wire/Provider";
import type { UpdateProviderEndpointRequest } from "@/gen/wire/UpdateProviderEndpointRequest";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { mapReady } from "@/store/loaded-hook";
import { rpcFailure } from "@/testing/engine";
import {
    wireCapabilities,
    wireEndpoint,
    wireModel,
    wireProvider,
} from "@/testing/wire";
import { Toaster } from "@/ui/primitives/sonner";
import { TooltipProvider } from "@/ui/primitives/tooltip";

import { useProviderStore } from "../store";
import { ProviderPanel } from "./ProviderPanel";

interface ProviderFixture {
    enabled?: boolean;
    apiKey?: string;
    apiFormat?: ApiFormat;
    baseUrl?: string;
    apiPath?: string;
    models?: Model[];
}

const rpc = vi.hoisted(() => ({
    listProviders:
        vi.fn<
            (
                req: object,
            ) => Promise<{
                providers: Provider[];
                capabilityCatalog: CapabilityCatalogItem[];
                paramCatalog: ParamCatalogItem[];
            }>
        >(),
    createProvider: vi.fn<(req: object) => Promise<Provider>>(),
    updateProvider:
        vi.fn<(req: { id: string; name: string }) => Promise<Provider>>(),
    updateProviderEndpoint:
        vi.fn<(req: UpdateProviderEndpointRequest) => Promise<Provider>>(),
    addProviderEndpoint:
        vi.fn<(req: AddProviderEndpointRequest) => Promise<Provider>>(),
    removeProviderEndpoint:
        vi.fn<(req: { endpointId: string }) => Promise<Provider>>(),
    resetProvider: vi.fn<(req: { id: string }) => Promise<Provider>>(),
    deleteProvider: vi.fn<(req: { id: string }) => Promise<void>>(),
    fetchModels: vi.fn<(req: { endpointId: string }) => Promise<string[]>>(),
    newModels:
        vi.fn<
            (req: {
                apiFormat: ApiFormat;
                baseUrl: string;
                ids: string[];
            }) => Promise<Model[]>
        >(),
    checkProvider:
        vi.fn<(req: { endpointId: string; model: string }) => Promise<void>>(),
}));

vi.mock("@/rpc/clients", () => ({ providerClient: rpc }));

const chatModel = (id: string, enabled = true): Model =>
    wireModel({
        id,
        name: id,
        enabled,
        capabilities: wireCapabilities({
            tools: true,
            stream_include_usage: true,
        }),
        params: [
            { key: "stream", domain: { kind: "bool", default_value: true } },
        ],
    });

const provider = (
    id: string,
    name: string,
    { enabled = true, apiKey = "", ...patch }: ProviderFixture = {},
) =>
    wireProvider({
        id,
        enabled,
        apiKey,
        apiFormat: "openai-chat-completions",
        name,
        baseUrl: "https://api.example.com",
        models: [chatModel("m1", true)],
        ...patch,
    });

const predefinedProvider = ({
    enabled = false,
    apiKey = "",
    name = "DeepSeek",
    resettable = false,
}: {
    enabled?: boolean;
    apiKey?: string;
    name?: string;
    resettable?: boolean;
} = {}) =>
    wireProvider({
        id: "deepseek",
        builtin: true,
        enabled,
        apiKey,
        name,
        resettable,
        apiFormat: "anthropic-messages",
        baseUrl: "https://api.deepseek.com/anthropic",
        models: [
            wireModel({
                id: "deepseek-flash",
                name: "deepseek-flash",
                enabled: true,
                capabilities: wireCapabilities({ tools: true }),
            }),
            wireModel({
                id: "deepseek-v4-pro",
                name: "deepseek-v4-pro",
                enabled: true,
                capabilities: wireCapabilities({ tools: false }),
            }),
        ],
    });

const ACME = "acme:openai-chat-completions";
const DEEPSEEK = "deepseek:anthropic-messages";

const renderPanel = (initialSelectedId: string | null = null) =>
    render(
        <TooltipProvider>
            <Toaster />
            <ProviderPanel initialSelectedId={initialSelectedId} />
        </TooltipProvider>,
    );

const offline = () => new RpcError(ENGINE_DISCONNECTED);

const check = () => screen.getByRole("button", { name: "Check" });
const fetchModels = () => screen.getByRole("button", { name: "Fetch models" });
const OFFLINE_TEXT = "Connection failed. Try again.";

/** Moves the focus out of every field, which saves what was typed. */
const leaveField = () => {
    const user = userEvent.setup();
    return user.click(screen.getByRole("heading", { level: 1 }));
};

const failedSave = () => screen.findByRole("button", { name: "Save failed" });

const saved = () =>
    vi.waitFor(() => {
        expect(
            screen
                .getAllByRole("status")
                .some(({ textContent }) => textContent === "Saved"),
        ).toBe(true);
    });

/** Opens the reasons of the failed save and picks `action`. */
const answerFailure = async (action: "Retry" | "Revert changes") => {
    const user = userEvent.setup();
    await user.click(await failedSave());
    const reasons = within(
        await screen.findByRole("dialog", { name: "Save failed" }),
    );
    expect(reasons.getByText(OFFLINE_TEXT)).toBeDefined();
    await user.click(reasons.getByRole("button", { name: action }));
};

beforeEach(() => {
    vi.resetAllMocks();
    useProviderStore.setState(useProviderStore.getInitialState());
    rpc.listProviders.mockResolvedValue({
        providers: [
            provider("acme", "Acme", { apiKey: "sk-acme" }),
            provider("beta", "Beta", { enabled: false }),
        ],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    rpc.newModels.mockImplementation(({ ids }) =>
        Promise.resolve(ids.map((id) => chatModel(id))),
    );
    const customState: Record<string, ProviderFixture> = {};
    let predefinedState: { enabled?: boolean; apiKey?: string } = {};
    rpc.updateProviderEndpoint.mockImplementation(
        ({ endpointId, models, apiKey, ...fields }) => {
            const id = endpointId.replace(/:.*$/u, "");
            if (id === "deepseek") {
                predefinedState = {
                    ...predefinedState,
                    ...(fields.enabled === undefined
                        ? {}
                        : { enabled: fields.enabled }),
                    ...(apiKey === undefined ? {} : { apiKey }),
                };
                return Promise.resolve(predefinedProvider(predefinedState));
            }
            const previous = customState[id] ?? {
                apiKey: id === "acme" ? "sk-acme" : "",
            };
            const next: ProviderFixture = {
                ...previous,
                ...Object.fromEntries(
                    Object.entries(fields).filter(
                        ([, value]) => value !== undefined,
                    ),
                ),
                ...(apiKey === undefined ? {} : { apiKey }),
                ...(models === undefined ? {} : { models }),
            };
            customState[id] = next;
            return Promise.resolve(
                provider(id, id === "acme" ? "Acme" : "Beta", next),
            );
        },
    );
});

it("loads the providers and opens the first one", async () => {
    const user = userEvent.setup();
    renderPanel();

    expect(screen.getByRole("status", { name: "Loading…" })).toBeDefined();
    expect(await screen.findByRole("heading", { name: "Acme" })).toBeDefined();
    expect(
        screen.getByRole("switch", { name: "Enable provider", checked: true }),
    ).toBeDefined();
    expect(screen.getByText("OpenAI Chat Completions")).toBeDefined();
    expect(screen.getByText("acme")).toBeDefined();
    const apiKeyInput = screen.getByLabelText("API key");
    expect(apiKeyInput).toHaveProperty("value", "sk-acme");
    expect(apiKeyInput).toHaveProperty("type", "password");
    await user.click(screen.getByRole("button", { name: "Show" }));
    expect(apiKeyInput).toHaveProperty("type", "text");
    await user.click(screen.getByRole("button", { name: "Hide" }));
    expect(apiKeyInput).toHaveProperty("type", "password");
    expect(
        screen
            .getByRole("button", { name: /^Acme/u })
            .getAttribute("aria-current"),
    ).toBe("true");
});

it("opens the provider it is asked for and falls back to the first one", async () => {
    const first = renderPanel("beta");

    expect(await screen.findByRole("heading", { name: "Beta" })).toBeDefined();
    first.unmount();

    renderPanel("deleted");

    expect(await screen.findByRole("heading", { name: "Acme" })).toBeDefined();
});

it("shows an empty page without providers and creates from it", async () => {
    const user = userEvent.setup();
    rpc.listProviders.mockResolvedValue({
        providers: [],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    renderPanel();

    expect(await screen.findByText("No providers yet")).toBeDefined();
    const createButtons = screen.getAllByRole("button", {
        name: "New provider",
    });
    await user.click(createButtons.at(-1)!);

    expect(
        screen.getByRole("heading", { level: 1, name: "New provider" }),
    ).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.getByText("No providers yet")).toBeDefined();
});

it("creates a provider and opens it", async () => {
    const user = userEvent.setup();
    rpc.createProvider.mockResolvedValue(
        provider("corp", "corp", { apiPath: "/custom/chat", models: [] }),
    );
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.click(screen.getByRole("button", { name: "New provider" }));
    expect(
        screen
            .getByRole("button", { name: /^Acme/u })
            .getAttribute("aria-current"),
    ).toBeNull();
    await user.type(screen.getByLabelText("Provider ID"), "corp");
    await user.type(screen.getByLabelText("Base URL"), "https://a.dev");
    await user.click(screen.getByRole("button", { name: "Create" }));

    expect(await screen.findByRole("button", { name: /^corp/u })).toBeDefined();
    expect(
        screen
            .getByRole("button", { name: /^corp/u })
            .getAttribute("aria-current"),
    ).toBe("true");
    expect(screen.getByLabelText("Request path")).toHaveProperty(
        "value",
        "/custom/chat",
    );
    expect(rpc.createProvider.mock.lastCall?.[0]).toMatchObject({
        id: "corp",
        name: "corp",
    });
});

it("leaves the new provider page by cancelling or picking a provider", async () => {
    const user = userEvent.setup();
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.click(screen.getByRole("button", { name: "New provider" }));
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.getByRole("heading", { name: "Acme" })).toBeDefined();
    await user.click(screen.getByRole("button", { name: "New provider" }));
    await user.click(screen.getByRole("button", { name: /^Beta/u }));

    expect(await screen.findByRole("heading", { name: "Beta" })).toBeDefined();
    expect(
        screen
            .getByRole("switch", { name: "Enable provider" })
            .getAttribute("aria-checked"),
    ).toBe("false");
});

it("enables a provider and reports a failed toggle", async () => {
    const user = userEvent.setup();
    renderPanel();
    await user.click(await screen.findByRole("button", { name: /^Beta/u }));

    await user.click(screen.getByRole("switch", { name: "Enable provider" }));
    expect(rpc.updateProviderEndpoint.mock.lastCall?.[0]).toMatchObject({
        endpointId: "beta:openai-chat-completions",
        enabled: true,
    });
    rpc.updateProviderEndpoint.mockRejectedValueOnce(offline());
    await user.click(screen.getByRole("switch", { name: "Enable provider" }));

    await answerFailure("Retry");
    await vi.waitFor(() => {
        expect(rpc.updateProviderEndpoint).toHaveBeenCalledTimes(3);
    });
    expect(
        await screen.findByRole("switch", {
            name: "Enable provider",
            checked: false,
        }),
    ).toBeDefined();
});

it("saves model list changes for the open provider", async () => {
    const user = userEvent.setup();
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.click(screen.getByRole("button", { name: "Add model" }));
    await user.type(screen.getByPlaceholderText("gpt-5.4"), "m2{Enter}");

    await vi.waitFor(() => {
        expect(rpc.updateProviderEndpoint.mock.lastCall?.[0]).toMatchObject({
            endpointId: ACME,
            models: [chatModel("m1"), chatModel("m2")],
        });
    });
    expect(rpc.newModels.mock.lastCall?.[0]).toEqual({
        apiFormat: "openai-chat-completions",
        baseUrl: "https://api.example.com",
        ids: ["m2"],
    });
    await user.click(screen.getByRole("switch", { name: "Enable m1" }));

    await vi.waitFor(() => {
        expect(rpc.updateProviderEndpoint.mock.lastCall?.[0]).toMatchObject({
            endpointId: ACME,
            models: [chatModel("m1", false), chatModel("m2")],
        });
    });
});

it("fetches upstream models for the open provider", async () => {
    const user = userEvent.setup();
    rpc.fetchModels.mockResolvedValue(["m1", "m9"]);
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.click(screen.getByRole("button", { name: "Fetch models" }));

    expect(
        await screen.findByRole("dialog", { name: "Add models" }),
    ).toBeDefined();
    expect(rpc.fetchModels.mock.lastCall?.[0]).toMatchObject({
        endpointId: ACME,
    });
});

it("keeps both of two model changes made before the first is stored", async () => {
    const user = userEvent.setup();
    const first = Promise.withResolvers<Provider>();
    rpc.listProviders.mockResolvedValue({
        providers: [
            provider("acme", "Acme", {
                models: [chatModel("m1"), chatModel("m2")],
            }),
        ],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    rpc.updateProviderEndpoint.mockReturnValueOnce(first.promise);
    renderPanel();

    await user.click(await screen.findByRole("switch", { name: "Enable m1" }));
    await user.click(screen.getByRole("switch", { name: "Enable m2" }));
    expect(rpc.updateProviderEndpoint).toHaveBeenCalledOnce();
    first.resolve(
        provider("acme", "Acme", {
            models: [chatModel("m1", false), chatModel("m2")],
        }),
    );

    await vi.waitFor(() => {
        expect(rpc.updateProviderEndpoint.mock.lastCall?.[0]).toMatchObject({
            models: [chatModel("m1", false), chatModel("m2", false)],
        });
    });
});

it("marks the model a save refuses until the changes are reverted", async () => {
    const user = userEvent.setup();
    rpc.updateProviderEndpoint.mockRejectedValueOnce(
        rpcFailure({
            invalid_fields: [
                {
                    field: { model_context_window: { model_index: 0 } },
                    rule: "out_of_range",
                },
            ],
        }),
    );
    renderPanel();
    await user.click(await screen.findByRole("switch", { name: "Enable m1" }));
    const row = within(screen.getByRole("group", { name: "m1" }));
    expect(await row.findByRole("alert")).toBeDefined();

    await user.click(await failedSave());
    expect(screen.queryByRole("button", { name: "Retry" })).toBeNull();
    await user.click(
        await screen.findByRole("button", { name: "Revert changes" }),
    );

    expect(row.queryByRole("alert")).toBeNull();
    expect(screen.queryByRole("button", { name: "Save failed" })).toBeNull();
});

it("saves pending edits before it checks or fetches", async () => {
    const user = userEvent.setup();
    rpc.checkProvider.mockResolvedValue();
    rpc.fetchModels.mockResolvedValue(["m1", "m9"]);
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });
    const apiKey = screen.getByLabelText("API key");

    await user.clear(apiKey);
    await user.type(apiKey, " sk-replaced ");
    expect(rpc.updateProviderEndpoint).not.toHaveBeenCalled();
    await user.click(check());

    expect(await screen.findByText("Provider responded")).toBeDefined();
    expect(rpc.updateProviderEndpoint).toHaveBeenCalledExactlyOnceWith({
        endpointId: ACME,
        apiKey: "sk-replaced",
    });
    expect(rpc.checkProvider).toHaveBeenCalledExactlyOnceWith({
        endpointId: ACME,
        model: "m1",
    });
    expect(apiKey).toHaveProperty("value", "sk-replaced");

    await user.type(screen.getByLabelText("Base URL"), "/v1");
    expect(screen.queryByText("Provider responded")).toBeNull();
    await user.click(fetchModels());
    expect(
        await screen.findByRole("dialog", { name: "Add models" }),
    ).toBeDefined();
    expect(rpc.updateProviderEndpoint.mock.lastCall?.[0]).toEqual({
        endpointId: ACME,
        baseUrl: "https://api.example.com/v1",
    });
});

it("neither checks, fetches, nor switches on while an edit is refused", async () => {
    const user = userEvent.setup();
    rpc.updateProviderEndpoint.mockRejectedValue(offline());
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });
    await user.type(screen.getByLabelText("API key"), "-2");

    await user.click(check());
    await user.click(fetchModels());
    await user.click(screen.getByRole("switch", { name: "Enable provider" }));
    await failedSave();

    expect(rpc.checkProvider).not.toHaveBeenCalled();
    expect(rpc.fetchModels).not.toHaveBeenCalled();
    expect(
        rpc.updateProviderEndpoint.mock.calls.every(
            ([{ enabled }]) => enabled === undefined,
        ),
    ).toBe(true);
});

it("saves the connection in one request once the focus leaves its fields", async () => {
    const user = userEvent.setup();
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.clear(screen.getByLabelText("API key"));
    await user.click(screen.getByRole("button", { name: "Show" }));
    await user.type(screen.getByLabelText("Request path"), " /v2/chat ");
    expect(rpc.updateProviderEndpoint).not.toHaveBeenCalled();
    await leaveField();

    await saved();
    expect(rpc.updateProviderEndpoint).toHaveBeenCalledExactlyOnceWith({
        endpointId: ACME,
        apiKey: "",
        apiPath: "/v2/chat",
    });
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "");
    expect(screen.getByLabelText("Request path")).toHaveProperty(
        "value",
        "/v2/chat",
    );
    expect(
        screen
            .getByRole("switch", { name: "Enable provider" })
            .getAttribute("aria-checked"),
    ).toBe("true");
});

it("sends nothing for an edit that was taken back or only adds spaces", async () => {
    const user = userEvent.setup();
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.type(screen.getByLabelText("Base URL"), "x{Backspace}");
    await user.type(screen.getByLabelText("API key"), "  ");
    await user.type(screen.getByLabelText("Provider name"), "  ");
    await leaveField();

    expect(rpc.updateProviderEndpoint).not.toHaveBeenCalled();
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "sk-acme");
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "Acme",
    );
});

it("keeps what is typed while the save before it runs", async () => {
    const user = userEvent.setup();
    const first = Promise.withResolvers<Provider>();
    rpc.updateProviderEndpoint.mockReturnValueOnce(first.promise);
    renderPanel();
    const apiKey = await screen.findByLabelText("API key");

    await user.type(apiKey, "-2{Enter}3");
    first.resolve(provider("acme", "Acme", { apiKey: "sk-acme-2" }));
    await saved();
    expect(apiKey).toHaveProperty("value", "sk-acme-23");

    await leaveField();
    expect(rpc.updateProviderEndpoint.mock.lastCall?.[0]).toEqual({
        endpointId: ACME,
        apiKey: "sk-acme-23",
    });
});

it("shows a refused base URL under the field until it is edited", async () => {
    const user = userEvent.setup();
    rpc.updateProviderEndpoint.mockRejectedValueOnce(
        rpcFailure(
            {
                invalid_fields: [
                    { field: "provider_base_url", rule: "malformed" },
                ],
            },
            "base URL must be http(s)",
        ),
    );
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    const baseUrl = screen.getByLabelText("Base URL");
    await user.clear(baseUrl);
    await user.type(baseUrl, "api.example.com{Enter}");

    expect(
        await screen.findByText("Base URL is not in a valid format"),
    ).toBeDefined();
    expect(baseUrl.getAttribute("aria-invalid")).toBe("true");
    expect(await failedSave()).toBeDefined();

    await user.type(baseUrl, "/v1");
    expect(screen.queryByRole("alert")).toBeNull();

    await user.clear(baseUrl);
    await user.type(baseUrl, "https://api.example.com");
    await leaveField();
    expect(screen.queryByRole("button", { name: "Save failed" })).toBeNull();
    expect(rpc.updateProviderEndpoint).toHaveBeenCalledOnce();
});

it("keeps edits that could not be saved until they are reverted", async () => {
    const user = userEvent.setup();
    rpc.updateProviderEndpoint.mockRejectedValue(offline());
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.type(screen.getByLabelText("API key"), "-new");
    await leaveField();
    await failedSave();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.getByLabelText("API key")).toHaveProperty(
        "value",
        "sk-acme-new",
    );

    await answerFailure("Revert changes");
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "sk-acme");
    expect(screen.queryByRole("button", { name: "Save failed" })).toBeNull();
});

it("keeps the reasons open without sending a refused edit again", async () => {
    const user = userEvent.setup();
    rpc.updateProviderEndpoint.mockRejectedValue(offline());
    renderPanel();
    await user.type(await screen.findByLabelText("API key"), "-new{Enter}");

    await user.click(await failedSave());
    expect(
        await screen.findByRole("dialog", { name: "Save failed" }),
    ).toBeDefined();
    await leaveField();

    expect(rpc.updateProviderEndpoint).toHaveBeenCalledOnce();
});

it("lets the engine pick the name of a provider whose name is cleared", async () => {
    const user = userEvent.setup();
    rpc.updateProvider.mockResolvedValue(provider("acme", "acme"));
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.clear(screen.getByLabelText("Provider name"));
    await user.keyboard("{Enter}");

    await vi.waitFor(() => {
        expect(rpc.updateProvider).toHaveBeenCalledExactlyOnceWith({
            id: "acme",
            name: "",
        });
    });
    expect(
        await screen.findByRole("heading", { level: 1, name: "acme" }),
    ).toBeDefined();
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "acme",
    );
});

const confirmation = async (title: string) =>
    within(await screen.findByRole("alertdialog", { name: title }));

it("deletes the provider once the dialog is confirmed", async () => {
    const user = userEvent.setup();
    rpc.deleteProvider.mockResolvedValue();
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.click(screen.getByRole("button", { name: "Delete provider" }));
    await user.click(
        (await confirmation("Delete provider?")).getByRole("button", {
            name: "Cancel",
        }),
    );
    await vi.waitFor(() => {
        expect(screen.queryByRole("alertdialog")).toBeNull();
    });
    expect(rpc.deleteProvider).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Delete provider" }));
    await user.click(
        (await confirmation("Delete provider?")).getByRole("button", {
            name: "Delete provider",
        }),
    );

    expect(await screen.findByRole("heading", { name: "Beta" })).toBeDefined();
    expect(rpc.deleteProvider).toHaveBeenCalledExactlyOnceWith({ id: "acme" });
});

it("shows a failed delete in the save status", async () => {
    const user = userEvent.setup();
    rpc.deleteProvider.mockRejectedValue(offline());
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.click(screen.getByRole("button", { name: "Delete provider" }));
    await user.click(
        (await confirmation("Delete provider?")).getByRole("button", {
            name: "Delete provider",
        }),
    );

    await answerFailure("Revert changes");
    expect(screen.getByRole("heading", { name: "Acme" })).toBeDefined();
});

it("shows a predefined provider with editable models and no deletion, and requires a key to enable", async () => {
    rpc.listProviders.mockResolvedValue({
        providers: [predefinedProvider(), provider("acme", "Acme")],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    renderPanel();

    expect(
        await screen.findByRole("heading", { name: "DeepSeek" }),
    ).toBeDefined();
    expect(screen.getByText("Predefined")).toBeDefined();
    expect(screen.getByText("Custom")).toBeDefined();
    expect(screen.getByText("Anthropic Messages")).toBeDefined();
    expect(
        screen
            .getByRole("switch", { name: "Enable provider" })
            .getAttribute("aria-disabled"),
    ).toBe("true");
    expect(
        screen.getByText("Add an API key to enable this provider"),
    ).toBeDefined();
    expect(screen.getByLabelText("Base URL")).toHaveProperty(
        "value",
        "https://api.deepseek.com/anthropic",
    );
    expect(
        screen.getByRole("switch", { name: "Enable deepseek-flash" }),
    ).toBeDefined();
    expect(screen.getByRole("button", { name: "Add model" })).toBeDefined();
    expect(
        screen.queryByRole("button", { name: "Delete provider" }),
    ).toBeNull();
    expect(screen.queryByRole("button", { name: "Reset" })).toBeNull();
});

const multiFormatProvider = (messages: ProviderFixture = {}): Provider =>
    wireProvider({
        id: "deepseek",
        name: "DeepSeek",
        builtin: true,
        endpoints: [
            wireEndpoint("deepseek", {
                enabled: false,
                baseUrl: "https://api.deepseek.com",
                apiPath: "/beta/chat",
                models: [chatModel("deepseek-chat")],
            }),
            wireEndpoint("deepseek", {
                apiFormat: "anthropic-messages",
                apiKey: "sk-ds",
                baseUrl: "https://api.deepseek.com/anthropic",
                models: [chatModel("deepseek-flash")],
                ...messages,
            }),
        ],
    });

const listMultiFormatProvider = () =>
    rpc.listProviders.mockResolvedValue({
        providers: [multiFormatProvider()],
        capabilityCatalog: [],
        paramCatalog: [],
    });

const openTab = () => screen.getByRole("tab", { selected: true }).textContent;

const tabNames = () =>
    screen.getAllByRole("tab").map(({ textContent }) => textContent);

const pickFormat = (name: string) =>
    userEvent.setup().click(screen.getByRole("tab", { name }));

it("opens the first endpoint and shows another one without saving anything", async () => {
    const user = userEvent.setup();
    listMultiFormatProvider();
    rpc.checkProvider.mockResolvedValue();
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });
    expect(tabNames()).toEqual(["Chat Completions", "Anthropic"]);
    expect(openTab()).toBe("Chat Completions");
    expect(screen.queryByRole("button", { name: "Add format" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Remove format" })).toBeNull();
    expect(screen.getByLabelText("Request path")).toHaveProperty(
        "value",
        "/beta/chat",
    );
    expect(
        screen
            .getByRole("switch", { name: "Enable provider" })
            .getAttribute("aria-disabled"),
    ).toBe("true");
    expect(screen.getByText("Disabled")).toBeDefined();

    await pickFormat("Anthropic");
    expect(
        await screen.findByRole("switch", { name: "Enable deepseek-flash" }),
    ).toBeDefined();
    expect(screen.getByText("Anthropic Messages")).toBeDefined();
    expect(screen.getByText(DEEPSEEK)).toBeDefined();
    expect(screen.getByText("Enabled")).toBeDefined();
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "sk-ds");
    await user.click(check());
    await screen.findByText("Provider responded");
    expect(rpc.updateProviderEndpoint).not.toHaveBeenCalled();

    await pickFormat("Chat Completions");
    expect(screen.queryByText("Provider responded")).toBeNull();
    await user.click(
        screen.getByRole("switch", { name: "Enable deepseek-chat" }),
    );
    expect(rpc.updateProviderEndpoint).toHaveBeenCalledExactlyOnceWith({
        endpointId: "deepseek:openai-chat-completions",
        models: [chatModel("deepseek-chat", false)],
    });
});

it("returns to the first endpoint from the directory", async () => {
    const user = userEvent.setup();
    listMultiFormatProvider();
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });
    await pickFormat("Anthropic");
    await vi.waitFor(() => expect(openTab()).toBe("Anthropic"));

    await user.click(screen.getByRole("button", { name: /^DeepSeek/u }));

    expect(openTab()).toBe("Chat Completions");
});

it("saves pending edits of an endpoint before another one opens", async () => {
    const user = userEvent.setup();
    listMultiFormatProvider();
    rpc.updateProviderEndpoint.mockResolvedValue(
        multiFormatProvider({ apiKey: "sk-ds-new" }),
    );
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });
    await pickFormat("Anthropic");

    await user.type(screen.getByLabelText("API key"), "-new");
    await pickFormat("Chat Completions");

    await vi.waitFor(() => expect(openTab()).toBe("Chat Completions"));
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "");
    expect(rpc.updateProviderEndpoint).toHaveBeenCalledExactlyOnceWith({
        endpointId: DEEPSEEK,
        apiKey: "sk-ds-new",
    });
    await pickFormat("Anthropic");
    await vi.waitFor(() => {
        expect(screen.getByLabelText("API key")).toHaveProperty(
            "value",
            "sk-ds-new",
        );
    });
});

it("keeps an endpoint open while its edits cannot be saved", async () => {
    const user = userEvent.setup();
    listMultiFormatProvider();
    rpc.updateProviderEndpoint.mockRejectedValue(offline());
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });

    await user.type(screen.getByLabelText("API key"), "sk-new");
    await pickFormat("Anthropic");
    await failedSave();

    expect(openTab()).toBe("Chat Completions");
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "sk-new");
});

it("retries a failed toggle on the endpoint it was made on", async () => {
    const user = userEvent.setup();
    listMultiFormatProvider();
    rpc.updateProviderEndpoint
        .mockRejectedValueOnce(offline())
        .mockResolvedValue(multiFormatProvider({ enabled: false }));
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });
    await pickFormat("Anthropic");

    await user.click(screen.getByRole("switch", { name: "Enable provider" }));
    await failedSave();
    await pickFormat("Chat Completions");
    await answerFailure("Retry");

    await vi.waitFor(() => {
        expect(rpc.updateProviderEndpoint.mock.calls).toEqual([
            [{ endpointId: DEEPSEEK, enabled: false }],
            [{ endpointId: DEEPSEEK, enabled: false }],
        ]);
    });
});

it("shows a predefined provider with a single format without tabs", async () => {
    rpc.listProviders.mockResolvedValue({
        providers: [predefinedProvider()],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });

    expect(screen.queryByRole("tablist")).toBeNull();
    expect(screen.queryByRole("button", { name: "Add format" })).toBeNull();
    expect(screen.getByText("Anthropic Messages")).toBeDefined();
});

const relay = (
    formats: readonly ApiFormat[],
    enabled: readonly ApiFormat[] = [],
) =>
    wireProvider({
        id: "relay",
        name: "Relay",
        endpoints: formats.map((apiFormat) =>
            wireEndpoint("relay", {
                apiFormat,
                enabled: enabled.includes(apiFormat),
                baseUrl: "https://relay.dev/v1",
            }),
        ),
    });

const FORMATS = [
    "openai-responses",
    "openai-chat-completions",
    "anthropic-messages",
    "google-generative-ai",
] as const;

/** Lists `formats` on one custom provider and adds and removes them there. */
const renderRelay = async (formats: readonly ApiFormat[]) => {
    let current = formats;
    rpc.listProviders.mockResolvedValue({
        providers: [relay(formats)],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    rpc.addProviderEndpoint.mockImplementation(({ apiFormat }) => {
        current = FORMATS.filter(
            (format) => format === apiFormat || current.includes(format),
        );
        return Promise.resolve(relay(current));
    });
    rpc.removeProviderEndpoint.mockImplementation(({ endpointId }) => {
        current = current.filter((format) => endpointId !== `relay:${format}`);
        return Promise.resolve(relay(current));
    });
    renderPanel();
    await screen.findByRole("heading", { name: "Relay" });
};

const openFormatMenu = () =>
    userEvent.setup().click(screen.getByRole("button", { name: "Add format" }));

const addFormat = async (name: string) => {
    await openFormatMenu();
    await userEvent
        .setup()
        .click(await screen.findByRole("menuitem", { name }));
};

const removeFormat = async (name: string) => {
    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: "Remove format" }));
    const dialog = await confirmation(`Remove ${name}?`);
    expect(
        dialog.getByText(
            "The API key and models for this format will be deleted.",
        ),
    ).toBeDefined();
    await user.click(dialog.getByRole("button", { name: "Remove format" }));
};

it("counts the enabled endpoints of a provider with several in the directory", async () => {
    rpc.listProviders.mockResolvedValue({
        providers: [
            { ...relay(FORMATS.slice(0, 2)), id: "none", name: "None" },
            {
                ...relay(FORMATS.slice(0, 2), ["openai-responses"]),
                id: "one",
                name: "One",
            },
            {
                ...relay(FORMATS.slice(0, 1), ["openai-responses"]),
                id: "single",
                name: "Single",
            },
        ],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    renderPanel();
    await screen.findByRole("heading", { name: "None" });

    expect(
        ["None", "One", "Single"].map(
            (name) =>
                screen.getByRole("button", {
                    name: new RegExp(`^${name}`, "u"),
                }).textContent,
        ),
    ).toEqual(["None", "One1/2", "Single"]);
});

it("adds formats to a custom provider in canonical order until it has all of them", async () => {
    await renderRelay(["openai-chat-completions"]);
    expect(tabNames()).toEqual(["Chat Completions"]);
    expect(screen.queryByRole("button", { name: "Remove format" })).toBeNull();

    await openFormatMenu();
    expect(
        (await screen.findAllByRole("menuitem")).map(
            ({ textContent }) => textContent,
        ),
    ).toEqual([
        "OpenAI Responses",
        "Anthropic Messages",
        "Google Generative AI",
    ]);
    await userEvent.setup().keyboard("{Escape}");

    await addFormat("Google Generative AI");
    await vi.waitFor(() => expect(openTab()).toBe("Google"));
    expect(rpc.addProviderEndpoint).toHaveBeenCalledExactlyOnceWith({
        providerId: "relay",
        apiFormat: "google-generative-ai",
        baseUrl: "https://relay.dev/v1",
    });
    expect(screen.getByRole("tab", { selected: true }).dataset.entering).toBe(
        "",
    );
    await addFormat("OpenAI Responses");
    await vi.waitFor(() => expect(openTab()).toBe("Responses"));
    await addFormat("Anthropic Messages");
    await vi.waitFor(() => expect(openTab()).toBe("Anthropic"));

    expect(tabNames()).toEqual([
        "Responses",
        "Chat Completions",
        "Anthropic",
        "Google",
    ]);
    expect(screen.queryByRole("button", { name: "Add format" })).toBeNull();
});

it.each([
    ["Google", "Google Generative AI", "Anthropic"],
    ["Anthropic", "Anthropic Messages", "Chat Completions"],
    ["Responses", "OpenAI Responses", "Chat Completions"],
])("opens the neighbor of the removed %s tab", async (tab, name, next) => {
    await renderRelay(FORMATS);
    await pickFormat(tab);
    await vi.waitFor(() => expect(openTab()).toBe(tab));

    await removeFormat(name);

    await vi.waitFor(() => expect(tabNames()).not.toContain(tab));
    expect(openTab()).toBe(next);
});

it("adds no format while an edit is refused, and drops that edit with its endpoint", async () => {
    const user = userEvent.setup();
    await renderRelay(["openai-responses", "openai-chat-completions"]);
    rpc.updateProviderEndpoint.mockRejectedValue(offline());

    await user.click(screen.getByRole("switch", { name: "Enable provider" }));
    await failedSave();
    await user.type(screen.getByLabelText("API key"), "sk-lost");
    await addFormat("Anthropic Messages");
    await failedSave();
    expect(rpc.addProviderEndpoint).not.toHaveBeenCalled();
    expect(openTab()).toBe("Responses");

    await removeFormat("OpenAI Responses");
    await vi.waitFor(() => expect(tabNames()).toEqual(["Chat Completions"]));
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "");
    await saved();
    expect(screen.queryByRole("button", { name: "Save failed" })).toBeNull();
});

it("keeps the open format when adding another one fails, also once it is retried", async () => {
    await renderRelay(["openai-responses"]);
    rpc.addProviderEndpoint.mockRejectedValueOnce(offline());

    await addFormat("Anthropic Messages");
    await failedSave();
    expect(tabNames()).toEqual(["Responses"]);

    await answerFailure("Retry");
    await vi.waitFor(() =>
        expect(tabNames()).toEqual(["Responses", "Anthropic"]),
    );
    expect(openTab()).toBe("Responses");
});

it("keeps the fields mounted while switches change", async () => {
    const user = userEvent.setup();
    renderPanel();
    const apiKey = await screen.findByLabelText("API key");

    await user.click(screen.getByRole("switch", { name: "Enable provider" }));
    await user.click(screen.getByRole("switch", { name: "Enable m1" }));
    await saved();

    expect(screen.getByLabelText("API key")).toBe(apiKey);
});

it("resets a modified predefined provider after confirming, discarding unsaved edits", async () => {
    const user = userEvent.setup();
    rpc.listProviders.mockResolvedValue({
        providers: [
            predefinedProvider({
                apiKey: "sk-ds",
                name: "My DeepSeek",
                resettable: true,
            }),
        ],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    rpc.updateProviderEndpoint.mockRejectedValue(offline());
    rpc.resetProvider
        .mockRejectedValueOnce(offline())
        .mockResolvedValue(predefinedProvider());
    renderPanel();
    await screen.findByRole("heading", { name: "My DeepSeek" });

    await user.type(screen.getByLabelText("Base URL"), "/v2");
    await user.click(screen.getByRole("button", { name: "Reset" }));
    expect(rpc.resetProvider).not.toHaveBeenCalled();
    await user.click(
        (await confirmation("Reset provider?")).getByRole("button", {
            name: "Reset",
        }),
    );
    expect(screen.getByLabelText("Base URL")).toHaveProperty(
        "value",
        "https://api.deepseek.com/anthropic",
    );
    await answerFailure("Retry");

    expect(
        await screen.findByRole("heading", { name: "DeepSeek" }),
    ).toBeDefined();
    expect(rpc.resetProvider).toHaveBeenLastCalledWith({ id: "deepseek" });
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "DeepSeek",
    );
    expect(screen.getByLabelText("Base URL")).toHaveProperty(
        "value",
        "https://api.deepseek.com/anthropic",
    );
    expect(screen.queryByRole("button", { name: "Save failed" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Reset" })).toBeNull();
});

it("saves a typed predefined key before enabling, and turns off without one", async () => {
    const user = userEvent.setup();
    rpc.listProviders.mockResolvedValue({
        providers: [predefinedProvider()],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    rpc.updateProviderEndpoint
        .mockResolvedValueOnce(predefinedProvider({ apiKey: "sk-new" }))
        .mockResolvedValueOnce(
            predefinedProvider({ apiKey: "sk-new", enabled: true }),
        )
        .mockResolvedValueOnce(predefinedProvider());
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });
    const enabled = screen.getByRole("switch", { name: "Enable provider" });
    expect(check()).toHaveProperty("disabled", true);

    await user.type(screen.getByLabelText("API key"), " sk-new ");
    expect(check()).toHaveProperty("disabled", false);
    await user.click(enabled);
    await vi.waitFor(() => {
        expect(enabled.getAttribute("aria-checked")).toBe("true");
    });
    expect(rpc.updateProviderEndpoint.mock.calls).toEqual([
        [{ endpointId: DEEPSEEK, apiKey: "sk-new" }],
        [{ endpointId: DEEPSEEK, enabled: true }],
    ]);
    expect(
        screen.queryByText("Add an API key to enable this provider"),
    ).toBeNull();

    await user.clear(screen.getByLabelText("API key"));
    await leaveField();
    await vi.waitFor(() => {
        expect(enabled.getAttribute("aria-checked")).toBe("false");
    });
    expect(rpc.updateProviderEndpoint.mock.lastCall?.[0]).toEqual({
        endpointId: DEEPSEEK,
        apiKey: "",
    });
    expect(check()).toHaveProperty("disabled", true);
    expect(
        screen.getByText("Add an API key to enable this provider"),
    ).toBeDefined();
});

it("renders load failure with retry action that recovers the provider panel", async () => {
    const user = userEvent.setup();
    rpc.listProviders.mockRejectedValueOnce(offline());
    renderPanel();

    expect(await screen.findByText(OFFLINE_TEXT)).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByRole("heading", { name: "Acme" })).toBeDefined();
});

const discardDialog = () => screen.queryByRole("alertdialog");

const answerDiscard = async (name: "Discard" | "Keep editing") => {
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name }));
    await vi.waitFor(() => {
        expect(discardDialog()).toBeNull();
    });
};

const editName = async (text: string) => {
    const user = userEvent.setup();
    await user.type(await screen.findByLabelText("Provider name"), text);
};

const renderTwoProviders = () => {
    rpc.listProviders.mockResolvedValue({
        providers: [provider("acme", "Acme"), provider("beta", "Beta")],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    render(
        <TooltipProvider>
            <ProviderPanel initialSelectedId={null} />
        </TooltipProvider>,
    );
};

it("saves edits on the way to another provider without asking", async () => {
    const user = userEvent.setup();
    const saving = Promise.withResolvers<Provider>();
    rpc.updateProvider.mockReturnValueOnce(saving.promise);
    renderTwoProviders();
    await editName(" 2");

    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    expect(screen.getByRole("heading", { name: "Acme" })).toBeDefined();
    saving.resolve(provider("acme", "Acme 2"));

    expect(await screen.findByRole("heading", { name: "Beta" })).toBeDefined();
    expect(discardDialog()).toBeNull();
    await saved();
    expect(screen.getByRole("button", { name: /^Acme 2/u })).toBeDefined();
});

it("asks before another provider replaces edits that cannot be saved", async () => {
    const user = userEvent.setup();
    rpc.updateProvider.mockRejectedValue(offline());
    renderTwoProviders();
    await editName(" 2");

    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    expect(
        await screen.findByText("Unsaved changes on this page will be lost."),
    ).toBeDefined();
    await answerDiscard("Keep editing");
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "Acme 2",
    );

    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    await answerDiscard("Discard");
    expect(screen.getByRole("heading", { name: "Beta" })).toBeDefined();
    expect(screen.queryByRole("button", { name: "Save failed" })).toBeNull();

    await user.click(screen.getByRole("button", { name: /^Acme/u }));
    expect(discardDialog()).toBeNull();
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "Acme",
    );
});

it("asks on the way from the new provider page", async () => {
    const user = userEvent.setup();
    renderTwoProviders();
    await screen.findByRole("heading", { name: "Acme" });

    await user.click(screen.getByRole("button", { name: "New provider" }));
    await editName("Corp");
    await user.click(screen.getByRole("button", { name: "New provider" }));
    expect(discardDialog()).toBeNull();
    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    await answerDiscard("Keep editing");
    expect(screen.getByRole("heading", { name: "Corp" })).toBeDefined();

    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    await answerDiscard("Discard");
    expect(screen.getByRole("heading", { name: "Beta" })).toBeDefined();
});

it("asks before leaving a provider being created, but not once it is", async () => {
    const user = userEvent.setup();
    const refused = Promise.withResolvers<Provider>();
    const created = Promise.withResolvers<Provider>();
    rpc.createProvider
        .mockReturnValueOnce(refused.promise)
        .mockReturnValueOnce(created.promise);
    renderTwoProviders();
    await user.click(
        await screen.findByRole("button", { name: "New provider" }),
    );
    await editName("Corp");
    const save = () =>
        user.click(screen.getByRole("button", { name: "Create" }));

    await save();
    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    await answerDiscard("Keep editing");
    refused.reject(new RpcError(ENGINE_DISCONNECTED));
    await vi.waitFor(() => {
        expect(screen.getByRole("button", { name: "Create" })).toHaveProperty(
            "disabled",
            false,
        );
    });
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "Corp",
    );

    await save();
    created.resolve(provider("corp", "Corp"));
    expect(await screen.findByRole("button", { name: /^Corp/u })).toBeDefined();
    expect(discardDialog()).toBeNull();
    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    expect(discardDialog()).toBeNull();
    expect(screen.getByRole("heading", { name: "Beta" })).toBeDefined();
});

it("filters predefined and custom providers by name or identifier and keeps New provider available", async () => {
    const user = userEvent.setup();
    rpc.listProviders.mockResolvedValue({
        providers: [
            predefinedProvider({ name: "DeepSeek" }),
            provider("acme-relay", "Gateway"),
            provider("beta", "Beta"),
        ],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });

    const search = screen.getByRole("searchbox", { name: "Search providers…" });
    await user.type(search, "  relay ");
    expect(screen.getByRole("button", { name: /^Gateway/u })).toBeDefined();
    expect(screen.queryByRole("button", { name: /^DeepSeek/u })).toBeNull();
    expect(screen.queryByRole("button", { name: /^Beta/u })).toBeNull();
    expect(screen.queryByText("Predefined")).toBeNull();
    expect(screen.getByText("Custom")).toBeDefined();

    await user.clear(search);
    await user.type(search, "deep");
    expect(screen.getByRole("button", { name: /^DeepSeek/u })).toBeDefined();
    expect(screen.queryByRole("button", { name: /^Gateway/u })).toBeNull();
    expect(screen.getByText("Predefined")).toBeDefined();
    expect(screen.queryByText("Custom")).toBeNull();

    await user.clear(search);
    await user.type(search, "no-such-provider");
    expect(screen.queryByRole("button", { name: /^DeepSeek/u })).toBeNull();
    expect(screen.queryByRole("button", { name: /^Gateway/u })).toBeNull();
    expect(screen.queryByText("Predefined")).toBeNull();
    expect(screen.queryByText("Custom")).toBeNull();
    expect(screen.getByRole("button", { name: "New provider" })).toBeDefined();

    await user.clear(search);
    expect(screen.getByRole("button", { name: /^DeepSeek/u })).toBeDefined();
    expect(screen.getByRole("button", { name: /^Gateway/u })).toBeDefined();
    expect(screen.getByRole("button", { name: /^Beta/u })).toBeDefined();
});

it("drops what is typed for a provider while it is deleted", async () => {
    const user = userEvent.setup();
    const deleting = Promise.withResolvers<undefined>();
    rpc.deleteProvider.mockReturnValueOnce(deleting.promise);
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });
    await user.click(screen.getByRole("button", { name: "Delete provider" }));
    await user.click(
        (await confirmation("Delete provider?")).getByRole("button", {
            name: "Delete provider",
        }),
    );
    await vi.waitFor(() => {
        expect(screen.queryByRole("alertdialog")).toBeNull();
    });

    await user.type(screen.getByLabelText("API key"), "-lost");
    await user.type(screen.getByLabelText("Provider name"), " lost");
    deleting.resolve(undefined);

    expect(await screen.findByRole("heading", { name: "Beta" })).toBeDefined();
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "");
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "Beta",
    );
    await leaveField();
    await saved();
    expect(rpc.updateProviderEndpoint).not.toHaveBeenCalled();
    expect(rpc.updateProvider).not.toHaveBeenCalled();
});

it("keeps the refused edits of a vanished provider away from the next one", async () => {
    const user = userEvent.setup();
    rpc.updateProviderEndpoint.mockRejectedValueOnce(
        rpcFailure({
            invalid_fields: [{ field: "provider_base_url", rule: "malformed" }],
        }),
    );
    renderPanel();
    await user.type(await screen.findByLabelText("API key"), "-secret");
    await user.type(screen.getByLabelText("Base URL"), "?{Enter}");
    expect(
        await screen.findByText("Base URL is not in a valid format"),
    ).toBeDefined();
    await user.type(screen.getByLabelText("Provider name"), " 2");

    act(() => {
        useProviderStore.setState(({ data }) => ({
            data: mapReady(data, (catalog) => ({
                ...catalog,
                list: catalog.list.filter(({ id }) => id !== "acme"),
            })),
        }));
    });

    expect(await screen.findByRole("heading", { name: "Beta" })).toBeDefined();
    expect(screen.queryByText("Base URL is not in a valid format")).toBeNull();
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "");
    expect(screen.getByLabelText("Base URL")).toHaveProperty(
        "value",
        "https://api.example.com",
    );
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "Beta",
    );

    await user.type(screen.getByLabelText("Request path"), "/v2/chat{Enter}");
    await vi.waitFor(() => {
        expect(rpc.updateProviderEndpoint.mock.lastCall?.[0]).toEqual({
            endpointId: "beta:openai-chat-completions",
            apiPath: "/v2/chat",
        });
    });
});

const chatKeySaved = (apiKey: string): Provider => {
    const [chat, ...others] = multiFormatProvider().endpoints;
    return {
        ...multiFormatProvider(),
        endpoints: [{ ...chat!, apiKey }, ...others],
    };
};

it("keeps what is typed while another endpoint opens on its own endpoint", async () => {
    const user = userEvent.setup();
    listMultiFormatProvider();
    const saving = Promise.withResolvers<Provider>();
    rpc.updateProviderEndpoint
        .mockReturnValueOnce(saving.promise)
        .mockResolvedValue(chatKeySaved("sk-1-2"));
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });
    await user.type(screen.getByLabelText("API key"), "sk-1");
    await pickFormat("Anthropic");
    await user.type(screen.getByLabelText("API key"), "-2");
    saving.resolve(chatKeySaved("sk-1"));

    await vi.waitFor(() => expect(openTab()).toBe("Anthropic"));
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "sk-ds");
    await pickFormat("Chat Completions");
    await vi.waitFor(() => expect(openTab()).toBe("Chat Completions"));
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "sk-1-2");
    expect(rpc.updateProviderEndpoint.mock.lastCall?.[0]).toEqual({
        endpointId: "deepseek:openai-chat-completions",
        apiKey: "sk-1-2",
    });
});

/** Starts creating "Corp" and leaves for Beta before the engine answers. */
const leaveWhileCreating = async () => {
    const user = userEvent.setup();
    const creating = Promise.withResolvers<Provider>();
    rpc.createProvider.mockReturnValueOnce(creating.promise);
    renderTwoProviders();
    await user.click(
        await screen.findByRole("button", { name: "New provider" }),
    );
    await editName("Corp");
    await user.click(screen.getByRole("button", { name: "Create" }));
    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    await answerDiscard("Discard");
    expect(screen.getByRole("heading", { name: "Beta" })).toBeDefined();
    return creating;
};

it("lists a provider created in the background without opening it", async () => {
    const creating = await leaveWhileCreating();

    creating.resolve(provider("corp", "Corp"));

    expect(await screen.findByRole("button", { name: /^Corp/u })).toBeDefined();
    expect(screen.getByRole("heading", { name: "Beta" })).toBeDefined();
});

it("keeps a newer provider form open once an earlier creation ends", async () => {
    const user = userEvent.setup();
    const creating = await leaveWhileCreating();
    await user.click(screen.getByRole("button", { name: "New provider" }));
    expect(screen.getByLabelText("Provider name")).toHaveProperty("value", "");
    await editName("Newer");

    creating.resolve(provider("corp", "Corp"));

    expect(await screen.findByRole("button", { name: /^Corp/u })).toBeDefined();
    expect(screen.getByRole("heading", { name: "Newer" })).toBeDefined();
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "Newer",
    );
});

it("returns to the open provider and format when creating is canceled", async () => {
    const user = userEvent.setup();
    listMultiFormatProvider();
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });
    await pickFormat("Anthropic");
    await vi.waitFor(() => expect(openTab()).toBe("Anthropic"));

    await user.click(screen.getByRole("button", { name: "New provider" }));
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(openTab()).toBe("Anthropic");
});

it("explains in the picker why picked models could not be saved", async () => {
    const user = userEvent.setup();
    rpc.fetchModels.mockResolvedValue(["m1", "m9"]);
    rpc.updateProviderEndpoint.mockRejectedValueOnce(offline());
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });
    await user.click(fetchModels());
    const dialog = within(
        await screen.findByRole("dialog", { name: "Add models" }),
    );
    await user.click(dialog.getByRole("checkbox", { name: "m9" }));
    await user.click(dialog.getByRole("button", { name: "Add 1 model" }));

    expect((await dialog.findByRole("alert")).textContent).toContain(
        OFFLINE_TEXT,
    );
    await user.click(dialog.getByRole("button", { name: "Add 1 model" }));

    expect(
        await screen.findByRole("switch", { name: "Enable m9" }),
    ).toBeDefined();
    await vi.waitFor(() => {
        expect(screen.queryByRole("dialog")).toBeNull();
    });
    await saved();
    expect(screen.queryByRole("button", { name: "Save failed" })).toBeNull();
});
