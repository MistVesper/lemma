import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import {
    FailureSchema,
    Unauthenticated_Reason,
} from "@/gen/lemma/v1/errors_pb";

import { ApiFormat } from "../api-format";
import { ConnectionCheck } from "./ConnectionCheck";

type Props = Parameters<typeof ConnectionCheck>[0];

const props = (patch: Partial<Props> = {}): Props => ({
    models: ["m1", "m2"],
    target: {
        apiKey: "key",
        baseUrl: "url",
        apiPath: "path",
        apiFormat: ApiFormat.OPENAI,
    },
    disabled: false,
    onCheck: () => Promise.resolve(),
    ...patch,
});

const checkButton = () => screen.getByRole("button", { name: "Check" });

it("reports that the first model answered", async () => {
    const user = userEvent.setup();
    const onCheck = vi.fn<(model: string) => Promise<void>>(() =>
        Promise.resolve(),
    );
    render(<ConnectionCheck {...props({ onCheck })} />);

    await user.click(checkButton());

    expect(await screen.findByText("The provider answered.")).toBeDefined();
    expect(onCheck).toHaveBeenCalledWith("m1");
});

it("checks the picked model and shows the classified failure with its detail", async () => {
    const user = userEvent.setup();
    const onCheck = vi.fn<(model: string) => Promise<void>>(() =>
        Promise.reject(
            new ConnectError("unauthorized", Code.Unauthenticated, undefined, [
                {
                    desc: FailureSchema,
                    value: create(FailureSchema, {
                        kind: {
                            case: "unauthenticated",
                            value: {
                                reason: Unauthenticated_Reason.API_KEY_INVALID,
                            },
                        },
                        detail: "upstream 401: invalid key",
                    }),
                },
            ]),
        ),
    );
    render(<ConnectionCheck {...props({ onCheck })} />);

    await user.click(screen.getByRole("combobox"));
    await user.click(await screen.findByRole("option", { name: "m2" }));
    await user.click(checkButton());

    expect(
        await screen.findByText(
            "The API key is invalid, update it in the provider settings",
        ),
    ).toBeDefined();
    expect(onCheck).toHaveBeenCalledWith("m2");
    expect(screen.queryByText("upstream 401: invalid key")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Show details" }));

    expect(screen.getByText("upstream 401: invalid key")).toBeDefined();
    expect(screen.getByRole("button", { name: "Hide details" })).toBeDefined();
});

it("shows a request failure as the check result", async () => {
    const user = userEvent.setup();
    render(
        <ConnectionCheck
            {...props({
                onCheck: () =>
                    Promise.reject(
                        new ConnectError("db: closed", Code.Internal),
                    ),
            })}
        />,
    );

    await user.click(checkButton());

    expect(await screen.findByText("Internal error")).toBeDefined();
    expect(screen.getByRole("button", { name: "Copy details" })).toBeDefined();
});

it("shows no result when the check was canceled", async () => {
    const user = userEvent.setup();
    render(
        <ConnectionCheck
            {...props({
                onCheck: () =>
                    Promise.reject(new ConnectError("canceled", Code.Canceled)),
            })}
        />,
    );

    await user.click(checkButton());

    expect(screen.queryByRole("alert")).toBeNull();
    expect(checkButton()).toHaveProperty("disabled", false);
});

it("drops a result once the connection settings change", async () => {
    const user = userEvent.setup();
    const answer = Promise.withResolvers<undefined>();
    const { rerender } = render(
        <ConnectionCheck {...props({ onCheck: () => answer.promise })} />,
    );

    await user.click(checkButton());
    expect(checkButton().getAttribute("aria-busy")).toBe("true");
    rerender(
        <ConnectionCheck
            {...props({
                target: {
                    apiKey: "other",
                    baseUrl: "url",
                    apiPath: "path",
                    apiFormat: ApiFormat.OPENAI,
                },
                onCheck: () => answer.promise,
            })}
        />,
    );
    answer.resolve(undefined);
    await answer.promise;

    expect(screen.queryByText("The provider answered.")).toBeNull();
    expect(
        screen.getByText(
            "Sends a short request with the selected model to confirm the provider answers.",
        ),
    ).toBeDefined();
});

it("falls back to the first model when the picked one is removed", async () => {
    const user = userEvent.setup();
    const onCheck = vi.fn<(model: string) => Promise<void>>(() =>
        Promise.resolve(),
    );
    const { rerender } = render(<ConnectionCheck {...props({ onCheck })} />);
    await user.click(screen.getByRole("combobox"));
    await user.click(await screen.findByRole("option", { name: "m2" }));

    rerender(<ConnectionCheck {...props({ models: ["m1"], onCheck })} />);
    await user.click(checkButton());

    expect(onCheck).toHaveBeenCalledWith("m1");
});

it("keeps the newer check when an older one finishes late", async () => {
    const user = userEvent.setup();
    const first = Promise.withResolvers<undefined>();
    const onCheck = vi
        .fn<(model: string) => Promise<void>>()
        .mockReturnValueOnce(first.promise)
        .mockImplementation(() => Promise.resolve());
    render(<ConnectionCheck {...props({ onCheck })} />);

    await user.click(checkButton());
    await user.click(screen.getByRole("combobox"));
    await user.click(await screen.findByRole("option", { name: "m2" }));
    await user.click(checkButton());
    await screen.findByText("The provider answered.");
    await act(async () => {
        first.reject(new ConnectError("db: closed", Code.Internal));
        await expect(first.promise).rejects.toThrow("db: closed");
    });

    expect(screen.getByText("The provider answered.")).toBeDefined();
    expect(screen.queryByText("Internal error")).toBeNull();
});

it("cannot check without a model or a valid connection", () => {
    const { rerender } = render(<ConnectionCheck {...props({ models: [] })} />);

    expect(screen.getByText("Add a model first")).toBeDefined();
    expect(checkButton()).toHaveProperty("disabled", true);
    rerender(<ConnectionCheck {...props({ disabled: true })} />);
    expect(checkButton()).toHaveProperty("disabled", true);
});
