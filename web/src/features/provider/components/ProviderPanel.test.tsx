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
    await user.click(screen.getByRole("button", { name: "Create" }));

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

    await answerFailure("Retry");
    await vi.waitFor(() => {
        expect(rpc.updateProvider).toHaveBeenCalledTimes(3);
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
    await user.click(screen.getByRole("switch", { name: "Enable m1" }));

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

    await user.click(screen.getByRole("button", { name: "Fetch models" }));

    expect(
        await screen.findByRole("dialog", { name: "Add models" }),
    ).toBeDefined();
    expect(rpc.fetchModels.mock.lastCall?.[0]).toMatchObject({ id: "acme" });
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
    rpc.updateProvider.mockReturnValueOnce(first.promise);
    renderPanel();

    await user.click(await screen.findByRole("switch", { name: "Enable m1" }));
    await user.click(screen.getByRole("switch", { name: "Enable m2" }));
    expect(rpc.updateProvider).toHaveBeenCalledOnce();
    first.resolve(
        provider("acme", "Acme", {
            models: [chatModel("m1", false), chatModel("m2")],
        }),
    );

    await vi.waitFor(() => {
        expect(rpc.updateProvider.mock.lastCall?.[0]).toMatchObject({
            models: [chatModel("m1", false), chatModel("m2", false)],
        });
    });
});

it("marks the model a save refuses until the changes are reverted", async () => {
    const user = userEvent.setup();
    rpc.updateProvider.mockRejectedValueOnce(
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
    expect(rpc.updateProvider).not.toHaveBeenCalled();
    await user.click(check());

    expect(await screen.findByText("Provider responded")).toBeDefined();
    expect(rpc.updateProvider).toHaveBeenCalledExactlyOnceWith({
        id: "acme",
        apiKey: "sk-replaced",
    });
    expect(rpc.checkProvider).toHaveBeenCalledExactlyOnceWith({
        id: "acme",
        model: "m1",
    });
    expect(apiKey).toHaveProperty("value", "sk-replaced");

    await user.type(screen.getByLabelText("Base URL"), "/v1");
    expect(screen.queryByText("Provider responded")).toBeNull();
    await user.click(fetchModels());
    expect(
        await screen.findByRole("dialog", { name: "Add models" }),
    ).toBeDefined();
    expect(rpc.updateProvider.mock.lastCall?.[0]).toEqual({
        id: "acme",
        baseUrl: "https://api.example.com/v1",
    });
});

it("neither checks, fetches, nor switches on while an edit is refused", async () => {
    const user = userEvent.setup();
    rpc.updateProvider.mockRejectedValue(offline());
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
        rpc.updateProvider.mock.calls.every(
            ([{ enabled }]) => enabled === undefined,
        ),
    ).toBe(true);
});

it("saves the connection in one request once the focus leaves its fields", async () => {
    const user = userEvent.setup();
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.click(
        screen.getByRole("button", { name: "Custom endpoint paths" }),
    );
    await user.clear(screen.getByLabelText("API key"));
    await user.click(screen.getByRole("button", { name: "Show" }));
    await user.type(screen.getByLabelText("Request path"), " /v2/chat ");
    await user.type(screen.getByLabelText("Model list path"), " /v2/models ");
    expect(rpc.updateProvider).not.toHaveBeenCalled();
    await leaveField();

    await saved();
    expect(rpc.updateProvider).toHaveBeenCalledExactlyOnceWith({
        id: "acme",
        apiKey: "",
        apiPath: "/v2/chat",
        modelsPath: "/v2/models",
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

    expect(rpc.updateProvider).not.toHaveBeenCalled();
    expect(screen.getByLabelText("API key")).toHaveProperty("value", "sk-acme");
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "Acme",
    );
});

it("keeps what is typed while the save before it runs", async () => {
    const user = userEvent.setup();
    const first = Promise.withResolvers<Provider>();
    rpc.updateProvider.mockReturnValueOnce(first.promise);
    renderPanel();
    const apiKey = await screen.findByLabelText("API key");

    await user.type(apiKey, "-2{Enter}3");
    first.resolve(provider("acme", "Acme", { apiKey: "sk-acme-2" }));
    await saved();
    expect(apiKey).toHaveProperty("value", "sk-acme-23");

    await leaveField();
    expect(rpc.updateProvider.mock.lastCall?.[0]).toEqual({
        id: "acme",
        apiKey: "sk-acme-23",
    });
});

it("shows a refused base URL under the field until it is edited", async () => {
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
    expect(rpc.updateProvider).toHaveBeenCalledOnce();
});

it("keeps edits that could not be saved until they are reverted", async () => {
    const user = userEvent.setup();
    rpc.updateProvider.mockRejectedValue(offline());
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
    rpc.updateProvider.mockRejectedValue(offline());
    renderPanel();
    await user.type(await screen.findByLabelText("API key"), "-new{Enter}");

    await user.click(await failedSave());
    expect(
        await screen.findByRole("dialog", { name: "Save failed" }),
    ).toBeDefined();
    await leaveField();

    expect(rpc.updateProvider).toHaveBeenCalledOnce();
});

it("renames the provider, falling back to its ID for a blank name", async () => {
    const user = userEvent.setup();
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    await user.clear(screen.getByLabelText("Provider name"));
    await user.keyboard("{Enter}");

    await vi.waitFor(() => {
        expect(rpc.updateProvider.mock.lastCall?.[0]).toEqual({
            id: "acme",
            name: "acme",
        });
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
    const stored = multiFormatProvider();
    rpc.listProviders.mockResolvedValue({
        providers: [stored],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    rpc.updateProvider.mockResolvedValue({
        ...stored,
        apiFormat: "openai-chat-completions",
        baseUrl: "https://api.deepseek.com",
        apiPath: "/beta/chat",
        models: [chatModel("deepseek-chat")],
    });
    rpc.checkProvider.mockResolvedValue();
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });
    expect(
        screen.getByText(/Each format keeps its own base URL/u),
    ).toBeDefined();
    await user.click(check());
    await screen.findByText("Provider responded");

    await pickFormat("OpenAI Chat Completions");

    expect(
        await screen.findByRole("switch", { name: "Enable deepseek-chat" }),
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
    expect(screen.queryByText("Provider responded")).toBeNull();

    await user.click(
        screen.getByRole("switch", { name: "Enable deepseek-chat" }),
    );
    expect(rpc.updateProvider.mock.lastCall?.[0]).toMatchObject({
        apiFormat: "openai-chat-completions",
        models: [chatModel("deepseek-chat", false)],
    });
});

it("saves pending edits for the old format before switching", async () => {
    const user = userEvent.setup();
    const stored = multiFormatProvider();
    rpc.listProviders.mockResolvedValue({
        providers: [stored],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    const withKey = { ...stored, apiKey: "sk-ds-new" };
    rpc.updateProvider
        .mockResolvedValueOnce(withKey)
        .mockResolvedValueOnce({
            ...withKey,
            apiFormat: "openai-chat-completions",
        });
    renderPanel();
    await screen.findByRole("heading", { name: "DeepSeek" });

    await user.type(screen.getByLabelText("API key"), "-new");
    await pickFormat("OpenAI Chat Completions");

    await vi.waitFor(() => {
        expect(rpc.updateProvider.mock.calls).toEqual([
            [{ id: "deepseek-id", apiKey: "sk-ds-new" }],
            [{ id: "deepseek-id", apiFormat: "openai-chat-completions" }],
        ]);
    });
});

it("keeps the format when switching is refused", async () => {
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

    await pickFormat("OpenAI Chat Completions");

    expect(
        await screen.findAllByText("API format is out of range"),
    ).toHaveLength(1);
    expect(
        screen.getByRole("combobox", { name: "API format" }).textContent,
    ).toBe("Anthropic Messages");
});

it("shows the format of a single-format provider as text", async () => {
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });

    expect(screen.getByText("OpenAI Chat Completions")).toBeDefined();
    expect(screen.queryByText("Can't be changed after creation.")).toBeNull();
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
    rpc.updateProvider.mockRejectedValue(offline());
    rpc.resetProvider
        .mockRejectedValueOnce(offline())
        .mockResolvedValue(predefinedProvider({ apiKey: "sk-ds" }));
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
    expect(rpc.resetProvider).toHaveBeenLastCalledWith({ id: "deepseek-id" });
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
    rpc.updateProvider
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
    expect(rpc.updateProvider.mock.calls).toEqual([
        [{ id: "deepseek-id", apiKey: "sk-new" }],
        [{ id: "deepseek-id", enabled: true }],
    ]);
    expect(
        screen.queryByText("Add an API key to enable this provider"),
    ).toBeNull();

    await user.clear(screen.getByLabelText("API key"));
    await leaveField();
    await vi.waitFor(() => {
        expect(enabled.getAttribute("aria-checked")).toBe("false");
    });
    expect(rpc.updateProvider.mock.lastCall?.[0]).toEqual({
        id: "deepseek-id",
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
            provider("acme-id", "Gateway", { identifier: "acme-relay" }),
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
