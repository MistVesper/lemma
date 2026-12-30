import { act, fireEvent, render, screen, within } from "@testing-library/react";
import type { BoundFunctions, queries } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { FieldViolation } from "@/gen/wire/FieldViolation";
import type { Model } from "@/gen/wire/Model";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { fieldFailure } from "@/store/save-queue";
import { rpcFailure } from "@/testing/engine";
import {
    wireCapabilities,
    wireModel,
    wireModelWithoutWindow,
} from "@/testing/wire";

import { ModelList } from "./ModelList";

const model = (id: string, enabled = true): Model =>
    wireModel({ id, name: id, enabled, contextWindow: 200_000 });

const engineModel = (id: string): Model =>
    wireModel({
        id,
        name: id,
        enabled: true,
        contextWindow: 1_000_000,
        capabilities: wireCapabilities({ tools: true }),
    });

const rejectingSave = (invalid_fields: FieldViolation[], detail = "") =>
    vi.fn<(models: Model[]) => Promise<void>>(() =>
        Promise.reject(rpcFailure({ invalid_fields }, detail)),
    );

interface ListOptions {
    initial?: Model[];
    onFetch?: () => Promise<string[] | null>;
    onNewModels?: (ids: string[]) => Promise<Model[] | null>;
    onChange?: (models: Model[]) => Promise<void>;
}

function Harness({
    initial,
    onFetch,
    onNewModels,
    onChange,
}: Required<ListOptions>) {
    const [models, setModels] = useState(initial);
    const [saveFailure, setSaveFailure] = useState<ClientFailure>();
    return (
        <ModelList
            apiFormat="openai-chat-completions"
            models={models}
            capabilityCatalog={[]}
            paramCatalog={[]}
            saveFailure={saveFailure}
            onNewModels={onNewModels}
            onChange={async (_key, change) => {
                const next = change(models);
                setSaveFailure(undefined);
                try {
                    await onChange(next);
                } catch (cause) {
                    setSaveFailure(fieldFailure(cause));
                    return false;
                }
                setModels(next);
                return true;
            }}
            onFetch={onFetch}
        />
    );
}

const renderList = ({
    initial = [],
    onFetch = vi.fn<() => Promise<string[]>>(() => Promise.resolve([])),
    onNewModels = vi.fn<(ids: string[]) => Promise<Model[]>>((ids) =>
        Promise.resolve(ids.map(engineModel)),
    ),
    onChange = vi.fn<(models: Model[]) => Promise<void>>(() =>
        Promise.resolve(),
    ),
}: ListOptions = {}) => {
    render(
        <Harness
            initial={initial}
            onFetch={onFetch}
            onNewModels={onNewModels}
            onChange={onChange}
        />,
    );
    return { onFetch, onNewModels, onChange };
};

const listed = () =>
    screen
        .queryAllByRole("switch", { name: /^Enable /u })
        .map((toggle) =>
            toggle.getAttribute("aria-label")?.replace(/^Enable /u, ""),
        );

const addButton = (index: 0 | 1) => {
    const button = screen.getAllByRole("button", { name: "Add model" })[index];
    if (button === undefined) {
        throw new TypeError("missing add button");
    }
    return button;
};

const fetchButton = () => screen.getByRole("button", { name: "Fetch models" });

const addField = () => screen.queryByPlaceholderText("gpt-5.4");

const typeNewModel = async (user: UserEvent, text: string) => {
    await user.click(screen.getByRole("button", { name: "Add model" }));
    await user.type(screen.getByPlaceholderText("gpt-5.4"), text);
};

const contextWindows = () =>
    screen
        .getAllByLabelText("Context window")
        .map((badge) => badge.textContent);

it("adds the model the engine builds for a typed ID and ignores blanks and duplicates", async () => {
    const user = userEvent.setup();
    const { onNewModels } = renderList({ initial: [model("gpt-4o")] });

    await typeNewModel(user, " o3 {Enter}");
    await vi.waitFor(() => {
        expect(listed()).toEqual(["gpt-4o", "o3"]);
    });
    expect(addField()).toBeNull();
    await typeNewModel(user, "gpt-4o");
    await user.click(addButton(1));
    await typeNewModel(user, "  {Enter}");

    expect(onNewModels).toHaveBeenCalledOnce();
    expect(onNewModels).toHaveBeenCalledWith(["o3"]);
    expect(listed()).toEqual(["gpt-4o", "o3"]);
    expect(
        screen
            .getByRole("switch", { name: "Enable o3" })
            .getAttribute("aria-checked"),
    ).toBe("true");
    expect(contextWindows()).toEqual(["200K", "1M"]);
    expect(screen.getByLabelText("Tool calling")).toBeDefined();
});

it("shows no context window for a model whose window is unknown", () => {
    renderList({
        initial: [model("gpt-4o"), wireModelWithoutWindow({ id: "o3" })],
    });

    expect(listed()).toEqual(["gpt-4o", "o3"]);
    expect(contextWindows()).toEqual(["200K"]);
});

it("keeps the add field open while an input method composes", async () => {
    const user = userEvent.setup();
    const { onNewModels } = renderList();

    await typeNewModel(user, "gpt");
    const field = screen.getByPlaceholderText("gpt-5.4");
    fireEvent.keyDown(field, { key: "Enter", isComposing: true });
    fireEvent.keyDown(field, { key: "Enter", keyCode: 229 });
    fireEvent.keyDown(field, { key: "Escape", isComposing: true });

    expect(onNewModels).not.toHaveBeenCalled();
    expect(listed()).toEqual([]);
    expect(addField()).not.toBeNull();
});

it("closes the add field with Escape, cancel, or the toggle", async () => {
    const user = userEvent.setup();
    renderList();

    expect(screen.getByText("No models yet")).toBeDefined();
    await typeNewModel(user, "x{Escape}");
    expect(addField()).toBeNull();
    await typeNewModel(user, "x");
    expect(addButton(1)).toHaveProperty("disabled", false);
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(addField()).toBeNull();
    await typeNewModel(user, "x");
    await user.click(addButton(0));

    expect(addField()).toBeNull();
    expect(screen.getByText("No models yet")).toBeDefined();
});

const confirmation = async () =>
    within(
        await screen.findByRole("alertdialog", { name: "Remove gpt-4o-mini?" }),
    );

it("removes a listed model once the removal is confirmed", async () => {
    const user = userEvent.setup();
    const { onChange } = renderList({
        initial: [model("gpt-4o"), model("gpt-4o-mini"), model("o3")],
    });

    const removeButtons = screen.getAllByRole("button", {
        name: "Remove model",
    });
    await user.click(removeButtons[1]!);
    await user.click(
        (await confirmation()).getByRole("button", { name: "Cancel" }),
    );
    await vi.waitFor(() => {
        expect(listed()).toEqual(["gpt-4o", "gpt-4o-mini", "o3"]);
    });
    expect(onChange).not.toHaveBeenCalled();

    await user.click(removeButtons[1]!);
    await user.click(
        (await confirmation()).getByRole("button", { name: "Remove model" }),
    );

    await vi.waitFor(() => {
        expect(listed()).toEqual(["gpt-4o", "o3"]);
    });
});

it("changes enabled for only the selected model", async () => {
    const user = userEvent.setup();
    renderList({ initial: [model("gpt-4o"), model("o3", false)] });

    const gpt = screen.getByRole("switch", { name: "Enable gpt-4o" });
    const o3 = screen.getByRole("switch", { name: "Enable o3" });
    await user.click(gpt);
    await vi.waitFor(() => {
        expect(gpt.getAttribute("aria-checked")).toBe("false");
    });
    expect(o3.getAttribute("aria-checked")).toBe("false");
    await user.click(o3);
    await vi.waitFor(() => {
        expect(o3.getAttribute("aria-checked")).toBe("true");
    });
    expect(gpt.getAttribute("aria-checked")).toBe("false");
});

it("shows each model's name, id, capabilities, and context window", () => {
    renderList({
        initial: [
            wireModel({
                ...model("claude-opus-5"),
                name: "Claude Opus 5",
                vendor: "anthropic",
                contextWindow: 200_000,
                capabilities: wireCapabilities({
                    tools: true,
                    image_input: true,
                }),
            }),
        ],
    });

    expect(screen.getByText("Claude Opus 5")).toBeDefined();
    expect(screen.getByText("claude-opus-5")).toBeDefined();
    expect(screen.getByLabelText("Context window").textContent).toBe("200K");
    expect(screen.getByLabelText("Image input")).toBeDefined();
    expect(screen.getByLabelText("Tool calling")).toBeDefined();
    expect(screen.queryByLabelText("Reasoning")).toBeNull();
});

it("filters listed models by id or name", async () => {
    const user = userEvent.setup();
    renderList({
        initial: [
            model("gpt-4o"),
            wireModel({ ...model("cx-9"), name: "Claude Opus 5" }),
            model("o3"),
        ],
    });
    const search = screen.getByPlaceholderText("Search models…");

    await user.type(search, "OPUS");
    expect(listed()).toEqual(["cx-9"]);
    await user.clear(search);
    await user.type(search, " 4o ");
    expect(listed()).toEqual(["gpt-4o"]);
    await user.type(search, "x");

    expect(listed()).toEqual([]);
    expect(screen.getByText("No matching models")).toBeDefined();
});

it("edits a model from its row and keeps the list on cancel", async () => {
    const user = userEvent.setup();
    renderList({ initial: [model("gpt-4o"), model("o3")] });

    await user.click(screen.getAllByRole("button", { name: "Edit model" })[0]!);
    const dialog = await screen.findByRole("dialog", { name: "Edit model" });
    await user.type(within(dialog).getByLabelText("Display name"), " Omni");
    await user.click(within(dialog).getByRole("button", { name: "Save" }));

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(await screen.findByText("gpt-4o Omni")).toBeDefined();
    await user.click(screen.getAllByRole("button", { name: "Edit model" })[1]!);
    await user.click(
        within(await screen.findByRole("dialog")).getByRole("button", {
            name: "Cancel",
        }),
    );
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(listed()).toEqual(["gpt-4o", "o3"]);
});

it("shows why the model list could not be fetched", async () => {
    const user = userEvent.setup();
    renderList({
        onFetch: vi.fn<() => Promise<string[]>>(() =>
            Promise.reject(new RpcError(ENGINE_DISCONNECTED)),
        ),
    });

    await user.click(screen.getByRole("button", { name: "Fetch models" }));

    expect(
        await screen.findByText("Connection failed. Try again."),
    ).toBeDefined();
});

it("shows nothing when fetching the model list was canceled", async () => {
    const user = userEvent.setup();
    const onFetch = vi.fn<() => Promise<string[]>>(() =>
        Promise.reject(new DOMException("canceled", "AbortError")),
    );
    renderList({ onFetch });

    await user.click(screen.getByRole("button", { name: "Fetch models" }));

    await vi.waitFor(() => {
        expect(onFetch).toHaveBeenCalled();
    });
    const tick = Promise.withResolvers<number>();
    setTimeout(() => tick.resolve(0), 0);
    await tick.promise;

    expect(screen.queryByRole("alert")).toBeNull();
});

it("fetches once at a time", async () => {
    const user = userEvent.setup();
    const pending = Promise.withResolvers<string[]>();
    const { onFetch } = renderList({
        initial: [model("gpt-4o")],
        onFetch: vi.fn<() => Promise<string[]>>(() => pending.promise),
    });

    await user.click(screen.getByRole("button", { name: "Fetch models" }));
    await user.click(screen.getByRole("button", { name: "Fetch models" }));
    pending.resolve(["gpt-4o", "gpt-4.1", "o3", "o4-mini"]);
    const dialog = await screen.findByRole("dialog", { name: "Add models" });

    expect(onFetch).toHaveBeenCalledOnce();
    expect(
        within(dialog)
            .getAllByRole("checkbox")
            .map((box) => box.closest("label")?.textContent),
    ).toEqual(["Select all", "gpt-4oAdded", "gpt-4.1", "o3", "o4-mini"]);
});

it("adds the models the engine builds for the picked upstream IDs", async () => {
    const user = userEvent.setup();
    const created = Promise.withResolvers<Model[]>();
    const { onNewModels } = renderList({
        initial: [model("gpt-4o")],
        onFetch: vi.fn<() => Promise<string[]>>(() =>
            Promise.resolve(["gpt-4o", "o3", "o4-mini"]),
        ),
        onNewModels: vi.fn<(ids: string[]) => Promise<Model[]>>(
            () => created.promise,
        ),
    });
    await user.click(screen.getByRole("button", { name: "Fetch models" }));
    const dialog = await screen.findByRole("dialog", { name: "Add models" });

    await user.click(within(dialog).getByRole("checkbox", { name: "o3" }));
    await user.click(
        within(dialog).getByRole("button", { name: "Add 1 model" }),
    );

    expect(onNewModels).toHaveBeenCalledWith(["o3"]);
    expect(
        within(dialog)
            .getByRole("button", { name: "Add 1 model" })
            .getAttribute("aria-disabled"),
    ).toBe("true");
    expect(within(dialog).getByRole("status").textContent).toBe(
        "Loading model details…",
    );

    created.resolve([engineModel("o3")]);

    await vi.waitFor(() => {
        expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(listed()).toEqual(["gpt-4o", "o3"]);
    expect(contextWindows()).toEqual(["200K", "1M"]);
});

it("disables the add controls while the engine builds the models", async () => {
    const user = userEvent.setup();
    const created = Promise.withResolvers<Model[]>();
    const { onNewModels } = renderList({
        initial: [model("gpt-4o")],
        onNewModels: vi.fn<(ids: string[]) => Promise<Model[]>>(
            () => created.promise,
        ),
    });

    await typeNewModel(user, "o3");
    await user.click(addButton(1));
    await user.type(screen.getByPlaceholderText("gpt-5.4"), "{Enter}");

    expect(onNewModels).toHaveBeenCalledOnce();
    expect(onNewModels).toHaveBeenCalledWith(["o3"]);
    expect(addButton(0)).toHaveProperty("disabled", true);
    expect(addButton(1).getAttribute("aria-disabled")).toBe("true");
    expect(listed()).toEqual(["gpt-4o"]);
    expect(screen.getByRole("status").textContent).toBe(
        "Loading model details…",
    );

    created.resolve([engineModel("o3")]);

    await vi.waitFor(() => {
        expect(listed()).toEqual(["gpt-4o", "o3"]);
    });
    expect(addField()).toBeNull();
});

it("locks the row controls while the engine builds the models", async () => {
    const user = userEvent.setup();
    const created = Promise.withResolvers<Model[]>();
    renderList({
        initial: [model("gpt-4o")],
        onNewModels: vi.fn<(ids: string[]) => Promise<Model[]>>(
            () => created.promise,
        ),
    });

    await typeNewModel(user, "o3");
    await user.click(addButton(1));

    expect(
        screen
            .getByRole("switch", { name: "Enable gpt-4o" })
            .getAttribute("aria-disabled"),
    ).toBe("true");
    expect(screen.getByRole("button", { name: "Edit model" })).toHaveProperty(
        "disabled",
        true,
    );
    expect(screen.getByRole("button", { name: "Remove model" })).toHaveProperty(
        "disabled",
        true,
    );

    created.resolve([engineModel("o3")]);

    await vi.waitFor(() => {
        expect(listed()).toEqual(["gpt-4o", "o3"]);
    });
    const row = screen.getByRole("group", { name: "gpt-4o" });
    expect(
        within(row)
            .getByRole("switch", { name: "Enable gpt-4o" })
            .getAttribute("aria-disabled"),
    ).not.toBe("true");
    expect(
        within(row).getByRole("button", { name: "Edit model" }),
    ).toHaveProperty("disabled", false);
    expect(
        within(row).getByRole("button", { name: "Remove model" }),
    ).toHaveProperty("disabled", false);
});

it("does not resubmit an id a pending add lists while the picker is open", async () => {
    const user = userEvent.setup();
    const created = Promise.withResolvers<Model[]>();
    const onNewModels = vi
        .fn<(ids: string[]) => Promise<Model[]>>()
        .mockImplementationOnce(() => created.promise)
        .mockImplementation((ids) => Promise.resolve(ids.map(engineModel)));
    renderList({
        initial: [model("gpt-4o")],
        onFetch: vi.fn<() => Promise<string[]>>(() =>
            Promise.resolve(["o3", "o4"]),
        ),
        onNewModels,
    });

    await typeNewModel(user, "o3");
    await user.click(addButton(1));
    await user.click(screen.getByRole("button", { name: "Fetch models" }));
    const dialog = await screen.findByRole("dialog", { name: "Add models" });
    await user.click(within(dialog).getByRole("checkbox", { name: "o3" }));

    created.resolve([engineModel("o3")]);

    await vi.waitFor(() => {
        expect(within(dialog).getByText("Added")).toBeDefined();
    });
    expect(
        within(dialog).getByRole("button", { name: "Add 0 models" }),
    ).toHaveProperty("disabled", true);
    expect(onNewModels).toHaveBeenCalledOnce();

    await user.click(within(dialog).getByRole("checkbox", { name: "o4" }));
    await user.click(
        within(dialog).getByRole("button", { name: "Add 1 model" }),
    );

    await vi.waitFor(() => {
        expect(onNewModels).toHaveBeenLastCalledWith(["o4"]);
    });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(listed()).toEqual(["gpt-4o", "o3", "o4"]);
});

it("shows why new models could not be built and keeps the draft", async () => {
    const user = userEvent.setup();
    const { onNewModels } = renderList({
        initial: [model("gpt-4o")],
        onNewModels: vi.fn<(ids: string[]) => Promise<Model[]>>(() =>
            Promise.reject(rpcFailure("internal", "models.dev is unreachable")),
        ),
    });

    await typeNewModel(user, "o3{Enter}");

    expect(await screen.findByText("Internal error")).toBeDefined();
    expect(screen.getByRole("button", { name: "Copy details" })).toBeDefined();
    expect(onNewModels).toHaveBeenCalledWith(["o3"]);
    expect(listed()).toEqual(["gpt-4o"]);
    expect(addField()).not.toBeNull();
});

it("shows the violations a failed save names under their row", async () => {
    const user = userEvent.setup();
    renderList({
        initial: [
            model("gpt-4o"),
            wireModel({ ...model("o3"), contextWindow: 5_000_000_000 }),
        ],
        onChange: rejectingSave(
            [
                {
                    field: { model_context_window: { model_index: 1 } },
                    rule: "out_of_range",
                },
                { field: { model_id: { model_index: 1 } }, rule: "taken" },
            ],
            "context window out of range",
        ),
    });

    await user.click(screen.getByRole("switch", { name: "Enable gpt-4o" }));

    const row = screen.getByRole("group", { name: "o3" });
    const alert = await within(row).findByRole("alert");
    expect(alert.textContent).toContain("Context window is out of range");
    expect(alert.textContent).toContain("Model ID is already taken");
    expect(
        within(row).getByRole("button", { name: "Copy details" }),
    ).toBeDefined();
    expect(
        within(screen.getByRole("group", { name: "gpt-4o" })).queryByRole(
            "alert",
        ),
    ).toBeNull();
});

it("shows a violation of a row the list no longer has beside the list", async () => {
    const user = userEvent.setup();
    renderList({
        initial: [model("gpt-4o")],
        onChange: rejectingSave([
            {
                field: { model_context_window: { model_index: 1 } },
                rule: "required",
            },
            { field: "provider_base_url", rule: "malformed" },
        ]),
    });

    await user.click(screen.getByRole("switch", { name: "Enable gpt-4o" }));

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Context window is required");
    expect(alert.textContent).toContain("Base URL is not in a valid format");
    expect(
        within(screen.getByRole("group", { name: "gpt-4o" })).queryByRole(
            "alert",
        ),
    ).toBeNull();
});

it("shows a violation of a row the search filters out beside the list", async () => {
    const user = userEvent.setup();
    renderList({
        initial: [model("gpt-4o"), model("o3")],
        onChange: rejectingSave([
            {
                field: { model_context_window: { model_index: 1 } },
                rule: "required",
            },
        ]),
    });

    await user.click(screen.getByRole("switch", { name: "Enable gpt-4o" }));
    expect(
        await within(screen.getByRole("group", { name: "o3" })).findByRole(
            "alert",
        ),
    ).toBeDefined();

    await user.type(screen.getByPlaceholderText("Search models…"), "4o");

    expect(screen.getByText("Context window is required")).toBeDefined();
    expect(screen.queryByRole("group", { name: "o3" })).toBeNull();
    expect(
        within(screen.getByRole("group", { name: "gpt-4o" })).queryByRole(
            "alert",
        ),
    ).toBeNull();
});

it("saves nothing when the engine returns only models the list already has", async () => {
    const user = userEvent.setup();
    const { onChange } = renderList({
        initial: [model("gpt-4o")],
        onNewModels: vi.fn<(ids: string[]) => Promise<Model[]>>(() =>
            Promise.resolve([engineModel("gpt-4o")]),
        ),
    });

    await typeNewModel(user, "o3{Enter}");

    await vi.waitFor(() => {
        expect(addField()).toBeNull();
    });
    expect(onChange).not.toHaveBeenCalled();
    expect(listed()).toEqual(["gpt-4o"]);
});

it("gives the copy action to the first row a failure names", async () => {
    const user = userEvent.setup();
    renderList({
        initial: [model("gpt-4o"), model("o3")],
        onChange: rejectingSave(
            [
                {
                    field: { model_context_window: { model_index: 0 } },
                    rule: "required",
                },
                { field: { model_id: { model_index: 1 } }, rule: "taken" },
            ],
            "context window must be positive",
        ),
    });

    await user.click(screen.getByRole("switch", { name: "Enable gpt-4o" }));

    const first = await within(
        screen.getByRole("group", { name: "gpt-4o" }),
    ).findByRole("alert");
    expect(first.textContent).toContain("Context window is required");
    expect(
        within(screen.getByRole("group", { name: "o3" })).getByRole("alert")
            .textContent,
    ).toContain("Model ID is already taken");
    expect(
        screen.getAllByRole("button", { name: "Copy details" }),
    ).toHaveLength(1);
    expect(
        within(screen.getByRole("group", { name: "gpt-4o" })).getByRole(
            "button",
            { name: "Copy details" },
        ),
    ).toBeDefined();
});

it("keeps one copy action when a row and the list both show lines", async () => {
    const user = userEvent.setup();
    renderList({
        initial: [model("gpt-4o")],
        onChange: rejectingSave(
            [
                {
                    field: { model_context_window: { model_index: 0 } },
                    rule: "required",
                },
                { field: "provider_base_url", rule: "malformed" },
            ],
            "context window must be positive",
        ),
    });

    await user.click(screen.getByRole("switch", { name: "Enable gpt-4o" }));

    const row = screen.getByRole("group", { name: "gpt-4o" });
    expect((await within(row).findByRole("alert")).textContent).toContain(
        "Context window is required",
    );
    expect(
        screen
            .getAllByRole("alert")
            .some((alert) =>
                alert.textContent?.includes(
                    "Base URL is not in a valid format",
                ),
            ),
    ).toBe(true);
    expect(
        screen.getAllByRole("button", { name: "Copy details" }),
    ).toHaveLength(1);
    expect(
        within(row).getByRole("button", { name: "Copy details" }),
    ).toBeDefined();
});

it("selects all matching upstream models and can deselect them", async () => {
    const user = userEvent.setup();
    renderList({
        initial: [model("gpt-4o")],
        onFetch: vi.fn<() => Promise<string[]>>(() =>
            Promise.resolve(["gpt-4o", "o3", "o3-mini", "o4-mini"]),
        ),
    });
    await user.click(screen.getByRole("button", { name: "Fetch models" }));
    const dialog = await screen.findByRole("dialog");
    const selectAll = within(dialog).getByRole("checkbox", {
        name: "Select all",
    });

    await user.type(
        within(dialog).getByPlaceholderText("Search models…"),
        "o3",
    );
    await user.click(selectAll);
    expect(
        within(dialog).getByRole("button", { name: "Add 2 models" }),
    ).toBeDefined();
    await user.click(within(dialog).getByRole("checkbox", { name: "o3-mini" }));
    expect(selectAll.getAttribute("aria-checked")).toBe("mixed");
    await user.click(within(dialog).getByRole("checkbox", { name: "o3-mini" }));
    await user.click(selectAll);
    expect(
        within(dialog).getByRole("button", { name: "Add 0 models" }),
    ).toHaveProperty("disabled", true);

    await user.type(within(dialog).getByPlaceholderText("Search models…"), "x");
    expect(within(dialog).getByText("No matching models")).toBeDefined();
    expect(selectAll.getAttribute("aria-disabled")).toBe("true");
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(listed()).toEqual(["gpt-4o"]);
});

it("opens no picker when the edits a fetch depends on were refused", async () => {
    const user = userEvent.setup();
    renderList({ onFetch: () => Promise.resolve(null) });

    await user.click(screen.getByRole("button", { name: "Fetch models" }));

    await vi.waitFor(() => {
        expect(fetchButton().getAttribute("aria-busy")).toBeNull();
    });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
});

it("moves focus into the model ID input as the add field opens", async () => {
    const user = userEvent.setup();
    renderList({ initial: [model("gpt-4o")] });

    await user.click(screen.getByRole("button", { name: "Add model" }));

    expect(document.activeElement).toBe(addField());
    expect(screen.queryByRole("status")).toBeNull();
});

it("keeps the row actions visible without hovering the row", () => {
    renderList({ initial: [model("gpt-4o")] });

    for (const name of ["Edit model", "Remove model"]) {
        expect(screen.getByRole("button", { name }).className).not.toContain(
            "opacity-0",
        );
    }
});

/** Fetches "o3" and "o4", picks "o3", and submits it. */
const submitPick = async (user: UserEvent) => {
    await user.click(fetchButton());
    const dialog = within(
        await screen.findByRole("dialog", { name: "Add models" }),
    );
    await user.click(dialog.getByRole("checkbox", { name: "o3" }));
    await user.click(dialog.getByRole("button", { name: "Add 1 model" }));
    return dialog;
};

const fetchPair = () => Promise.resolve(["o3", "o4"]);

/** Submits the picks of `dialog` again and waits until they are listed. */
const retryPick = async (
    user: UserEvent,
    dialog: BoundFunctions<typeof queries>,
) => {
    expect(
        dialog
            .getByRole("checkbox", { name: "o3" })
            .getAttribute("aria-checked"),
    ).toBe("true");
    await user.click(dialog.getByRole("button", { name: "Add 1 model" }));
    await vi.waitFor(() => {
        expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(listed()).toEqual(["o3"]);
};

it("keeps the picks and shows why their models could not be built", async () => {
    const user = userEvent.setup();
    renderList({
        onFetch: fetchPair,
        onNewModels: vi
            .fn<(ids: string[]) => Promise<Model[]>>()
            .mockRejectedValueOnce(rpcFailure("internal", "db: closed"))
            .mockResolvedValue([engineModel("o3")]),
    });

    const dialog = await submitPick(user);

    expect((await dialog.findByRole("alert")).textContent).toContain(
        "Internal error",
    );
    await retryPick(user, dialog);
});

it("keeps the picks and shows why the list could not be saved", async () => {
    const user = userEvent.setup();
    renderList({
        onFetch: fetchPair,
        onChange: vi
            .fn<(models: Model[]) => Promise<void>>()
            .mockRejectedValueOnce(
                rpcFailure({
                    invalid_fields: [
                        {
                            field: { model_context_window: { model_index: 0 } },
                            rule: "out_of_range",
                        },
                    ],
                }),
            )
            .mockResolvedValue(),
    });

    const dialog = await submitPick(user);

    expect((await dialog.findByRole("alert")).textContent).toContain(
        "Context window is out of range",
    );
    await retryPick(user, dialog);
});

it("keeps the picks when an edit they depend on was refused", async () => {
    const user = userEvent.setup();
    renderList({
        onFetch: fetchPair,
        onNewModels: vi
            .fn<(ids: string[]) => Promise<Model[] | null>>()
            .mockResolvedValueOnce(null)
            .mockResolvedValue([engineModel("o3")]),
    });

    const dialog = await submitPick(user);

    expect((await dialog.findByRole("alert")).textContent).toBe("Save failed");
    await retryPick(user, dialog);
});

it("starts without picks each time the upstream list is fetched", async () => {
    const user = userEvent.setup();
    renderList({
        onFetch: fetchPair,
        onNewModels: () => Promise.reject(rpcFailure("internal")),
    });
    const dialog = await submitPick(user);
    await dialog.findByRole("alert");
    await user.click(dialog.getByRole("button", { name: "Cancel" }));
    await vi.waitFor(() => {
        expect(screen.queryByRole("dialog")).toBeNull();
    });

    await user.click(fetchButton());

    const reopened = within(
        await screen.findByRole("dialog", { name: "Add models" }),
    );
    expect(reopened.queryByRole("alert")).toBeNull();
    expect(
        reopened.getByRole("button", { name: "Add 0 models" }),
    ).toBeDefined();
});

it("keeps the failures of a fetch and of a typed model apart", async () => {
    const user = userEvent.setup();
    const onFetch = vi
        .fn<() => Promise<string[]>>()
        .mockRejectedValue(new RpcError(ENGINE_DISCONNECTED));
    renderList({
        onFetch,
        onNewModels: () => Promise.reject(rpcFailure("internal")),
    });
    const fetchFailure = "Connection failed. Try again.";

    await user.click(fetchButton());
    await screen.findByText(fetchFailure);
    await typeNewModel(user, "o3{Enter}");
    expect(await screen.findByText("Internal error")).toBeDefined();
    expect(screen.getByText(fetchFailure)).toBeDefined();

    await user.click(fetchButton());
    await vi.waitFor(() => {
        expect(onFetch).toHaveBeenCalledTimes(2);
    });
    expect(screen.getByText("Internal error")).toBeDefined();
    expect(await screen.findByText(fetchFailure)).toBeDefined();

    await user.type(screen.getByPlaceholderText("gpt-5.4"), "x");
    expect(screen.queryByText("Internal error")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(addField()).toBeNull();
    expect(screen.getByText(fetchFailure)).toBeDefined();
});

it("leaves a reopened add field alone when a canceled addition fails", async () => {
    const user = userEvent.setup();
    const created = Promise.withResolvers<Model[]>();
    renderList({ onNewModels: () => created.promise });
    await typeNewModel(user, "o3{Enter}");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    await typeNewModel(user, "o4");

    await act(async () => {
        created.reject(rpcFailure("internal"));
        await created.promise.catch(() => {});
    });

    expect(addField()).toHaveProperty("value", "o4");
    expect(screen.queryByText("Internal error")).toBeNull();
});

it("drops the unsaved edits of a model once its editor closes", async () => {
    const user = userEvent.setup();
    renderList({ initial: [model("gpt-4o")] });
    const openEditor = async () => {
        await user.click(screen.getByRole("button", { name: "Edit model" }));
        return within(await screen.findByRole("dialog"));
    };

    const first = await openEditor();
    await user.type(first.getByLabelText("Display name"), " Omni");
    await user.click(first.getByRole("button", { name: "Cancel" }));
    const second = await openEditor();

    expect(second.getByLabelText("Display name")).toHaveProperty(
        "value",
        "gpt-4o",
    );
});
