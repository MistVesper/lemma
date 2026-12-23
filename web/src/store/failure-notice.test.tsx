import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";

import { i18n } from "@/i18n";
import { RpcError } from "@/rpc/errors";

import { FailureLine, FailureLines, FailureNotice } from "./failure-notice";

const t = i18n.t;

it("reads an absent failure as the general internal text without a detail", () => {
    render(
        <FailureLine
            failure={undefined}
            t={t}
        />,
    );

    expect(screen.getByText("Internal error")).toBeDefined();
    expect(screen.queryByRole("button", { name: "Show details" })).toBeNull();
});

it("shows the failure text and copies its detail", async () => {
    const user = userEvent.setup();
    render(
        <FailureNotice
            cause={new RpcError({ reason: "internal", detail: "db: closed" })}
            t={t}
        />,
    );

    expect(screen.getByText("Internal error")).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Copy details" }));

    expect(await navigator.clipboard.readText()).toBe("db: closed");
    expect(await screen.findByRole("button", { name: "Copied" })).toBeDefined();
});

it("keeps the detail hidden until its toggle opens it", async () => {
    const user = userEvent.setup();
    render(
        <FailureNotice
            cause={new RpcError({ reason: "internal", detail: "db: closed" })}
            t={t}
        />,
    );

    expect(screen.queryByText("db: closed")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Show details" }));

    expect(screen.getByText("db: closed")).toBeDefined();

    await user.click(screen.getByRole("button", { name: "Hide details" }));

    expect(screen.queryByText("db: closed")).toBeNull();
});

it("collapses a detail once another failure replaces it", async () => {
    const user = userEvent.setup();
    const { rerender } = render(
        <FailureLines
            lines={["Internal error"]}
            detail="db: closed"
            t={t}
        />,
    );

    await user.click(screen.getByRole("button", { name: "Show details" }));
    expect(screen.getByText("db: closed")).toBeDefined();

    rerender(
        <FailureLines
            lines={["Internal error"]}
            detail="db: locked"
            t={t}
        />,
    );

    expect(screen.queryByText("db: locked")).toBeNull();
    expect(screen.getByRole("button", { name: "Show details" })).toBeDefined();

    await user.click(screen.getByRole("button", { name: "Show details" }));

    expect(screen.getByText("db: locked")).toBeDefined();
    expect(screen.queryByText("db: closed")).toBeNull();
});

it("shows nothing for a canceled request", () => {
    const { container } = render(
        <FailureNotice
            cause={new DOMException("canceled", "AbortError")}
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
