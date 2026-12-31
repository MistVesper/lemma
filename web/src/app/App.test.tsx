import {
    configure,
    render,
    screen,
    waitFor,
    within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import type { Window as HappyWindow } from "happy-dom";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { Environment } from "@/gen/wire/Environment";
import type { InputDisposition } from "@/gen/wire/InputDisposition";
import type { ListMessagesReply } from "@/gen/wire/ListMessagesReply";
import type { ModelChoice } from "@/gen/wire/ModelChoice";
import type { Provider } from "@/gen/wire/Provider";
import type { Session } from "@/gen/wire/Session";
import type { SessionListFrame } from "@/gen/wire/SessionListFrame";
import type { SessionSettings } from "@/gen/wire/SessionSettings";
import type { SetDefaultModelRequest } from "@/gen/wire/SetDefaultModelRequest";
import type { WebProvider } from "@/gen/wire/WebProvider";
import type { Workspace } from "@/gen/wire/Workspace";
import { frameSource, listing } from "@/testing/engine";
import {
    wireCapabilities,
    wireEvent,
    wireFrame,
    wireMessage,
    wireMessages,
    wireModel,
    wireProvider,
    wireSession,
    wireSessionListFrame,
    wireWebProvider,
} from "@/testing/wire";

import type { DesktopBridge } from "../../../desktop/src/titlebar";

const rpc = vi.hoisted(() => ({
    watchSessions:
        vi.fn<(signal: AbortSignal) => AsyncIterable<SessionListFrame>>(),
    createSession: vi.fn<(req: object) => Promise<Session>>(),
    deleteSession: vi.fn<(req: { id: string }) => Promise<void>>(),
    listWorkspaces: vi.fn<() => Promise<Workspace[]>>(),
    listMessages: vi.fn<(req: object) => Promise<ListMessagesReply>>(),
    getDraft: vi.fn<(req: object) => Promise<string>>(),
    setDraft: vi.fn<(req: object) => Promise<void>>(),
    getSessionSettings:
        vi.fn<(req: { sessionId?: string }) => Promise<SessionSettings>>(),
    setSessionSettings: vi.fn<(req: object) => Promise<void>>(),
    listProviders:
        vi.fn<
            (
                req: object,
            ) => Promise<{
                providers: Provider[];
                defaultModel?: ModelChoice;
                capabilityCatalog: never[];
                paramCatalog: never[];
            }>
        >(),
    setDefaultModel: vi.fn<(req: SetDefaultModelRequest) => Promise<void>>(),
    listWebProviders: vi.fn<(req: object) => Promise<WebProvider[]>>(),
    getEnvironment: vi.fn<() => Promise<Environment>>(),
    sendInput:
        vi.fn<
            (
                req: object,
            ) => Promise<{ messageId: string; disposition: InputDisposition }>
        >(),
    releaseControl: vi.fn<(req: object) => Promise<void>>(),
    watchSession: vi.fn<(req: object) => AsyncIterable<object>>(),
}));

vi.mock("@/rpc/clients", async () => {
    const { executeWith } = await import("@/testing/engine");
    return {
        sessionClient: {
            watchSessions: rpc.watchSessions,
            createSession: rpc.createSession,
            deleteSession: rpc.deleteSession,
            listWorkspaces: rpc.listWorkspaces,
            getDraft: rpc.getDraft,
            setDraft: rpc.setDraft,
            getSessionSettings: rpc.getSessionSettings,
            setSessionSettings: rpc.setSessionSettings,
        },
        providerClient: {
            listProviders: rpc.listProviders,
            setDefaultModel: rpc.setDefaultModel,
            listWebProviders: rpc.listWebProviders,
        },
        environmentClient: { getEnvironment: rpc.getEnvironment },
        agentClient: {
            execute: executeWith({
                listMessages: rpc.listMessages,
                sendInput: rpc.sendInput,
                releaseControl: rpc.releaseControl,
            }),
            watchSession: rpc.watchSession,
        },
    };
});

const session = (id: string, title: string, ...directories: string[]) =>
    wireSession({ id, title, directories, updatedAt: Date.now() });

const desktopBridge = () => ({
    titlebarHeight: 40,
    connectEngine: vi.fn<DesktopBridge["connectEngine"]>(),
    setTitleBar: vi.fn<DesktopBridge["setTitleBar"]>(),
    toggleMaximize: vi.fn<DesktopBridge["toggleMaximize"]>(),
});

const start = async (path: string) => {
    window.history.replaceState(null, "", path);
    vi.resetModules();
    const { i18n } = await import("@/i18n");
    await i18n.changeLanguage("en");
    const { App } = await import("./App");
    return render(<App />);
};

const titleBar = () => {
    const element = document.querySelector(".app-titlebar");
    if (element === null) {
        throw new TypeError("no title bar");
    }
    return element;
};

const sidebar = () => {
    const element = document.querySelector("[data-slot=sidebar]");
    if (!(element instanceof HTMLElement)) {
        throw new TypeError("no sidebar");
    }
    return element;
};

const mainArea = () => {
    const element = document.querySelector("main");
    if (!(element instanceof HTMLElement)) {
        throw new TypeError("no main");
    }
    return within(element);
};

const sessionRows = async () => {
    const list = (await within(document.body).findAllByText("Trip plans"))
        .map((element) => element.closest("[data-slot='sidebar-content']"))
        .find((element) => element !== null);
    if (!(list instanceof HTMLElement)) {
        throw new TypeError("no session list");
    }
    return within(list);
};

const atPath = (path: string) =>
    waitFor(() => {
        expect(window.location.pathname).toBe(path);
    });

const doneStream = async function* () {
    await Promise.resolve();
    yield wireFrame([wireEvent(1, { case: "turnDone" })]);
};

vi.setConfig({ testTimeout: 20_000 });
configure({ asyncUtilTimeout: 5_000 });

function setViewportWidth(width: number) {
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- vitest's happy-dom environment adds the happyDOM API to window without typing it
    (window as unknown as HappyWindow).happyDOM.setViewport({ width });
}

beforeEach(() => {
    vi.resetAllMocks();
    rpc.watchSessions.mockImplementation(
        listing(session("c1", "Trip plans", "/work/proj"), session("c2", "")),
    );
    rpc.listWorkspaces.mockResolvedValue([]);
    rpc.listMessages.mockResolvedValue(wireMessages());
    rpc.getDraft.mockResolvedValue("");
    rpc.setDraft.mockResolvedValue();
    rpc.getSessionSettings.mockResolvedValue({ params: {} });
    rpc.setSessionSettings.mockResolvedValue();
    rpc.listProviders.mockResolvedValue({
        providers: [],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    rpc.setDefaultModel.mockResolvedValue();
    rpc.listWebProviders.mockResolvedValue([]);
    rpc.getEnvironment.mockResolvedValue({
        resolvedShell: "bash",
        availableShells: [{ id: "bash", label: "Bash" }],
        extraPath: [],
        variables: [],
    });
});

afterEach(() => {
    vi.restoreAllMocks();
    localStorage.clear();
    delete window.lemmaDesktop;
    setViewportWidth(1024);
});

it("shows the splash, then opens the new-session home without a top shell header", async () => {
    await start("/");

    expect(screen.getByRole("status", { name: "Loading…" })).toBeDefined();
    await sessionRows();
    expect(window.location.pathname).toBe("/");
    expect(document.querySelector("main header")).toBeNull();
    expect(
        await screen.findByRole("textbox", { name: "Set up a model to start" }),
    ).toBeDefined();
});

it("sends an unknown path home", async () => {
    await start("/nowhere");

    await sessionRows();
    expect(window.location.pathname).toBe("/");
});

it("opens sessions, starts new ones from sidebar, directory, and Ctrl+N", async () => {
    const user = userEvent.setup();
    await start("/");

    await user.click((await sessionRows()).getByText("Trip plans"));
    await atPath("/sessions/c1");

    await user.click((await sessionRows()).getByText("New session"));
    await atPath("/sessions/c2");

    await user.click(
        within(sidebar()).getAllByRole("button", { name: "New session" })[0]!,
    );
    await atPath("/");

    await user.click((await sessionRows()).getByText("Trip plans"));
    await atPath("/sessions/c1");

    await user.keyboard("n");
    await user.keyboard("{Control>}a{/Control}");
    expect(window.location.pathname).toBe("/sessions/c1");

    await user.keyboard("{Control>}n{/Control}");
    await atPath("/");

    await user.click((await sessionRows()).getByText("Trip plans"));
    await atPath("/sessions/c1");
    await user.click(
        within(sidebar()).getByRole("button", { name: "New session in proj" }),
    );
    await atPath("/");
});

it("creates a session for the first message and opens it", async () => {
    const user = userEvent.setup();
    rpc.listProviders.mockResolvedValue({
        capabilityCatalog: [],
        paramCatalog: [],
        providers: [
            wireProvider({
                id: "p1",
                enabled: true,
                apiFormat: "openai-chat-completions",
                name: "Acme",
                models: [
                    wireModel({
                        id: "m1",
                        name: "m1",
                        enabled: true,
                        capabilities: wireCapabilities({ tools: true }),
                    }),
                ],
            }),
        ],
    });
    rpc.createSession.mockResolvedValue(session("c9", ""));
    rpc.sendInput.mockResolvedValue({
        messageId: "u1",
        disposition: "started",
    });
    rpc.watchSession.mockImplementation(doneStream);
    await start("/");

    const composer = await screen.findByRole("textbox", {
        name: "Type a message…",
    });
    await user.type(composer, "hello");
    await user.click(screen.getByRole("button", { name: "Send" }));

    await atPath("/sessions/c9");
    expect(rpc.createSession).toHaveBeenCalledWith({
        directories: [],
        settings: {
            model: { endpointId: "p1:openai-chat-completions", model: "m1" },
            webSearchMode: "tool",
            params: {},
        },
    });
    expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
        sessionId: "c9",
        content: "hello",
    });
});

it("remembers a collapsed sidebar and reopens it from the floating trigger", async () => {
    const user = userEvent.setup();
    const view = await start("/sessions/c1");

    await sessionRows();
    expect(document.querySelector("main .pt-13")).toBeNull();
    await user.click(
        within(sidebar()).getByRole("button", { name: "Collapse sidebar" }),
    );
    expect(localStorage.getItem("lemma.sidebarCollapsed")).toBe("1");
    expect(sidebar().dataset.state).toBe("collapsed");
    expect(
        mainArea().getByRole("button", { name: "Expand sidebar" }),
    ).toBeDefined();
    expect(document.querySelector("main .pt-13")).not.toBeNull();
    view.unmount();

    await start("/");
    await sessionRows();
    expect(sidebar().dataset.state).toBe("collapsed");
    await user.click(
        mainArea().getByRole("button", { name: "Expand sidebar" }),
    );
    expect(localStorage.getItem("lemma.sidebarCollapsed")).toBe("0");
});

it("navigates settings with active counts and returns to the active session", async () => {
    const user = userEvent.setup();
    rpc.listProviders.mockResolvedValue({
        capabilityCatalog: [],
        paramCatalog: [],
        providers: [
            wireProvider({
                id: "p1",
                enabled: true,
                apiFormat: "openai-chat-completions",
                name: "Acme",
                models: [
                    wireModel({
                        id: "m1",
                        name: "m1",
                        enabled: true,
                        capabilities: wireCapabilities({ tools: true }),
                    }),
                ],
            }),
            wireProvider({
                id: "p2",
                enabled: false,
                apiFormat: "openai-chat-completions",
                name: "Disabled",
                models: [
                    wireModel({
                        id: "m2",
                        name: "m2",
                        enabled: true,
                        capabilities: wireCapabilities({ tools: true }),
                    }),
                ],
            }),
        ],
    });
    rpc.listWebProviders.mockResolvedValue([
        wireWebProvider({
            id: "wp-native",
            kind: "native",
            name: "Native",
            enabled: true,
        }),
        wireWebProvider({
            id: "wp-ds",
            kind: "deepSeek",
            name: "DeepSeek",
            enabled: true,
            apiKey: "",
        }),
    ]);
    await start("/sessions/c1");
    await sessionRows();

    await user.click(screen.getByRole("link", { name: "Settings" }));
    await atPath("/settings/appearance");
    expect(
        await screen.findByRole("heading", { level: 1, name: "Appearance" }),
    ).toBeDefined();

    const providersLink = screen.getByRole("link", { name: /AI providers/u });
    expect(within(providersLink).getByText("1")).toBeDefined();
    const webLink = screen.getByRole("link", { name: /Web search & fetch/u });
    expect(within(webLink).getByText("1")).toBeDefined();

    await user.click(providersLink);
    await atPath("/settings/providers");
    expect(
        await screen.findByRole("region", { name: "AI providers" }),
    ).toBeDefined();

    const modelsLink = screen.getByRole("link", { name: "Models" });
    await user.click(modelsLink);
    await atPath("/settings/models");
    expect(
        await screen.findByRole("heading", { level: 1, name: "Models" }),
    ).toBeDefined();

    await user.click(webLink);
    await atPath("/settings/web");
    expect(
        await screen.findByRole("heading", { level: 2, name: "Backends" }),
    ).toBeDefined();

    const environmentLink = screen.getByRole("link", { name: "Environment" });
    await user.click(environmentLink);
    await atPath("/settings/environment");
    expect(
        await screen.findByRole("heading", {
            level: 2,
            name: "Extra PATH directories",
        }),
    ).toBeDefined();
    expect(environmentLink.getAttribute("aria-current")).toBe("page");

    await user.click(screen.getByRole("link", { name: "Back to sessions" }));
    await sessionRows();
    await atPath("/sessions/c1");
});

it("opens provider settings from the empty model picker", async () => {
    const user = userEvent.setup();
    await start("/");
    await sessionRows();

    await user.click(screen.getByRole("button", { name: "Select model" }));
    await user.click(
        await screen.findByRole("button", { name: "Manage providers" }),
    );
    await atPath("/settings/providers");
    expect(
        await screen.findByRole("region", { name: "AI providers" }),
    ).toBeDefined();
    await user.click(screen.getByRole("link", { name: "Back to sessions" }));
    await atPath("/");
    expect(window.location.pathname).toBe("/");
});

it("opens the provider of a failed reply from its failure actions", async () => {
    const user = userEvent.setup();
    rpc.listProviders.mockResolvedValue({
        capabilityCatalog: [],
        paramCatalog: [],
        providers: ["Acme", "Beta"].map((name) =>
            wireProvider({
                id: name.toLowerCase(),
                enabled: true,
                apiFormat: "openai-chat-completions",
                name,
            }),
        ),
    });
    rpc.listMessages.mockResolvedValue(
        wireMessages({
            messages: [
                wireMessage({
                    id: "u1",
                    role: "user",
                    blocks: [{ case: "text", value: "Hi" }],
                }),
                wireMessage({
                    id: "a1",
                    parentId: "u1",
                    role: "assistant",
                    status: "error",
                    endpointId: "beta:openai-chat-completions",
                    model: "m1",
                    failure: {
                        reason: "api_key_invalid",
                        detail: "upstream 401",
                    },
                }),
            ],
            leafId: "a1",
        }),
    );
    await start("/sessions/c1");

    await user.click(
        await screen.findByRole("button", { name: "Open provider settings" }),
    );

    await atPath("/settings/providers");
    expect(window.location.search).toBe("?provider=beta");
    expect(await screen.findByRole("heading", { name: "Beta" })).toBeDefined();
});

it.each(["/settings", "/settings/unknown", "/settings/Providers"])(
    "opens the appearance settings for %s",
    async (path) => {
        await start(path);

        await waitFor(() => {
            expect(window.location.pathname).toBe("/settings/appearance");
        });
    },
);

it("keeps the sidebar open on settings without storing toggles", async () => {
    const user = userEvent.setup();
    localStorage.setItem("lemma.sidebarCollapsed", "1");
    await start("/settings/appearance");

    await screen.findByRole("link", { name: "Back to sessions" });
    expect(sidebar().dataset.state).toBe("expanded");

    await user.keyboard("{Control>}b{/Control}");
    expect(sidebar().dataset.state).toBe("expanded");
    expect(localStorage.getItem("lemma.sidebarCollapsed")).toBe("1");
});

it("opens and closes the sidebar sheet across mobile routes", async () => {
    const user = userEvent.setup();
    setViewportWidth(500);
    rpc.watchSessions.mockImplementation(listing(session("c1", "Trip plans")));
    await start("/");

    await user.click(
        await screen.findByRole("button", { name: "Expand sidebar" }),
    );
    const sheet = await screen.findByRole("dialog", { name: "Sidebar" });
    expect(
        within(sheet).getByRole("button", { name: "Collapse sidebar" }),
    ).toBeDefined();
    await user.click(
        within(sheet).getByRole("button", { name: "New session" }),
    );
    await waitFor(() => {
        expect(screen.queryByRole("dialog")).toBeNull();
    });

    await user.click(screen.getByRole("button", { name: "Expand sidebar" }));
    const settingsSheet = await screen.findByRole("dialog", {
        name: "Sidebar",
    });
    await user.click(
        within(settingsSheet).getByRole("link", { name: "Settings" }),
    );
    await atPath("/settings/appearance");
    await screen.findByRole("heading", { level: 1, name: "Appearance" });
    await waitFor(() => {
        expect(screen.queryByRole("dialog")).toBeNull();
    });

    await user.click(screen.getByRole("button", { name: "Expand sidebar" }));
    const navSheet = await screen.findByRole("dialog", { name: "Sidebar" });
    await user.click(
        within(navSheet).getByRole("link", { name: /AI providers/u }),
    );
    await atPath("/settings/providers");
    await waitFor(() => {
        expect(screen.queryByRole("dialog")).toBeNull();
    });

    await user.click(screen.getByRole("button", { name: "Expand sidebar" }));
    const backSheet = await screen.findByRole("dialog", { name: "Sidebar" });
    await user.click(
        within(backSheet).getByRole("link", { name: "Back to sessions" }),
    );
    await atPath("/");
    await waitFor(() => {
        expect(screen.queryByRole("dialog")).toBeNull();
    });
});

it("paints the desktop title bar for the theme", async () => {
    const user = userEvent.setup();
    const bridge = desktopBridge();
    window.lemmaDesktop = bridge;
    localStorage.setItem("lemma.theme", "dark");
    await start("/");

    await sessionRows();
    await waitFor(() => {
        expect(bridge.setTitleBar).toHaveBeenLastCalledWith("dark");
    });

    await user.dblClick(titleBar());
    expect(bridge.toggleMaximize).toHaveBeenCalledOnce();
});

it("paints the desktop title bar with the light theme by default", async () => {
    const bridge = desktopBridge();
    window.lemmaDesktop = bridge;
    await start("/");

    await sessionRows();
    await waitFor(() => {
        expect(bridge.setTitleBar).toHaveBeenLastCalledWith("light");
    });
});

it("dims the desktop title bar while a modal covers the page", async () => {
    const user = userEvent.setup();
    const bridge = desktopBridge();
    window.lemmaDesktop = bridge;
    setViewportWidth(500);
    await start("/");

    await user.click(
        await screen.findByRole("button", { name: "Expand sidebar" }),
    );
    const sheet = await screen.findByRole("dialog", { name: "Sidebar" });
    expect(bridge.setTitleBar).toHaveBeenLastCalledWith("light-dimmed");

    await user.click(
        within(sheet).getByRole("button", { name: "Collapse sidebar" }),
    );
    await waitFor(() => {
        expect(bridge.setTitleBar).toHaveBeenLastCalledWith("light");
    });
});

it.each(["/", "/sessions/c1"])(
    "offers to load the providers again on %s after a failure",
    async (path) => {
        const user = userEvent.setup();
        rpc.listProviders
            .mockRejectedValueOnce(new Error("offline"))
            .mockResolvedValueOnce({
                capabilityCatalog: [],
                paramCatalog: [],
                providers: [
                    wireProvider({
                        id: "p1",
                        models: [wireModel({ id: "m1", enabled: true })],
                    }),
                ],
            });
        await start(path);

        const retry = await screen.findByRole("button", { name: "Retry" });
        const composer = screen.getByRole("textbox", {
            name: "Type a message…",
        });
        expect(composer).toHaveProperty("disabled", true);
        await user.click(retry);

        await waitFor(() => {
            expect(composer).toHaveProperty("disabled", false);
        });
        expect(rpc.listProviders).toHaveBeenCalledTimes(2);
        expect(
            screen.queryByRole("textbox", { name: "Set up a model to start" }),
        ).toBeNull();
    },
);

/** Lists `c1` and `c2` over a watch that takes further frames. */
const listOpenly = () => {
    const frames = frameSource<SessionListFrame>();
    frames.push(
        wireSessionListFrame(
            [session("c1", "Trip plans", "/work/proj"), session("c2", "")],
            { reset: true },
        ),
    );
    rpc.watchSessions.mockImplementation(frames.watch);
    return {
        reportDeleted: (id: string) =>
            frames.push(wireSessionListFrame([], { deleted: [id] })),
    };
};

const askToDelete = async (user: UserEvent, title: string) => {
    const row = (await sessionRows()).getByText(title).closest("li");
    const actions = row?.querySelector('[aria-label="More actions"]');
    if (!(actions instanceof HTMLElement)) {
        throw new TypeError(`no actions for ${title}`);
    }
    await user.click(actions);
    await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
    await user.click(await screen.findByRole("button", { name: "Delete" }));
};

const expectNothingSent = () => {
    expect(rpc.setDraft).not.toHaveBeenCalled();
    expect(rpc.releaseControl).not.toHaveBeenCalled();
};

it("goes home from a session it deleted", async () => {
    const user = userEvent.setup();
    rpc.deleteSession.mockResolvedValue();
    listOpenly();
    await start("/sessions/c1");
    await screen.findByRole("textbox", { name: "Set up a model to start" });

    await askToDelete(user, "Trip plans");

    await atPath("/");
    expect(rpc.deleteSession).toHaveBeenCalledExactlyOnceWith({ id: "c1" });
    expect(screen.queryByRole("status", { name: "Loading…" })).toBeNull();
    expectNothingSent();
});

it("stays on the session opened while another one is being deleted", async () => {
    const user = userEvent.setup();
    const deleting = Promise.withResolvers<undefined>();
    rpc.deleteSession.mockReturnValue(deleting.promise);
    const { reportDeleted } = listOpenly();
    await start("/sessions/c1");
    await askToDelete(user, "Trip plans");
    await user.click((await sessionRows()).getByText("New session"));
    await atPath("/sessions/c2");

    deleting.resolve(undefined);
    reportDeleted("c1");

    await waitFor(() => {
        expect(screen.queryByText("Trip plans")).toBeNull();
    });
    expect(window.location.pathname).toBe("/sessions/c2");
});

it("goes home from a session another client deleted", async () => {
    const { reportDeleted } = listOpenly();
    await start("/sessions/c1");
    await screen.findByRole("textbox", { name: "Set up a model to start" });
    expect(window.location.pathname).toBe("/sessions/c1");

    reportDeleted("c1");

    await atPath("/");
    expect(screen.queryByRole("status", { name: "Loading…" })).toBeNull();
    expectNothingSent();
});

it("forgets sessions deleted while the settings are open", async () => {
    const user = userEvent.setup();
    const { reportDeleted } = listOpenly();
    await start("/sessions/c1");
    await sessionRows();
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await atPath("/settings/appearance");
    const back = await screen.findByRole("link", { name: "Back to sessions" });

    reportDeleted("c2");
    reportDeleted("c1");
    await user.click(back);

    await atPath("/");
    expect(window.location.pathname).toBe("/");
    expectNothingSent();
});

const NO_SETTINGS: SessionSettings = { params: {} };
const STORED_MODEL: SessionSettings = {
    model: { endpointId: "p1:openai-chat-completions", model: "m3" },
    params: {},
};

/** Answers `settings` for session `c1` and empty settings for any other key. */
const settingsOfC1 =
    (settings: SessionSettings) =>
    ({ sessionId }: { sessionId?: string }) =>
        Promise.resolve(sessionId === "c1" ? settings : NO_SETTINGS);

it.each([
    ["latest reply", NO_SETTINGS, "M1"],
    ["stored", STORED_MODEL, "M3"],
])(
    "carries the %s model of the open session on explicit New Session and falls back to the engine default after deletion",
    async (_label, stored, carried) => {
        const user = userEvent.setup();
        const { reportDeleted } = listOpenly();
        rpc.getSessionSettings.mockImplementation(settingsOfC1(stored));
        const m1: ModelChoice = {
            endpointId: "p1:openai-chat-completions",
            model: "m1",
        };
        const m2: ModelChoice = {
            endpointId: "p1:openai-chat-completions",
            model: "m2",
        };
        rpc.listProviders.mockResolvedValue({
            capabilityCatalog: [],
            paramCatalog: [],
            defaultModel: m2,
            providers: [
                wireProvider({
                    id: "p1",
                    models: [
                        wireModel({ id: "m1", name: "M1" }),
                        wireModel({ id: "m2", name: "M2" }),
                        wireModel({ id: "m3", name: "M3" }),
                    ],
                }),
            ],
        });
        rpc.listMessages.mockResolvedValue(
            wireMessages({
                messages: [
                    wireMessage({
                        id: "u1",
                        role: "user",
                        blocks: [{ case: "text", value: "Hi" }],
                    }),
                    wireMessage({
                        id: "a1",
                        parentId: "u1",
                        role: "assistant",
                        endpointId: m1.endpointId,
                        model: m1.model,
                        blocks: [{ case: "text", value: "Hello" }],
                    }),
                ],
                leafId: "a1",
            }),
        );

        await start("/");
        expect(await screen.findByRole("button", { name: "M2" })).toBeDefined();

        await user.click((await sessionRows()).getByText("Trip plans"));
        await atPath("/sessions/c1");
        expect(
            await screen.findByRole("button", { name: carried }),
        ).toBeDefined();

        await user.click(
            within(sidebar()).getAllByRole("button", {
                name: "New session",
            })[0]!,
        );
        await atPath("/");
        expect(
            await screen.findByRole("button", { name: carried }),
        ).toBeDefined();

        await user.click((await sessionRows()).getByText("Trip plans"));
        await atPath("/sessions/c1");
        expect(
            await screen.findByRole("button", { name: carried }),
        ).toBeDefined();

        reportDeleted("c1");
        await atPath("/");
        expect(await screen.findByRole("button", { name: "M2" })).toBeDefined();
    },
);
