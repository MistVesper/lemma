import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";

import { i18n } from "@/i18n";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { rpcFailure } from "@/testing/engine";
import { Toaster, toast } from "@/ui/primitives/sonner";

import { showFailureTextToast, showFailureToast } from "./failure-toast";

const t = i18n.t;

beforeEach(() => {
    toast.dismiss();
});

it("shows a failed request with an action that copies its detail", async () => {
    const user = userEvent.setup();
    render(<Toaster />);

    showFailureToast(rpcFailure("internal", "db: closed"), t);

    expect(await screen.findByText("Internal error")).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Copy details" }));

    expect(await navigator.clipboard.readText()).toBe("db: closed");
});

it("shows a dropped connection without a copy action", async () => {
    render(<Toaster />);

    showFailureToast(new RpcError(ENGINE_DISCONNECTED), t);

    expect(
        await screen.findByText("Connection failed. Try again."),
    ).toBeDefined();
    expect(screen.queryByRole("button", { name: "Copy details" })).toBeNull();
});

it("keeps one toast for the same failure shown twice", async () => {
    render(<Toaster />);

    showFailureToast(new RpcError(ENGINE_DISCONNECTED), t);
    showFailureToast(new RpcError(ENGINE_DISCONNECTED), t);

    await screen.findByText("Connection failed. Try again.");
    expect(screen.getAllByText("Connection failed. Try again.")).toHaveLength(
        1,
    );
});

it("shows nothing for a canceled request", () => {
    render(<Toaster />);

    showFailureToast(new DOMException("canceled", "AbortError"), t);

    expect(screen.queryByText("Internal error")).toBeNull();
    expect(screen.queryByRole("button", { name: "Copy details" })).toBeNull();
});

it("shows composed text without an action when the failure carries no detail", async () => {
    render(<Toaster />);

    showFailureTextToast(
        { case: "answered", value: { reason: "internal", detail: "" } },
        "Draft not saved: Internal error",
        t,
    );

    const shown = await screen.findByText("Draft not saved: Internal error");

    expect(shown.closest("[data-sonner-toast]")?.querySelector("button")).toBe(
        null,
    );
});
