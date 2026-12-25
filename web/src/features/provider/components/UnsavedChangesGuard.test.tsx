import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, Link, RouterProvider } from "react-router";
import { beforeEach, expect, it, vi } from "vitest";

import type { Provider } from "@/gen/wire/Provider";
import { wireProvider } from "@/testing/wire";
import { TooltipProvider } from "@/ui";

import { useProviderStore } from "../store";
import { ProviderPanel } from "./ProviderPanel";

const rpc = vi.hoisted(() => ({
    listProviders:
        vi.fn<
            () => Promise<{
                providers: Provider[];
                capabilityCatalog: never[];
                paramCatalog: never[];
            }>
        >(),
}));

vi.mock("@/rpc/clients", () => ({ providerClient: rpc }));

const dialog = () => screen.queryByRole("alertdialog");

const choose = async (name: "Discard" | "Keep editing") => {
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name }));
    await vi.waitFor(() => {
        expect(dialog()).toBeNull();
    });
};

const editName = async (text: string) => {
    const user = userEvent.setup();
    await user.type(await screen.findByLabelText("Provider name"), text);
};

const unloadPrevented = (): boolean => {
    const event = new Event("beforeunload", { cancelable: true });
    window.dispatchEvent(event);
    return event.defaultPrevented;
};

const renderPanel = () =>
    render(
        <TooltipProvider>
            <ProviderPanel initialSelectedId={null} />
        </TooltipProvider>,
    );

beforeEach(() => {
    useProviderStore.setState(useProviderStore.getInitialState());
    rpc.listProviders.mockResolvedValue({
        providers: ["Acme", "Beta"].map((name) =>
            wireProvider({
                id: name.toLowerCase(),
                identifier: name.toLowerCase(),
                name,
                source: "custom",
            }),
        ),
        capabilityCatalog: [],
        paramCatalog: [],
    });
});

it("asks before another provider replaces unsaved edits", async () => {
    const user = userEvent.setup();
    renderPanel();
    await editName(" 2");

    await user.click(screen.getByRole("button", { name: /^Acme/u }));
    expect(dialog()).toBeNull();

    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    await choose("Keep editing");
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "Acme 2",
    );

    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    await choose("Discard");
    expect(screen.getByRole("heading", { name: "Beta" })).toBeDefined();

    await user.click(screen.getByRole("button", { name: /^Acme/u }));
    expect(dialog()).toBeNull();
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "Acme",
    );
});

it("asks on the way to and from the new provider page", async () => {
    const user = userEvent.setup();
    renderPanel();
    await editName(" 2");

    await user.click(screen.getByRole("button", { name: "New provider" }));
    await choose("Discard");
    expect(screen.getByRole("heading", { name: "New provider" })).toBeDefined();

    await editName("Corp");
    await user.click(screen.getByRole("button", { name: "New provider" }));
    expect(dialog()).toBeNull();
    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    await choose("Keep editing");
    expect(screen.getByRole("heading", { name: "Corp" })).toBeDefined();

    await user.click(screen.getByRole("button", { name: /^Beta/u }));
    await choose("Discard");
    expect(screen.getByRole("heading", { name: "Beta" })).toBeDefined();
});

it("holds a route change back until the edits are discarded", async () => {
    const user = userEvent.setup();
    const router = createMemoryRouter([
        {
            path: "/",
            element: (
                <TooltipProvider>
                    <Link to="/other">Leave</Link>
                    <ProviderPanel initialSelectedId={null} />
                </TooltipProvider>
            ),
        },
        { path: "/other", element: <p>Other page</p> },
    ]);
    render(<RouterProvider router={router} />);
    await editName(" 2");

    await user.click(screen.getByRole("link", { name: "Leave" }));
    await choose("Keep editing");
    expect(router.state.location.pathname).toBe("/");
    expect(screen.getByLabelText("Provider name")).toHaveProperty(
        "value",
        "Acme 2",
    );

    await user.click(screen.getByRole("link", { name: "Leave" }));
    await choose("Discard");
    expect(await screen.findByText("Other page")).toBeDefined();
});

it("prevents closing the page only while edits are unsaved", async () => {
    const user = userEvent.setup();
    renderPanel();
    await screen.findByRole("heading", { name: "Acme" });
    expect(unloadPrevented()).toBe(false);

    await editName(" 2");
    expect(unloadPrevented()).toBe(true);

    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(unloadPrevented()).toBe(false);
});
