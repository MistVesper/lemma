import { Code, ConnectError } from "@connectrpc/connect";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";

import { i18n } from "@/i18n";

import { FailureLines, FailureNotice } from "./failure-notice";

const t = i18n.t;

it("shows the failure text and copies its detail", async () => {
    const user = userEvent.setup();
    render(
        <FailureNotice
            cause={new ConnectError("down", Code.Unavailable)}
            t={t}
        />,
    );

    expect(screen.getByText("Connection failed, try again")).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Copy details" }));

    expect(await navigator.clipboard.readText()).toBe("down");
    expect(await screen.findByRole("button", { name: "Copied" })).toBeDefined();
});

it("shows nothing for a canceled request", () => {
    const { container } = render(
        <FailureNotice
            cause={new ConnectError("canceled", Code.Canceled)}
            t={t}
        />,
    );

    expect(container.textContent).toBe("");
});

it("shows lines without a copy action when the failure carries no detail", () => {
    render(
        <FailureLines
            lines={[
                "Model ID is already taken",
                "Model parameter is out of range",
            ]}
            detail=""
            t={t}
        />,
    );

    expect(screen.getByText(/Model ID is already taken/u)).toBeDefined();
    expect(screen.getByText(/Model parameter is out of range/u)).toBeDefined();
    expect(screen.queryByRole("button")).toBeNull();
});
