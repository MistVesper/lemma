import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";

import { FailureSchema } from "@/gen/lemma/v1/errors_pb";
import { i18n } from "@/i18n";
import { Toaster, toast } from "@/ui";

import { showFailureTextToast, showFailureToast } from "./failure-toast";

const t = i18n.t;

beforeEach(() => {
    toast.dismiss();
});

it("shows a failed request with an action that copies its detail", async () => {
    const user = userEvent.setup();
    render(<Toaster />);

    showFailureToast(new ConnectError("db: closed", Code.Internal), t);

    expect(await screen.findByText("Internal error")).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Copy details" }));

    expect(await navigator.clipboard.readText()).toBe("db: closed");
});

it("shows a dropped connection without a copy action", async () => {
    render(<Toaster />);

    showFailureToast(new ConnectError("down", Code.Unavailable), t);

    expect(
        await screen.findByText("Connection failed, try again"),
    ).toBeDefined();
    expect(screen.queryByRole("button", { name: "Copy details" })).toBeNull();
});

it("keeps one toast for the same failure shown twice", async () => {
    render(<Toaster />);

    showFailureToast(new ConnectError("down", Code.Unavailable), t);
    showFailureToast(new ConnectError("down", Code.Unavailable), t);

    await screen.findByText("Connection failed, try again");
    expect(screen.getAllByText("Connection failed, try again")).toHaveLength(1);
});

it("shows nothing for a canceled request", () => {
    render(<Toaster />);

    showFailureToast(new ConnectError("canceled", Code.Canceled), t);

    expect(screen.queryByText("Internal error")).toBeNull();
    expect(screen.queryByRole("button", { name: "Copy details" })).toBeNull();
});

it("shows composed text without an action when the failure carries no detail", async () => {
    render(<Toaster />);

    showFailureTextToast(
        create(FailureSchema, { kind: { case: "internal", value: {} } }),
        "Draft not saved: Internal error",
        t,
    );

    const shown = await screen.findByText("Draft not saved: Internal error");

    expect(shown.closest("[data-sonner-toast]")?.querySelector("button")).toBe(
        null,
    );
});
