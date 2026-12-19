import { Code, ConnectError } from "@connectrpc/connect";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import {
    FailureSchema,
    FieldViolation_Field,
    FieldViolation_Rule,
    InvalidArgument_Reason,
} from "@/gen/lemma/v1/errors_pb";

import { ApiFormat } from "../api-format";
import { NewProviderForm } from "./NewProviderForm";
import type { NewProviderData } from "./NewProviderForm";

const renderForm = (
    onSave = vi.fn<(data: NewProviderData) => Promise<void>>(() =>
        Promise.resolve(),
    ),
    onCancel = vi.fn<() => void>(),
) => {
    render(
        <NewProviderForm
            onSave={onSave}
            onCancel={onCancel}
        />,
    );
    return { onSave, onCancel };
};

const heading = () => screen.getByRole("heading", { level: 1 }).textContent;

const fill = (
    user: UserEvent,
    fields: Partial<
        Record<"Provider ID" | "Provider name" | "Base URL", string>
    >,
): Promise<void> =>
    Object.entries(fields).reduce(
        (typed, [label, value]) =>
            typed.then(() => user.type(screen.getByLabelText(label), value)),
        Promise.resolve(),
    );

const save = (user: UserEvent) =>
    user.click(screen.getByRole("button", { name: "Save and create" }));
it("titles the page by name, then by ID, then as a new provider", async () => {
    const user = userEvent.setup();
    renderForm();

    expect(heading()).toBe("New provider");
    await fill(user, { "Provider ID": "corp" });
    expect(heading()).toBe("corp");
    await fill(user, { "Provider name": "Corp AI" });
    expect(heading()).toBe("Corp AI");
});

it("creates an OpenAI provider named after its ID by default", async () => {
    const user = userEvent.setup();
    const { onSave } = renderForm();

    await fill(user, {
        "Provider ID": " corp ",
        "Base URL": " https://api.corp.dev/v1 ",
    });
    await save(user);

    expect(onSave).toHaveBeenCalledWith({
        apiFormat: ApiFormat.OPENAI,
        identifier: "corp",
        name: "corp",
        apiKey: "",
        baseUrl: "https://api.corp.dev/v1",
        apiPath: "",
        modelsPath: "",
    });
});

it("creates a Gemini provider with its own name and custom paths", async () => {
    const user = userEvent.setup();
    const { onSave } = renderForm();

    const format = screen.getByRole("combobox", { name: "API format" });
    expect(format.textContent).toBe("OpenAI");
    await user.click(format);
    await user.click(await screen.findByRole("option", { name: "Gemini" }));
    expect(format.textContent).toBe("Gemini");
    await user.click(
        screen.getByRole("button", { name: "Custom endpoint paths" }),
    );
    expect(
        screen.getByText(/\{model\} is replaced by the model ID/u),
    ).toBeDefined();
    await fill(user, {
        "Provider ID": "g",
        "Provider name": " Google ",
        "Base URL": "https://generativelanguage.googleapis.com",
    });
    await user.type(screen.getByLabelText("API key"), " key ");
    await user.type(screen.getByLabelText("Request path"), " /v1/models ");
    await user.type(screen.getByLabelText("Model list path"), " /v1/list ");
    await save(user);

    expect(onSave).toHaveBeenCalledWith({
        apiFormat: ApiFormat.GEMINI,
        identifier: "g",
        name: "Google",
        apiKey: "key",
        baseUrl: "https://generativelanguage.googleapis.com",
        apiPath: "/v1/models",
        modelsPath: "/v1/list",
    });
});

it("shows the violations of a refused save under the inputs they name", async () => {
    const user = userEvent.setup();
    renderForm(
        vi.fn<(data: NewProviderData) => Promise<void>>(() =>
            Promise.reject(
                new ConnectError("invalid", Code.InvalidArgument, undefined, [
                    {
                        desc: FailureSchema,
                        value: {
                            kind: {
                                case: "invalidArgument",
                                value: {
                                    reason: InvalidArgument_Reason.FIELD,
                                    fields: [
                                        {
                                            field: FieldViolation_Field.PROVIDER_IDENTIFIER,
                                            rule: FieldViolation_Rule.REQUIRED,
                                        },
                                        {
                                            field: FieldViolation_Field.PROVIDER_BASE_URL,
                                            rule: FieldViolation_Rule.MALFORMED,
                                        },
                                        {
                                            field: FieldViolation_Field.MODEL_ID,
                                            rule: FieldViolation_Rule.TAKEN,
                                        },
                                    ],
                                },
                            },
                            detail: "identifier blank",
                        },
                    },
                ]),
            ),
        ),
    );

    await fill(user, { "Provider ID": "corp" });
    await save(user);

    expect(await screen.findByText("Provider ID is required")).toBeDefined();
    expect(screen.getByText("Base URL is not in a valid format")).toBeDefined();
    expect(screen.getByText("Model ID is already taken")).toBeDefined();
    expect(
        screen.getByLabelText("Provider ID").getAttribute("aria-invalid"),
    ).toBe("true");
    expect(
        screen.getAllByRole("button", { name: "Copy details" }),
    ).toHaveLength(3);
});

it("shows why the provider could not be created", async () => {
    const user = userEvent.setup();
    renderForm(
        vi.fn<(data: NewProviderData) => Promise<void>>(() =>
            Promise.reject(new ConnectError("down", Code.Unavailable)),
        ),
    );

    await fill(user, { "Provider ID": "corp", "Base URL": "https://a.dev" });
    await save(user);

    const alert = await screen.findByRole("alert");
    expect(
        within(alert).getByText("Connection failed, try again"),
    ).toBeDefined();
    expect(
        within(alert).getByRole("button", { name: "Copy details" }),
    ).toBeDefined();
    expect(
        screen.getByRole("button", { name: "Save and create" }),
    ).toHaveProperty("disabled", false);
});

it("shows nothing when saving was canceled", async () => {
    const user = userEvent.setup();
    const onSave = vi.fn<(data: NewProviderData) => Promise<void>>(() =>
        Promise.reject(new ConnectError("canceled", Code.Canceled)),
    );
    renderForm(onSave);

    await fill(user, { "Provider ID": "corp", "Base URL": "https://a.dev" });
    await save(user);

    await vi.waitFor(() => {
        expect(onSave).toHaveBeenCalled();
    });
    const tick = Promise.withResolvers<number>();
    setTimeout(() => tick.resolve(0), 0);
    await tick.promise;

    expect(screen.queryByRole("alert")).toBeNull();
    expect(
        screen.getByRole("button", { name: "Save and create" }),
    ).toHaveProperty("disabled", false);
});

it("cancels creating", async () => {
    const user = userEvent.setup();
    const { onCancel } = renderForm();

    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(onCancel).toHaveBeenCalledOnce();
});
