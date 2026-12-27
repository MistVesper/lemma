import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { CapabilityCatalogItem } from "@/gen/wire/CapabilityCatalogItem";
import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { Provider } from "@/gen/wire/Provider";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { rpcFailure } from "@/testing/engine";
import { wireCapabilities, wireModel, wireProvider } from "@/testing/wire";
import { Toaster, TooltipProvider } from "@/ui";

import { useProviderStore } from "../store";
import { ProviderPanel } from "./ProviderPanel";

interface UpdateRequest {
    id: string;
    apiFormat?: ApiFormat | undefined;
    name?: string | undefined;
    apiKey?: string | undefined;
    baseUrl?: string | undefined;
    apiPath?: string | undefined;
    modelsPath?: string | undefined;
    enabled?: boolean | undefined;
    models?: Model[] | undefined;
}

interface ProviderFixture {
    enabled?: boolean;
    apiKey?: string;
    identifier?: string;
    apiFormat?: ApiFormat;
    baseUrl?: string;
    apiPath?: string;
    modelsPath?: string;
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
    updateProvider: vi.fn<(req: UpdateRequest) => Promise<Provider>>(),
    resetProvider: vi.fn<(req: { id: string }) => Promise<Provider>>(),
    deleteProvider: vi.fn<(req: { id: string }) => Promise<void>>(),
    fetchModels: vi.fn<(req: { id: string }) => Promise<string[]>>(),
    newModels:
        vi.fn<
            (req: {
                apiFormat: ApiFormat;
                baseUrl: string;
                ids: string[];
            }) => Promise<Model[]>
        >(),
    checkProvider:
        vi.fn<(req: { id: string; model: string }) => Promise<void>>(),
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
        source: "custom",
        enabled,
        apiKey,
        apiFormat: "openai-chat-completions",
        identifier: id,
        name,
        baseUrl: "https://api.example.com",
        models: [chatModel("m1", true)],
        ...patch,
    });

const predefinedProvider = ({
    enabled = false,
    apiKey = "",
    name = "DeepSeek",
    presetModified = false,
}: {
    enabled?: boolean;
    apiKey?: string;
    name?: string;
    presetModified?: boolean;
} = {}) =>
    wireProvider({
        id: "deepseek-id",
        source: "predefined",
        enabled,
        apiKey,
        identifier: "deepseek",
        name,
        presetModified,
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

const renderPanel = (initialSelectedId: string | null = null) =>
    render(
        <TooltipProvider>
            <Toaster />
            <ProviderPanel initialSelectedId={initialSelectedId} />
        </TooltipProvider>,
    );

const offline = () => new RpcError(ENGINE_DISCONNECTED);

const check = () => screen.getByRole("button", { name: "Check" });
const fetchModels = () =>
    screen.getByRole("button", { name: "Fetch model list" });
const OFFLINE_TEXT = "Connection failed, try again";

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
    rpc.updateProvider.mockImplementation(
        ({ id, models, apiKey, ...fields }) => {
            if (id === "deepseek-id") {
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
    expect(screen.getByText("Custom provider")).toBeDefined();
    expect(screen.getByText("Enabled")).toBeDefined();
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
        screen.getByText("Authentication key for requests to the provider."),
    ).toBeDefined();
    expect(
        screen
            .getByRole("button", { name: /^Acme/u })
            .getAttribute("aria-pressed"),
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

    expect(await screen.findByText("No providers yet.")).toBeDefined();
    expect(
        screen.getByText("Add a custom provider to start chatting."),
    ).toBeDefined();
    const createButtons = screen.getAllByRole("button", {
        name: "New provider",
    });
    await user.click(createButtons.at(-1)!);

    expect(
        screen.getByRole("heading", { level: 1, name: "New provider" }),
    ).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.getByText("No providers yet.")).toBeDefined();
});

it("creates a provider and opens it, falling back to identifier in the directory", async () => {
    const user = userEvent.setup();
    rpc.createProvider.mockResolvedValue(
        provider("corp", "", { apiPath: "/custom/chat", models: [] }),
    );
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.click(screen.getByRole("button", { name: "New provider" }));
    expect(
        screen
            .getByRole("button", { name: /^Acme/u })
            .getAttribute("aria-pressed"),
    ).toBe("false");
    await user.type(screen.getByLabelText("Provider ID"), "corp");
    await user.type(screen.getByLabelText("Base URL"), "https://a.dev");
    await user.click(screen.getByRole("button", { name: "Save and create" }));

    expect(await screen.findByRole("button", { name: /^corp/u })).toBeDefined();
    expect(
        screen
            .getByRole("button", { name: /^corp/u })
            .getAttribute("aria-pressed"),
    ).toBe("true");
    expect(screen.getByLabelText("Request path")).toHaveProperty(
        "value",
        "/custom/chat",
    );
    expect(rpc.createProvider.mock.lastCall?.[0]).toMatchObject({
        identifier: "corp",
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
    expect(screen.getByText("Disabled")).toBeDefined();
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
    expect(rpc.updateProvider.mock.lastCall?.[0]).toMatchObject({
        id: "beta",
        enabled: true,
    });
    rpc.updateProvider.mockRejectedValueOnce(offline());
    await user.click(screen.getByRole("switch", { name: "Enable provider" }));

    expect(await screen.findByText(OFFLINE_TEXT)).toBeDefined();
});

it("saves model list changes for the open provider", async () => {
    const user = userEvent.setup();
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.click(screen.getByRole("button", { name: "Add model" }));
    await user.type(screen.getByPlaceholderText("e.g. gpt-4o"), "m2{Enter}");

    await vi.waitFor(() => {
        expect(rpc.updateProvider.mock.lastCall?.[0]).toMatchObject({
            id: "acme",
            models: [chatModel("m1"), chatModel("m2")],
        });
    });
    expect(rpc.newModels.mock.lastCall?.[0]).toEqual({
        apiFormat: "openai-chat-completions",
        baseUrl: "https://api.example.com",
        ids: ["m2"],
    });
    await user.click(screen.getByRole("switch", { name: "m1 Enable model" }));

    await vi.waitFor(() => {
        expect(rpc.updateProvider.mock.lastCall?.[0]).toMatchObject({
            id: "acme",
            models: [chatModel("m1", false), chatModel("m2")],
        });
    });
});

it("fetches upstream models for the open provider", async () => {
    const user = userEvent.setup();
    rpc.fetchModels.mockResolvedValue(["m1", "m9"]);
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.click(screen.getByRole("button", { name: "Fetch model list" }));

    expect(
        await screen.findByRole("dialog", { name: "Pick models" }),
    ).toBeDefined();
    expect(rpc.fetchModels.mock.lastCall?.[0]).toMatchObject({ id: "acme" });
});

it("checks the saved connection and disables Check and Fetch while dirty", async () => {
    const user = userEvent.setup();
    rpc.checkProvider.mockResolvedValue();
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.click(check());
    expect(rpc.checkProvider).toHaveBeenLastCalledWith({
        id: "acme",
        model: "m1",
    });
    expect(await screen.findByText("The provider answered.")).toBeDefined();

    await user.clear(screen.getByLabelText("API key"));
    await user.type(screen.getByLabelText("API key"), "sk-new");
    expect(check()).toHaveProperty("disabled", true);
    expect(fetchModels()).toHaveProperty("disabled", true);
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "sk-acme");
    expect(check()).toHaveProperty("disabled", false);
    expect(fetchModels()).toHaveProperty("disabled", false);

    await user.clear(screen.getByLabelText("API key"));
    await user.type(screen.getByLabelText("API key"), " sk-replaced ");
    await user.click(screen.getByRole("button", { name: "Save" }));
    await vi.waitFor(() => {
        expect(screen.queryByText("You have unsaved changes.")).toBeNull();
    });
    expect(rpc.updateProvider.mock.lastCall?.[0]).toEqual({
        id: "acme",
        apiKey: "sk-replaced",
        apiPath: undefined,
        baseUrl: undefined,
        enabled: undefined,
        models: undefined,
        modelsPath: undefined,
        name: undefined,
    });
    expect(screen.getByLabelText("API key")).toHaveProperty(
        "value",
        "sk-replaced",
    );
    expect(screen.queryByText("The provider answered.")).toBeNull();
    expect(check()).toHaveProperty("disabled", false);
    expect(fetchModels()).toHaveProperty("disabled", false);

    await user.clear(screen.getByLabelText("API key"));
    await user.click(screen.getByRole("button", { name: "Save" }));
    await vi.waitFor(() => {
        expect(screen.queryByText("You have unsaved changes.")).toBeNull();
    });
    expect(rpc.updateProvider.mock.lastCall?.[0]).toMatchObject({
        id: "acme",
        apiKey: "",
    });
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "");
});

it("saves edited connection settings, or discards them", async () => {
    const user = userEvent.setup();
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });
    const baseUrl = screen.getByLabelText("Base URL");

    await user.clear(baseUrl);
    await user.type(baseUrl, "api.example.com");
    expect(screen.queryByRole("alert")).toBeNull();
    expect(baseUrl.getAttribute("aria-invalid")).toBe("false");
    expect(screen.getByRole("button", { name: "Save" })).toHaveProperty(
        "disabled",
        false,
    );
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(baseUrl).toHaveProperty("value", "https://api.example.com");
    expect(screen.queryByText("You have unsaved changes.")).toBeNull();

    await user.click(
        screen.getByRole("button", { name: "Custom endpoint paths" }),
    );
    await user.type(screen.getByLabelText("Request path"), " /v2/chat ");
    await user.type(screen.getByLabelText("Model list path"), " /v2/models ");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await vi.waitFor(() => {
        expect(screen.queryByText("You have unsaved changes.")).toBeNull();
    });
    expect(rpc.updateProvider.mock.lastCall?.[0]).toMatchObject({
        id: "acme",
        apiPath: "/v2/chat",
        modelsPath: "/v2/models",
    });
    expect(rpc.updateProvider.mock.lastCall?.[0]?.apiKey).toBeUndefined();
    expect(screen.getByLabelText("Request path")).toHaveProperty(
        "value",
        "/v2/chat",
    );
    expect(screen.getByLabelText("Model list path")).toHaveProperty(
        "value",
        "/v2/models",
    );
});

it("shows a base URL violation under the field when saving fails", async () => {
    const user = userEvent.setup();
    rpc.updateProvider.mockRejectedValueOnce(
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
    await user.type(baseUrl, "api.example.com");
    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(
        await screen.findByText("Base URL is not in a valid format"),
    ).toBeDefined();
    expect(baseUrl.getAttribute("aria-invalid")).toBe("true");
    expect(screen.getByText("You have unsaved changes.")).toBeDefined();

    await user.type(screen.getByLabelText("API key"), "x");
    expect(screen.getByText("Base URL is not in a valid format")).toBeDefined();
    await user.type(baseUrl, "/v1");
    expect(screen.queryByRole("alert")).toBeNull();
});

it("shows nothing when saving the connection was canceled", async () => {
    const user = userEvent.setup();
    rpc.updateProvider.mockRejectedValueOnce(
        new DOMException("canceled", "AbortError"),
    );
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.type(screen.getByLabelText("API key"), "sk-new");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await vi.waitFor(() => {
        expect(rpc.updateProvider).toHaveBeenCalled();
    });
    const tick = Promise.withResolvers<number>();
    setTimeout(() => tick.resolve(0), 0);
    await tick.promise;

    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.getByText("You have unsaved changes.")).toBeDefined();
});

it("keeps edits and shows the error when saving fails", async () => {
    const user = userEvent.setup();
    rpc.updateProvider.mockRejectedValue(offline());
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.type(screen.getByLabelText("API key"), "sk-new");
    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(
        within(await screen.findByRole("alert")).getByText(OFFLINE_TEXT),
    ).toBeDefined();
    expect(screen.getByText("You have unsaved changes.")).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("alert")).toBeNull();
});

it("renames the provider inline, falling back to its ID for a blank name", async () => {
    const user = userEvent.setup();
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    const nameInput = screen.getByLabelText("Provider name");
    await user.clear(nameInput);
    await user.click(screen.getByRole("button", { name: "Save" }));

    await vi.waitFor(() => {
        expect(screen.queryByText("You have unsaved changes.")).toBeNull();
    });
    expect(rpc.updateProvider.mock.lastCall?.[0]).toMatchObject({
        id: "acme",
        name: "acme",
    });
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
        (await confirmation("Delete this provider?")).getByRole("button", {
            name: "Cancel",
        }),
    );
    await vi.waitFor(() => {
        expect(screen.queryByRole("alertdialog")).toBeNull();
    });
    expect(rpc.deleteProvider).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Delete provider" }));
    await user.click(
        (await confirmation("Delete this provider?")).getByRole("button", {
            name: "Delete provider",
        }),
    );

    expect(await screen.findByRole("heading", { name: "Beta" })).toBeDefined();
    expect(rpc.deleteProvider).toHaveBeenCalledExactlyOnceWith({ id: "acme" });
});

it("shows a failed delete on the provider page", async () => {
    const user = userEvent.setup();
    rpc.deleteProvider.mockRejectedValue(offline());
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.click(screen.getByRole("button", { name: "Delete provider" }));
    await user.click(
        (await confirmation("Delete this provider?")).getByRole("button", {
            name: "Delete provider",
        }),
    );

    expect(
        within(await screen.findByRole("alert")).getByText(OFFLINE_TEXT),
    ).toBeDefined();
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
    expect(screen.getByText("Predefined provider")).toBeDefined();
    expect(screen.getByText("Predefined")).toBeDefined();
    expect(screen.getByText("Custom")).toBeDefined();
    expect(screen.getByText("Anthropic Messages")).toBeDefined();
    expect(
        screen
            .getByRole("switch", { name: "Enable provider" })
            .getAttribute("aria-disabled"),
    ).toBe("true");
    expect(
        screen.getByText("Save an API key before enabling this provider."),
    ).toBeDefined();
    expect(screen.getByLabelText("Base URL")).toHaveProperty(
        "value",
        "https://api.deepseek.com/anthropic",
    );
    expect(
        screen.getByRole("switch", { name: "deepseek-flash Enable model" }),
    ).toBeDefined();
    expect(screen.getByRole("button", { name: "Add model" })).toBeDefined();
    expect(
        screen.queryByRole("button", { name: "Delete provider" }),
    ).toBeNull();
    expect(
        screen.queryByRole("button", { name: "Reset to preset defaults" }),
    ).toBeNull();
});

const multiFormatProvider = (): Provider => ({
    ...predefinedProvider({ apiKey: "sk-ds" }),
    formats: ["anthropic-messages", "openai-chat-completions"],
});

const pickFormat = async (name: string) => {
    const user = userEvent.setup();
    await user.click(screen.getByRole("combobox", { name: "API format" }));
    await user.click(await screen.findByRole("option", { name }));
};

it("switches a predefined provider to another format with its own endpoint and models", async () => {
    const user = userEvent.setup();
    const saved = multiFormatProvider();
    rpc.listProviders.mockResolvedValue({
        providers: [saved],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    rpc.updateProvider.mockResolvedValue({
        ...saved,
        apiFormat: "openai-chat-completions",
        baseUrl: "https://api.deepseek.com",
        apiPath: "/beta/chat",
        models: [chatModel("deepseek-chat")],
    });
    rpc.checkProvider.mockResolvedValue();
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });
    expect(
        screen.getByText(/each format keeps its own base URL/u),
    ).toBeDefined();
    await user.click(check());
    await screen.findByText("The provider answered.");

    await user.type(screen.getByLabelText("Base URL"), "/unsaved");
    await pickFormat("OpenAI Chat Completions");

    expect(
        await screen.findByRole("switch", {
            name: "deepseek-chat Enable model",
        }),
    ).toBeDefined();
    expect(rpc.updateProvider).toHaveBeenCalledExactlyOnceWith({
        id: "deepseek-id",
        apiFormat: "openai-chat-completions",
    });
    expect(
        screen.getByRole("combobox", { name: "API format" }).textContent,
    ).toBe("OpenAI Chat Completions");
    expect(screen.getByLabelText("Base URL")).toHaveProperty(
        "value",
        "https://api.deepseek.com",
    );
    expect(screen.getByLabelText("Request path")).toHaveProperty(
        "value",
        "/beta/chat",
    );
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "sk-ds");
    expect(screen.queryByText("You have unsaved changes.")).toBeNull();
    expect(screen.queryByText("The provider answered.")).toBeNull();

    await user.click(
        screen.getByRole("switch", { name: "deepseek-chat Enable model" }),
    );
    expect(rpc.updateProvider.mock.lastCall?.[0]).toMatchObject({
        apiFormat: "openai-chat-completions",
        models: [chatModel("deepseek-chat", false)],
    });
});

it("keeps an unsaved API key and name when a predefined provider switches format", async () => {
    const user = userEvent.setup();
    const saved = multiFormatProvider();
    rpc.listProviders.mockResolvedValue({
        providers: [saved],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    rpc.updateProvider.mockResolvedValue({
        ...saved,
        apiFormat: "openai-chat-completions",
        baseUrl: "https://api.deepseek.com",
    });
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });

    await user.type(screen.getByLabelText("API key"), "-new");
    await user.type(screen.getByLabelText("Provider name"), " work");
    await user.type(screen.getByLabelText("Base URL"), "/unsaved");
    await pickFormat("OpenAI Chat Completions");

    await vi.waitFor(() => {
        expect(screen.getByLabelText("Base URL")).toHaveProperty(
            "value",
            "https://api.deepseek.com",
        );
    });
    expect(screen.getByLabelText("API key")).toHaveProperty(
        "value",
        "sk-ds-new",
    );
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(rpc.updateProvider.mock.lastCall?.[0]).toEqual({
        id: "deepseek-id",
        apiKey: "sk-ds-new",
        name: "DeepSeek work",
    });
});

it("keeps the format and unsaved edits when switching is refused", async () => {
    const user = userEvent.setup();
    rpc.listProviders.mockResolvedValue({
        providers: [multiFormatProvider()],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    rpc.updateProvider.mockRejectedValueOnce(
        rpcFailure({
            invalid_fields: [
                { field: "provider_api_format", rule: "out_of_range" },
            ],
        }),
    );
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });

    await user.type(screen.getByLabelText("Base URL"), "/v2");
    await pickFormat("OpenAI Chat Completions");

    expect(
        await screen.findAllByText("API format is out of range"),
    ).toHaveLength(1);
    expect(
        screen.getByRole("combobox", { name: "API format" }).textContent,
    ).toBe("Anthropic Messages");
    expect(screen.getByLabelText("Base URL")).toHaveProperty(
        "value",
        "https://api.deepseek.com/anthropic/v2",
    );
    expect(screen.getByText("You have unsaved changes.")).toBeDefined();
});

it("shows the format of a single-format provider as text", async () => {
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    expect(screen.getByText("OpenAI Chat Completions")).toBeDefined();
    expect(
        screen.getByText(
            "API format the provider speaks; cannot be changed after creation.",
        ),
    ).toBeDefined();
    expect(screen.queryByRole("combobox", { name: "API format" })).toBeNull();
});

it("resets a modified predefined provider after confirming, discarding unsaved edits", async () => {
    const user = userEvent.setup();
    rpc.listProviders.mockResolvedValue({
        providers: [
            predefinedProvider({
                apiKey: "sk-ds",
                name: "My DeepSeek",
                presetModified: true,
            }),
        ],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    rpc.resetProvider
        .mockRejectedValueOnce(offline())
        .mockResolvedValue(predefinedProvider({ apiKey: "sk-ds" }));
    renderPanel();
    await screen.findByRole("heading", { name: "My DeepSeek" });

    await user.type(screen.getByLabelText("Base URL"), "/v2");
    await user.click(
        screen.getByRole("button", { name: "Reset to preset defaults" }),
    );
    expect(rpc.resetProvider).not.toHaveBeenCalled();
    await user.click(
        (await confirmation("Reset this provider?")).getByRole("button", {
            name: "Reset to preset defaults",
        }),
    );
    expect(
        within(await screen.findByRole("alert")).getByText(OFFLINE_TEXT),
    ).toBeDefined();
    expect(screen.getByText("You have unsaved changes.")).toBeDefined();

    await user.click(
        screen.getByRole("button", { name: "Reset to preset defaults" }),
    );
    await user.click(
        (await confirmation("Reset this provider?")).getByRole("button", {
            name: "Reset to preset defaults",
        }),
    );

    expect(
        await screen.findByRole("heading", { name: "DeepSeek" }),
    ).toBeDefined();
    expect(rpc.resetProvider).toHaveBeenLastCalledWith({ id: "deepseek-id" });
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "DeepSeek",
    );
    expect(screen.getByLabelText("Base URL")).toHaveProperty(
        "value",
        "https://api.deepseek.com/anthropic",
    );
    expect(screen.queryByText("You have unsaved changes.")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(
        screen.queryByRole("button", { name: "Reset to preset defaults" }),
    ).toBeNull();
});

it("saves a predefined key, enables the provider, and checks its models", async () => {
    const user = userEvent.setup();
    rpc.listProviders.mockResolvedValue({
        providers: [predefinedProvider()],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    rpc.checkProvider.mockResolvedValue();
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });
    expect(check()).toHaveProperty("disabled", true);

    await user.type(screen.getByLabelText("API key"), "sk-discarded");
    expect(check()).toHaveProperty("disabled", true);
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "");
    expect(rpc.updateProvider).not.toHaveBeenCalled();

    await user.type(screen.getByLabelText("API key"), " sk-new ");
    rpc.updateProvider.mockRejectedValueOnce(offline());
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(
        within(await screen.findByRole("alert")).getByText(OFFLINE_TEXT),
    ).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Save" }));
    await vi.waitFor(() => {
        expect(screen.queryByText("You have unsaved changes.")).toBeNull();
    });
    expect(check()).toHaveProperty("disabled", false);
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "sk-new");
    expect(rpc.updateProvider.mock.lastCall?.[0]).toMatchObject({
        id: "deepseek-id",
        apiKey: "sk-new",
    });
    expect(
        screen.queryByText("Save an API key before enabling this provider."),
    ).toBeNull();
    expect(
        screen.getByText("Authentication key for requests to the provider."),
    ).toBeDefined();

    const enabled = screen.getByRole("switch", { name: "Enable provider" });
    expect(enabled.getAttribute("aria-disabled")).not.toBe("true");
    await user.type(screen.getByLabelText("API key"), "x");
    expect(enabled.getAttribute("aria-disabled")).toBe("true");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(enabled.getAttribute("aria-disabled")).not.toBe("true");
    await user.click(enabled);
    expect(rpc.updateProvider.mock.lastCall?.[0]).toMatchObject({
        id: "deepseek-id",
        enabled: true,
    });
    await user.click(check());
    expect(rpc.checkProvider).toHaveBeenLastCalledWith({
        id: "deepseek-id",
        model: "deepseek-flash",
    });
    expect(await screen.findByText("The provider answered.")).toBeDefined();

    await user.clear(screen.getByLabelText("API key"));
    await user.type(screen.getByLabelText("API key"), "sk-next");
    expect(check()).toHaveProperty("disabled", true);
    expect(enabled.getAttribute("aria-disabled")).not.toBe("true");
    await user.click(screen.getByRole("button", { name: "Save" }));
    await vi.waitFor(() => {
        expect(screen.queryByText("You have unsaved changes.")).toBeNull();
    });
    expect(screen.queryByText("The provider answered.")).toBeNull();
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "sk-next");
    expect(check()).toHaveProperty("disabled", false);

    await user.clear(screen.getByLabelText("API key"));
    await user.click(screen.getByRole("button", { name: "Save" }));
    await vi.waitFor(() => {
        expect(screen.queryByText("You have unsaved changes.")).toBeNull();
    });
    expect(rpc.updateProvider.mock.lastCall?.[0]).toMatchObject({
        id: "deepseek-id",
        apiKey: "",
    });
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "");
    expect(check()).toHaveProperty("disabled", true);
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

it("asks before another provider replaces unsaved edits", async () => {
    const user = userEvent.setup();
    renderTwoProviders();
    await editName(" 2");

    await user.click(screen.getByRole("button", { name: /^Acme/u }));
    expect(discardDialog()).toBeNull();

    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    expect(
        await screen.findByText(
            "The connection changes on this page will be lost.",
        ),
    ).toBeDefined();
    await answerDiscard("Keep editing");
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "Acme 2",
    );

    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    await answerDiscard("Discard");
    expect(screen.getByRole("heading", { name: "Beta" })).toBeDefined();

    await user.click(screen.getByRole("button", { name: /^Acme/u }));
    expect(discardDialog()).toBeNull();
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "Acme",
    );
});

it("asks on the way to and from the new provider page", async () => {
    const user = userEvent.setup();
    renderTwoProviders();
    await editName(" 2");

    await user.click(screen.getByRole("button", { name: "New provider" }));
    await answerDiscard("Discard");
    expect(screen.getByRole("heading", { name: "New provider" })).toBeDefined();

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

it("asks before leaving while a save can still fail", async () => {
    const user = userEvent.setup();
    const saving = Promise.withResolvers<Provider>();
    rpc.updateProvider.mockReturnValue(saving.promise);
    renderTwoProviders();
    await editName(" 2");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    await answerDiscard("Keep editing");
    saving.reject(new RpcError(ENGINE_DISCONNECTED));

    await vi.waitFor(() => {
        expect(screen.getByRole("button", { name: "Save" })).toHaveProperty(
            "disabled",
            false,
        );
    });
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "Acme 2",
    );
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
        user.click(screen.getByRole("button", { name: "Save and create" }));

    await save();
    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    await answerDiscard("Keep editing");
    refused.reject(new RpcError(ENGINE_DISCONNECTED));
    await vi.waitFor(() => {
        expect(
            screen.getByRole("button", { name: "Save and create" }),
        ).toHaveProperty("disabled", false);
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
