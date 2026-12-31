import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import type { ModelChoice } from "@/gen/wire/ModelChoice";
import type { Provider } from "@/gen/wire/Provider";
import type { SetDefaultModelRequest } from "@/gen/wire/SetDefaultModelRequest";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { wireEndpoint, wireModel, wireProvider } from "@/testing/wire";
import { toast, Toaster } from "@/ui/primitives/sonner";

import { useProviderStore } from "../store";
import { ModelsPanel } from "./ModelsPanel";

const rpc = vi.hoisted(() => ({
    listProviders:
        vi.fn<
            () => Promise<{
                providers: Provider[];
                defaultModel?: ModelChoice;
                capabilityCatalog: never[];
                paramCatalog: never[];
            }>
        >(),
    setDefaultModel: vi.fn<(req: SetDefaultModelRequest) => Promise<void>>(),
}));

vi.mock("@/rpc/clients", () => ({ providerClient: rpc }));

const OPENAI = wireProvider({
    id: "openai",
    name: "OpenAI",
    endpoints: [
        wireEndpoint("openai", {
            apiFormat: "openai-responses",
            models: [
                wireModel({ id: "gpt-5", name: "GPT-5", enabled: true }),
                wireModel({ id: "gpt-off", name: "Disabled", enabled: false }),
            ],
        }),
        wireEndpoint("openai", {
            apiFormat: "openai-chat-completions",
            models: [wireModel({ id: "gpt-5", name: "GPT-5", enabled: true })],
        }),
    ],
});

const ANTHROPIC = wireProvider({
    id: "anthropic",
    name: "Anthropic",
    apiFormat: "anthropic-messages",
    models: [wireModel({ id: "claude-sonnet", name: "Sonnet", enabled: true })],
});

const renderPanel = (onOpenProviders = vi.fn<() => void>()) => ({
    onOpenProviders,
    ...render(
        <>
            <Toaster />
            <ModelsPanel onOpenProviders={onOpenProviders} />
        </>,
    ),
});

beforeEach(() => {
    vi.resetAllMocks();
    toast.dismiss();
    useProviderStore.setState(useProviderStore.getInitialState());
    rpc.setDefaultModel.mockResolvedValue();
});

it("shows loading skeleton, retryable error state, and selects or clears the default model", async () => {
    const user = userEvent.setup();
    rpc.listProviders
        .mockRejectedValueOnce(new RpcError(ENGINE_DISCONNECTED))
        .mockResolvedValueOnce({
            providers: [OPENAI, ANTHROPIC],
            capabilityCatalog: [],
            paramCatalog: [],
        });

    renderPanel();
    expect(screen.getByRole("status", { name: "Loading…" })).toBeDefined();
    expect(
        await screen.findByText("Connection failed. Try again."),
    ).toBeDefined();

    await user.click(screen.getByRole("button", { name: "Retry" }));
    const trigger = await screen.findByRole("button", {
        name: "Default model",
    });
    expect(trigger.textContent).toContain("Automatic (first available)");

    await user.click(trigger);
    await user.click(await screen.findByRole("option", { name: /Sonnet/u }));
    await waitFor(() => {
        expect(rpc.setDefaultModel).toHaveBeenCalledWith({
            model: {
                endpointId: "anthropic:anthropic-messages",
                model: "claude-sonnet",
            },
        });
    });
    expect(trigger.textContent).toContain("Sonnet");

    await user.click(trigger);
    const gptOptions = await screen.findAllByRole("option", { name: /GPT-5/u });
    await user.click(gptOptions[0]!);
    await waitFor(() => {
        expect(trigger.textContent).toContain("GPT-5");
        expect(trigger.textContent).toContain("Responses");
    });

    await user.click(trigger);
    await user.click(
        await screen.findByRole("option", {
            name: "Automatic (first available)",
        }),
    );
    await waitFor(() => {
        expect(rpc.setDefaultModel).toHaveBeenLastCalledWith({});
        expect(trigger.textContent).toContain("Automatic (first available)");
    });
});

it("shows empty-state guidance and navigates to provider settings when no model is enabled", async () => {
    const user = userEvent.setup();
    rpc.listProviders.mockResolvedValue({
        providers: [
            wireProvider({
                id: "off",
                enabled: false,
                models: [wireModel({ id: "m1" })],
            }),
        ],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    const { onOpenProviders } = renderPanel();

    expect(await screen.findByText("No enabled models")).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Manage providers" }));
    expect(onOpenProviders).toHaveBeenCalledOnce();
});

it("displays an unavailable warning when the saved default is missing and keeps state on failure", async () => {
    const user = userEvent.setup();
    rpc.listProviders.mockResolvedValue({
        providers: [ANTHROPIC],
        defaultModel: {
            endpointId: "gone:openai-responses",
            model: "old-model",
        },
        capabilityCatalog: [],
        paramCatalog: [],
    });

    renderPanel();
    expect(
        await screen.findByText(
            "old-model (gone:openai-responses) is currently unavailable. New sessions fall back to the first available model.",
        ),
    ).toBeDefined();

    rpc.setDefaultModel.mockRejectedValueOnce(
        new RpcError(ENGINE_DISCONNECTED),
    );
    const trigger = screen.getByRole("button", { name: "Default model" });
    expect(trigger.textContent).toContain("old-model");
    await user.click(trigger);
    await user.click(await screen.findByRole("option", { name: /Sonnet/u }));

    expect(
        await screen.findByText("Connection failed. Try again."),
    ).toBeDefined();
    expect(trigger.textContent).toContain("old-model");
});
