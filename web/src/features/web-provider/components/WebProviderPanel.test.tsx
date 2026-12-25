import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, Link, RouterProvider } from "react-router";
import { beforeEach, expect, it, vi } from "vitest";

import type { WebFunction } from "@/gen/wire/WebFunction";
import type { WebProvider } from "@/gen/wire/WebProvider";
import type { WebProviderKind } from "@/gen/wire/WebProviderKind";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { wireWebProvider } from "@/testing/wire";
import { Toaster, TooltipProvider } from "@/ui";

import { useWebProviderStore } from "../store";
import { WebProviderPanel } from "./WebProviderPanel";

interface UpdateRequest {
    id: string;
    apiKey?: string | undefined;
    enabled?: boolean | undefined;
}

interface OrderRequest {
    function: WebFunction;
    ids: string[];
}

const rpc = vi.hoisted(() => ({
    listWebProviders: vi.fn<(req: object) => Promise<WebProvider[]>>(),
    updateWebProvider: vi.fn<(req: UpdateRequest) => Promise<WebProvider>>(),
    setWebProviderOrder: vi.fn<(req: OrderRequest) => Promise<WebProvider[]>>(),
}));

vi.mock("@/rpc/clients", () => ({ providerClient: rpc }));

const provider = (kind: WebProviderKind, patch: object = {}) =>
    wireWebProvider({
        id: `${kind}-id`,
        kind,
        name: { native: "Native", exa: "Exa", deepSeek: "DeepSeek" }[kind],
        enabled: kind !== "deepSeek",
        apiKey: kind === "exa" ? "sk-exa" : "",
        searchRank: kind === "exa" ? 0 : 1,
        fetchRank: kind === "native" ? 0 : kind === "exa" ? 1 : 2,
        ...patch,
    });

const fixtures = () => [
    provider("native"),
    provider("exa"),
    provider("deepSeek"),
];

const renderPanel = () =>
    render(
        <TooltipProvider>
            <Toaster />
            <WebProviderPanel />
        </TooltipProvider>,
    );
const backend = (name: string) => within(screen.getByRole("group", { name }));

const order = (name: string) => within(screen.getByRole("region", { name }));

const orderRows = (name: string) =>
    Array.from(
        screen
            .getByRole("region", { name })
            .querySelectorAll("[data-slot=web-order-row]"),
    );

const orderRow = (sectionName: string, providerName: string) => {
    const match = orderRows(sectionName).find((item) =>
        item.textContent?.includes(providerName),
    );
    if (match === undefined) {
        throw new TypeError(`missing order row ${providerName}`);
    }
    return match;
};

let currentProviders: WebProvider[] = [];

beforeEach(() => {
    vi.resetAllMocks();
    useWebProviderStore.setState(useWebProviderStore.getInitialState());
    currentProviders = fixtures();
    rpc.listWebProviders.mockImplementation(() =>
        Promise.resolve(currentProviders),
    );
    rpc.updateWebProvider.mockImplementation(({ id, apiKey, enabled }) => {
        const current = currentProviders.find((item) => item.id === id);
        if (current === undefined) {
            return Promise.reject(new Error(`no provider ${id}`));
        }
        const nextKey = apiKey ?? current.apiKey;
        const updated = wireWebProvider({
            ...current,
            apiKey: nextKey,
            enabled:
                nextKey === "" && current.kind !== "native"
                    ? false
                    : (enabled ?? current.enabled),
        });
        currentProviders = currentProviders.map((item) =>
            item.id === id ? updated : item,
        );
        return Promise.resolve(updated);
    });
});

it("loads backends with plaintext key prefill, reveal, captions, live chains, and ranks", async () => {
    const user = userEvent.setup();
    renderPanel();

    expect(screen.getByRole("status", { name: "Loading…" })).toBeDefined();
    expect(
        await screen.findByRole("region", { name: "Backends" }),
    ).toBeDefined();
    expect(
        screen.getByRole("heading", { level: 1, name: "Web Search & Fetch" }),
    ).toBeDefined();

    const native = backend("Native");
    expect(native.getByText("Fetch only · Local HTTP")).toBeDefined();
    expect(native.getByText("Runs locally · no key needed")).toBeDefined();
    expect(native.queryByLabelText("API key")).toBeNull();

    const exa = backend("Exa");
    expect(exa.getByText("api.exa.ai")).toBeDefined();
    const exaInput = exa.getByLabelText("API key");
    expect(exaInput).toHaveProperty("value", "sk-exa");
    expect(exaInput).toHaveProperty("type", "password");
    await user.click(exa.getByRole("button", { name: "Show" }));
    expect(exaInput).toHaveProperty("type", "text");
    await user.click(exa.getByRole("button", { name: "Hide" }));
    expect(exaInput).toHaveProperty("type", "password");
    expect(exa.getByRole("button", { name: "Save" })).toHaveProperty(
        "disabled",
        true,
    );
    expect(exa.getByRole("button", { name: "Clear" })).toBeDefined();

    const deepseek = backend("DeepSeek");
    expect(deepseek.getByText("api.deepseek.com")).toBeDefined();
    expect(
        deepseek.getByRole("switch", { name: "Enable DeepSeek" }).dataset
            .disabled,
    ).toBeDefined();
    expect(deepseek.queryByRole("button", { name: "Clear" })).toBeNull();

    expect(
        order("Search backend order").getByText("Active: web_search (Exa)"),
    ).toBeDefined();
    expect(
        order("Fetch backend order").getByText(
            "Active: web_fetch (Native → Exa)",
        ),
    ).toBeDefined();

    expect(
        orderRows("Search backend order").map((el) => el.textContent),
    ).toEqual(["1ExaPrimary", "–DeepSeekDisabled · skipped"]);
    expect(
        orderRows("Fetch backend order").map((el) => el.textContent),
    ).toEqual([
        "1NativePrimary",
        "2ExaFallback #2",
        "–DeepSeekDisabled · skipped",
    ]);
    expect(orderRow("Fetch backend order", "DeepSeek").className).toContain(
        "opacity-60",
    );
    expect(
        order("Search backend order").getByRole("button", {
            name: "Move Exa up",
        }),
    ).toHaveProperty("disabled", true);
    expect(
        order("Search backend order").getByRole("button", {
            name: "Move DeepSeek down",
        }),
    ).toHaveProperty("disabled", true);
});

it("saves, clears, and toggles backends while updating live meta chains", async () => {
    const user = userEvent.setup();
    renderPanel();
    await screen.findByRole("group", { name: "DeepSeek" });

    const deepseek = backend("DeepSeek");
    await user.type(deepseek.getByLabelText("API key"), "  sk-ds  ");
    expect(
        deepseek.getByRole("switch", { name: "Enable DeepSeek" }).dataset
            .disabled,
    ).toBeUndefined();
    await user.click(deepseek.getByRole("button", { name: "Save" }));

    expect(rpc.updateWebProvider).toHaveBeenCalledWith({
        id: "deepSeek-id",
        apiKey: "sk-ds",
    });
    expect(deepseek.getByLabelText("API key")).toHaveProperty("value", "sk-ds");
    expect(deepseek.getByRole("button", { name: "Clear" })).toBeDefined();

    await user.click(deepseek.getByRole("switch", { name: "Enable DeepSeek" }));
    expect(rpc.updateWebProvider.mock.lastCall?.[0]).toEqual({
        id: "deepSeek-id",
        enabled: true,
    });
    expect(
        order("Search backend order").getByText(
            "Active: web_search (Exa → DeepSeek)",
        ),
    ).toBeDefined();

    const exa = backend("Exa");
    await user.click(exa.getByRole("button", { name: "Clear" }));
    expect(rpc.updateWebProvider.mock.lastCall?.[0]).toEqual({
        id: "exa-id",
        apiKey: "",
    });
    expect(exa.getByLabelText("API key")).toHaveProperty("value", "");
    expect(exa.queryByRole("button", { name: "Clear" })).toBeNull();
    expect(
        exa
            .getByRole("switch", { name: "Enable Exa" })
            .getAttribute("aria-checked"),
    ).toBe("false");

    await user.type(exa.getByLabelText("API key"), "  sk-exa-2  ");
    await user.click(exa.getByRole("switch", { name: "Enable Exa" }));
    expect(rpc.updateWebProvider.mock.lastCall?.[0]).toEqual({
        id: "exa-id",
        apiKey: "sk-exa-2",
        enabled: true,
    });
    expect(exa.getByLabelText("API key")).toHaveProperty("value", "sk-exa-2");
});

it("shows inactive meta when all backends for a tool are disabled", async () => {
    const user = userEvent.setup();
    renderPanel();
    await screen.findByRole("group", { name: "Exa" });

    await user.click(
        backend("Exa").getByRole("switch", { name: "Enable Exa" }),
    );
    await user.click(
        backend("Native").getByRole("switch", { name: "Enable Native" }),
    );

    expect(
        order("Search backend order").getByText(
            "No enabled backend; web_search is unavailable",
        ),
    ).toBeDefined();
    expect(
        order("Fetch backend order").getByText(
            "No enabled backend; web_fetch is unavailable",
        ),
    ).toBeDefined();
});

it("renders load failure with retry action that recovers backends", async () => {
    const user = userEvent.setup();
    rpc.listWebProviders.mockRejectedValueOnce(
        new RpcError(ENGINE_DISCONNECTED),
    );
    renderPanel();

    expect(
        await screen.findByText("Connection failed, try again"),
    ).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Retry" }));
    expect(
        await screen.findByRole("region", { name: "Backends" }),
    ).toBeDefined();
});

it("reports save, clear, toggle, and reorder failures via toast and keeps draft", async () => {
    const user = userEvent.setup();
    renderPanel();
    await screen.findByRole("group", { name: "DeepSeek" });

    rpc.updateWebProvider.mockRejectedValue(new RpcError(ENGINE_DISCONNECTED));
    const deepseek = backend("DeepSeek");
    await user.type(deepseek.getByLabelText("API key"), "sk-fail");
    await user.click(deepseek.getByRole("button", { name: "Save" }));

    expect(await screen.findByText(/Connection failed/u)).toBeDefined();
    expect(deepseek.getByLabelText("API key")).toHaveProperty(
        "value",
        "sk-fail",
    );

    await user.click(backend("Exa").getByRole("button", { name: "Clear" }));
    expect(backend("Exa").getByLabelText("API key")).toHaveProperty(
        "value",
        "sk-exa",
    );

    await user.click(
        backend("Native").getByRole("switch", { name: "Enable Native" }),
    );
    expect(
        backend("Native")
            .getByRole("switch", { name: "Enable Native" })
            .getAttribute("aria-checked"),
    ).toBe("true");

    rpc.setWebProviderOrder.mockRejectedValueOnce(
        new RpcError(ENGINE_DISCONNECTED),
    );
    await user.click(
        order("Search backend order").getByRole("button", {
            name: "Move DeepSeek up",
        }),
    );
    expect(rpc.setWebProviderOrder).toHaveBeenCalledWith({
        function: "search",
        ids: ["deepSeek-id", "exa-id"],
    });
});

it("reorders via up and down buttons and drag-and-drop while ignoring cross-list drops", async () => {
    const user = userEvent.setup();
    rpc.setWebProviderOrder.mockResolvedValue([
        provider("exa", { searchRank: 1, fetchRank: 1 }),
        provider("deepSeek", { searchRank: 0, fetchRank: 2 }),
        provider("native", { fetchRank: 0 }),
    ]);
    renderPanel();
    await screen.findByRole("group", { name: "Exa" });

    await user.click(
        order("Search backend order").getByRole("button", {
            name: "Move Exa down",
        }),
    );
    expect(rpc.setWebProviderOrder.mock.lastCall?.[0]).toEqual({
        function: "search",
        ids: ["deepSeek-id", "exa-id"],
    });

    await user.click(
        order("Fetch backend order").getByRole("button", {
            name: "Move Native down",
        }),
    );
    expect(rpc.setWebProviderOrder.mock.lastCall?.[0]).toEqual({
        function: "fetch",
        ids: ["exa-id", "native-id", "deepSeek-id"],
    });

    const searchExa = orderRow("Search backend order", "Exa");
    const searchDeepSeek = orderRow("Search backend order", "DeepSeek");
    const fetchNative = orderRow("Fetch backend order", "Native");
    const fetchExa = orderRow("Fetch backend order", "Exa");
    const dataTransfer = new DataTransfer();

    fireEvent.dragOver(fetchExa);
    fireEvent.drop(fetchExa);
    expect(rpc.setWebProviderOrder).toHaveBeenCalledTimes(2);

    fireEvent.dragStart(searchExa, { dataTransfer });
    fireEvent.dragOver(fetchExa);
    fireEvent.drop(fetchExa);
    expect(rpc.setWebProviderOrder).toHaveBeenCalledTimes(2);

    fireEvent.dragOver(searchExa);
    fireEvent.dragLeave(searchExa);
    fireEvent.dragOver(searchDeepSeek);
    fireEvent.dragOver(searchDeepSeek);
    expect(searchDeepSeek.className).toContain("bg-accent");
    fireEvent.dragLeave(searchDeepSeek);
    expect(searchDeepSeek.className).not.toContain("bg-accent");
    fireEvent.drop(searchExa);
    expect(rpc.setWebProviderOrder).toHaveBeenCalledTimes(2);

    fireEvent.dragStart(searchExa, { dataTransfer });
    fireEvent.dragOver(searchDeepSeek);
    fireEvent.drop(searchDeepSeek);
    expect(rpc.setWebProviderOrder.mock.lastCall?.[0]).toEqual({
        function: "search",
        ids: ["exa-id", "deepSeek-id"],
    });

    fireEvent.dragStart(fetchNative, { dataTransfer });
    fireEvent.dragEnd(fetchNative);
    fireEvent.drop(fetchExa);
    expect(rpc.setWebProviderOrder).toHaveBeenCalledTimes(3);

    fireEvent.dragStart(fetchNative, { dataTransfer });
    act(() => {
        useWebProviderStore.setState({
            list: useWebProviderStore
                .getState()
                .list.filter((item) => item.kind !== "native"),
        });
    });
    fireEvent.drop(orderRow("Fetch backend order", "Exa"));
    expect(rpc.setWebProviderOrder).toHaveBeenCalledTimes(3);
});

it("asks before leaving with an unsaved key in any backend", async () => {
    const user = userEvent.setup();
    const router = createMemoryRouter([
        {
            path: "/",
            element: (
                <TooltipProvider>
                    <Link to="/other">Leave</Link>
                    <WebProviderPanel />
                </TooltipProvider>
            ),
        },
        { path: "/other", element: <p>Other page</p> },
    ]);
    render(<RouterProvider router={router} />);
    await screen.findByRole("group", { name: "Exa" });
    const leave = () => user.click(screen.getByRole("link", { name: "Leave" }));
    const keepEditing = async () => {
        expect(
            await screen.findByText(
                "The connection changes on this page will be lost.",
            ),
        ).toBeDefined();
        await user.click(screen.getByRole("button", { name: "Keep editing" }));
        await vi.waitFor(() => {
            expect(screen.queryByRole("alertdialog")).toBeNull();
        });
    };

    const exaKey = backend("Exa").getByLabelText("API key");
    await user.type(exaKey, "-2");
    await user.type(backend("DeepSeek").getByLabelText("API key"), "sk-ds");
    await leave();
    await keepEditing();
    expect(exaKey).toHaveProperty("value", "sk-exa-2");

    await user.click(backend("DeepSeek").getByRole("button", { name: "Save" }));
    await leave();
    await keepEditing();

    await user.click(backend("Exa").getByRole("button", { name: "Save" }));
    await vi.waitFor(() => {
        expect(rpc.updateWebProvider).toHaveBeenCalledTimes(2);
    });
    await leave();
    expect(await screen.findByText("Other page")).toBeDefined();
});
