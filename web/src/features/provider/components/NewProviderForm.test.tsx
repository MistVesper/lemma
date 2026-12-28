import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import { rpcFailure } from "@/testing/engine";

import type { NewProvider } from "../store";
import { NewProviderForm } from "./NewProviderForm";

const renderForm = (
    onSave = vi.fn<(data: NewProvider) => Promise<void>>(() =>
        Promise.resolve(),
    ),
    onCancel = vi.fn<() => void>(),
) => {
    render(
        <NewProviderForm
            renderIndex={() => null}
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

it("asks for the ID before the name and offers the ID as the fallback name", async () => {
    const user = userEvent.setup();
    renderForm();
    const identifier = screen.getByLabelText("Provider ID");
    const name = screen.getByLabelText("Provider name");

    expect(
        identifier.compareDocumentPosition(name) &
            Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
    expect(name).toHaveProperty(
        "placeholder",
        identifier.getAttribute("placeholder"),
    );
    await user.type(identifier, " corp ");
    expect(name).toHaveProperty("placeholder", "corp");
    await user.clear(identifier);
    expect(name).toHaveProperty(
        "placeholder",
        identifier.getAttribute("placeholder"),
    );
});

it("creates an OpenAI Chat Completions provider named after its ID by default", async () => {
    const user = userEvent.setup();
    const { onSave } = renderForm();

    await fill(user, {
        "Provider ID": " corp ",
        "Base URL": " https://api.corp.dev/v1 ",
    });
    await save(user);

    expect(onSave).toHaveBeenCalledWith({
        apiFormat: "openai-chat-completions",
        identifier: "corp",
        name: "corp",
        apiKey: "",
        baseUrl: "https://api.corp.dev/v1",
        apiPath: "",
        modelsPath: "",
    });
});

it("creates a Google Generative AI provider with its own name and custom paths", async () => {
    const user = userEvent.setup();
    const { onSave } = renderForm();

    const format = screen.getByRole("combobox", { name: "API format" });
    expect(format.textContent).toBe("OpenAI Chat Completions");
    await user.click(format);
    await user.click(
        await screen.findByRole("option", { name: "Google Generative AI" }),
    );
    expect(format.textContent).toBe("Google Generative AI");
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
        apiFormat: "google-generative-ai",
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
        vi.fn<(data: NewProvider) => Promise<void>>(() =>
            Promise.reject(
                rpcFailure(
                    {
                        invalid_fields: [
                            { field: "provider_identifier", rule: "required" },
                            { field: "provider_base_url", rule: "malformed" },
                            {
                                field: { model_id: { model_index: 0 } },
                                rule: "taken",
                            },
                        ],
                    },
                    "identifier blank",
                ),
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

it("clears the violations of a field as soon as it is edited", async () => {
    const user = userEvent.setup();
    renderForm(
        vi.fn<(data: NewProvider) => Promise<void>>(() =>
            Promise.reject(
                rpcFailure({
                    invalid_fields: [
                        { field: "provider_identifier", rule: "taken" },
                        { field: "provider_base_url", rule: "malformed" },
                    ],
                }),
            ),
        ),
    );
    await fill(user, { "Provider ID": "corp", "Base URL": "a.dev" });
    await save(user);
    await screen.findByText("Provider ID is already taken");

    await fill(user, { "Provider name": "Corp" });
    await user.type(screen.getByLabelText("API key"), "k");
    expect(screen.getByText("Provider ID is already taken")).toBeDefined();
    expect(screen.getByText("Base URL is not in a valid format")).toBeDefined();

    await fill(user, { "Provider ID": "2" });
    expect(screen.queryByText("Provider ID is already taken")).toBeNull();
    expect(screen.getByText("Base URL is not in a valid format")).toBeDefined();

    await fill(user, { "Base URL": "/v1" });
    expect(screen.queryByRole("alert")).toBeNull();
});

it("shows why the provider could not be created", async () => {
    const user = userEvent.setup();
    renderForm(
        vi.fn<(data: NewProvider) => Promise<void>>(() =>
            Promise.reject(rpcFailure("internal", "db: closed")),
        ),
    );

    await fill(user, { "Provider ID": "corp", "Base URL": "https://a.dev" });
    await save(user);

    const alert = await screen.findByRole("alert");
    expect(within(alert).getByText("Internal error")).toBeDefined();
    expect(
        within(alert).getByRole("button", { name: "Copy details" }),
    ).toBeDefined();
    expect(
        screen.getByRole("button", { name: "Save and create" }),
    ).toHaveProperty("disabled", false);
});

it("shows nothing when saving was canceled", async () => {
    const user = userEvent.setup();
    const onSave = vi.fn<(data: NewProvider) => Promise<void>>(() =>
        Promise.reject(new DOMException("canceled", "AbortError")),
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
