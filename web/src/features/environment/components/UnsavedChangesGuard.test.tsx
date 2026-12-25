import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, Link } from "react-router";
import { RouterProvider } from "react-router/dom";
import { beforeEach, expect, it, vi } from "vitest";

import type { Environment } from "@/gen/wire/Environment";
import { BrowserAdapter } from "@/platform/browser";
import { getPlatform } from "@/platform/platform";
import { Toaster, TooltipProvider } from "@/ui";

import { useEnvironmentStore } from "../store";
import { EnvironmentPanel } from "./EnvironmentPanel";

const rpc = vi.hoisted(() => ({
    getEnvironment: vi.fn<() => Promise<Environment>>(),
    updateEnvironment: vi.fn<() => Promise<Environment>>(),
}));

vi.mock("@/rpc/clients", () => ({ environmentClient: rpc }));
vi.mock("@/platform/platform", () => ({ getPlatform: vi.fn<() => unknown>() }));

const STORED: Environment = {
    resolvedShell: "sh",
    availableShells: [{ id: "sh", label: "POSIX sh" }],
    extraPath: ["/opt/tools"],
    variables: [],
};

const openPage = async () => {
    const router = createMemoryRouter([
        {
            path: "/",
            element: (
                <TooltipProvider>
                    <Toaster />
                    <Link to="/other">Leave</Link>
                    <EnvironmentPanel />
                </TooltipProvider>
            ),
        },
        { path: "/other", element: <p>Another page</p> },
    ]);
    render(<RouterProvider router={router} />);
    await screen.findByRole("button", { name: "Add directory" });
    return userEvent.setup();
};

const click = async (
    user: ReturnType<typeof userEvent.setup>,
    role: string,
    name: string,
) => user.click(await screen.findByRole(role, { name }));

const isUnloadQuestioned = () =>
    !window.dispatchEvent(new Event("beforeunload", { cancelable: true }));

beforeEach(() => {
    vi.resetAllMocks();
    useEnvironmentStore.setState(useEnvironmentStore.getInitialState());
    rpc.getEnvironment.mockResolvedValue(STORED);
    vi.mocked(getPlatform).mockReturnValue(new BrowserAdapter());
});

it("leaves an unchanged page without asking", async () => {
    const user = await openPage();
    expect(isUnloadQuestioned()).toBe(false);

    await click(user, "link", "Leave");

    expect(await screen.findByText("Another page")).toBeDefined();
});

it("asks before leaving with unsaved changes", async () => {
    const user = await openPage();
    await click(user, "button", "Remove /opt/tools");
    expect(isUnloadQuestioned()).toBe(true);

    await click(user, "link", "Leave");
    expect(
        await screen.findByRole("alertdialog", {
            name: "Discard unsaved changes?",
        }),
    ).toBeDefined();
    await click(user, "button", "Keep editing");
    await waitFor(() => {
        expect(screen.queryByRole("alertdialog")).toBeNull();
    });
    expect(screen.getByText("No directories added.")).toBeDefined();

    await click(user, "link", "Leave");
    await click(user, "button", "Discard");
    expect(await screen.findByText("Another page")).toBeDefined();
    expect(isUnloadQuestioned()).toBe(false);
});

it("leaves without asking once the changes are saved", async () => {
    rpc.updateEnvironment.mockResolvedValue({ ...STORED, extraPath: [] });
    const user = await openPage();
    await click(user, "button", "Remove /opt/tools");
    await click(user, "button", "Save");
    await screen.findByText("Environment saved");
    expect(isUnloadQuestioned()).toBe(false);

    await click(user, "link", "Leave");

    expect(await screen.findByText("Another page")).toBeDefined();
});

it("lets the desktop window close with unsaved changes", async () => {
    vi.mocked(getPlatform).mockReturnValue({
        openChannel: vi.fn<ReturnType<typeof getPlatform>["openChannel"]>(),
        window: { setTitleBar: () => {}, toggleMaximize: () => {} },
        titlebarHeight: 40,
    });
    const user = await openPage();

    await click(user, "button", "Remove /opt/tools");

    expect(isUnloadQuestioned()).toBe(false);
});
