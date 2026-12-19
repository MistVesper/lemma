import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import {
    FailureSchema,
    FieldViolation_Field,
    FieldViolation_Rule,
    Internal_Reason,
    InvalidArgument_Reason,
} from "@/gen/lemma/v1/errors_pb";
import {
    ApiFormat,
    ModelCapabilitiesSchema,
    ModelSchema,
} from "@/gen/lemma/v1/provider_pb";

import type { Model } from "../store";
import { ModelList } from "./ModelList";

const model = (id: string, enabled = true): Model =>
    create(ModelSchema, { id, name: id, enabled, contextWindow: 200_000 });

const engineModel = (id: string): Model =>
    create(ModelSchema, {
        id,
        name: id,
        enabled: true,
        contextWindow: 1_000_000,
        capabilities: create(ModelCapabilitiesSchema, { tools: true }),
    });

const rejectingSave = (
    fields: readonly {
        field: FieldViolation_Field;
        rule: FieldViolation_Rule;
        modelIndex?: number;
    }[],
    detail = "",
) =>
    vi.fn<(models: Model[]) => Promise<void>>(() =>
        Promise.reject(
            new ConnectError("invalid", Code.InvalidArgument, undefined, [
                {
                    desc: FailureSchema,
                    value: {
                        kind: {
                            case: "invalidArgument",
                            value: {
                                reason: InvalidArgument_Reason.FIELD,
                                fields: [...fields],
                            },
                        },
                        detail,
                    },
                },
            ]),
        ),
    );

interface ListOptions {
    initial?: Model[];
    fetchDisabled?: boolean;
    onFetch?: () => Promise<string[]>;
    onNewModels?: (ids: string[]) => Promise<Model[]>;
    onChange?: (models: Model[]) => Promise<void>;
}

function Harness({
    initial,
    fetchDisabled,
    onFetch,
    onNewModels,
    onChange,
}: Required<ListOptions>) {
    const [models, setModels] = useState(initial);
    return (
        <ModelList
            apiFormat={ApiFormat.OPENAI}
            models={models}
            capabilityCatalog={[]}
            paramCatalog={[]}
            onNewModels={onNewModels}
            fetchDisabled={fetchDisabled}
            onChange={async (next) => {
                await onChange(next);
                setModels(next);
            }}
            onFetch={onFetch}
        />
    );
}

const renderList = ({
    initial = [],
    fetchDisabled = false,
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
            fetchDisabled={fetchDisabled}
            onFetch={onFetch}
            onNewModels={onNewModels}
            onChange={onChange}
        />,
    );
    return { onFetch, onNewModels, onChange };
};

const listed = () =>
    screen
        .queryAllByRole("switch", { name: /Enable model$/u })
        .map((toggle) =>
            toggle.getAttribute("aria-label")?.replace(/ Enable model$/u, ""),
        );

const addButton = (index: 0 | 1) => {
    const button = screen.getAllByRole("button", { name: "Add model" })[index];
    if (button === undefined) {
        throw new TypeError("missing add button");
    }
    return button;
};

const addField = () => screen.queryByPlaceholderText("e.g. gpt-4o");

const typeNewModel = async (user: UserEvent, text: string) => {
    await user.click(screen.getByRole("button", { name: "Add model" }));
    await user.type(screen.getByPlaceholderText("e.g. gpt-4o"), text);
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
            .getByRole("switch", { name: "o3 Enable model" })
            .getAttribute("aria-checked"),
    ).toBe("true");
    expect(contextWindows()).toEqual(["200K", "1M"]);
    expect(screen.getByLabelText("Tool calling")).toBeDefined();
});

it("keeps the add field open while an input method composes", async () => {
    const user = userEvent.setup();
    const { onNewModels } = renderList();

    await typeNewModel(user, "gpt");
    const field = screen.getByPlaceholderText("e.g. gpt-4o");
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

    expect(
        screen.getByText("No models yet. Fetch the list or add one manually."),
    ).toBeDefined();
    await typeNewModel(user, "x{Escape}");
    expect(addField()).toBeNull();
    await typeNewModel(user, "x");
    expect(addButton(1)).toHaveProperty("disabled", false);
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(addField()).toBeNull();
    await typeNewModel(user, "x");
    await user.click(addButton(0));

    expect(addField()).toBeNull();
    expect(
        screen.getByText("No models yet. Fetch the list or add one manually."),
    ).toBeDefined();
});

it("removes listed models", async () => {
    const user = userEvent.setup();
    renderList({
        initial: [model("gpt-4o"), model("gpt-4o-mini"), model("o3")],
    });

    const removeButtons = screen.getAllByRole("button", {
        name: "Remove model",
    });
    await user.click(removeButtons[1]!);

    await vi.waitFor(() => {
        expect(listed()).toEqual(["gpt-4o", "o3"]);
    });
});

it("changes enabled for only the selected model", async () => {
    const user = userEvent.setup();
    renderList({ initial: [model("gpt-4o"), model("o3", false)] });

    const gpt = screen.getByRole("switch", { name: "gpt-4o Enable model" });
    const o3 = screen.getByRole("switch", { name: "o3 Enable model" });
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
            create(ModelSchema, {
                ...model("claude-opus-5"),
                name: "Claude Opus 5",
                vendor: "anthropic",
                contextWindow: 200_000,
                capabilities: create(ModelCapabilitiesSchema, {
                    tools: true,
                    imageInput: true,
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
            create(ModelSchema, { ...model("cx-9"), name: "Claude Opus 5" }),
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
    expect(
        screen.getByText("No models match the current filter."),
    ).toBeDefined();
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
            Promise.reject(new ConnectError("down", Code.Unavailable)),
        ),
    });

    await user.click(screen.getByRole("button", { name: "Fetch model list" }));

    expect(
        await screen.findByText("Connection failed, try again"),
    ).toBeDefined();
});

it("shows nothing when fetching the model list was canceled", async () => {
    const user = userEvent.setup();
    const onFetch = vi.fn<() => Promise<string[]>>(() =>
        Promise.reject(new ConnectError("canceled", Code.Canceled)),
    );
    renderList({ onFetch });

    await user.click(screen.getByRole("button", { name: "Fetch model list" }));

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

    await user.click(screen.getByRole("button", { name: "Fetch model list" }));
    await user.click(screen.getByRole("button", { name: "Fetch model list" }));
    pending.resolve(["gpt-4o", "gpt-4.1", "o3", "o4-mini"]);
    const dialog = await screen.findByRole("dialog", { name: "Pick models" });

    expect(onFetch).toHaveBeenCalledOnce();
    expect(
        within(dialog).getByText(
            "The provider returned 4 models. Pick the ones to add to the list.",
        ),
    ).toBeDefined();
    expect(within(dialog).getByText("Added")).toBeDefined();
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
    await user.click(screen.getByRole("button", { name: "Fetch model list" }));
    const dialog = await screen.findByRole("dialog", { name: "Pick models" });

    await user.click(within(dialog).getByRole("checkbox", { name: "o3" }));
    await user.click(
        within(dialog).getByRole("button", { name: "Add 1 model" }),
    );

    expect(onNewModels).toHaveBeenCalledWith(["o3"]);
    expect(
        within(dialog).getByRole("button", { name: "Add 1 model" }),
    ).toHaveProperty("disabled", true);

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
    await user.type(screen.getByPlaceholderText("e.g. gpt-4o"), "{Enter}");

    expect(onNewModels).toHaveBeenCalledOnce();
    expect(onNewModels).toHaveBeenCalledWith(["o3"]);
    expect(addButton(0)).toHaveProperty("disabled", true);
    expect(addButton(1)).toHaveProperty("disabled", true);
    expect(listed()).toEqual(["gpt-4o"]);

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
            .getByRole("switch", { name: "gpt-4o Enable model" })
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
            .getByRole("switch", { name: "gpt-4o Enable model" })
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
    await user.click(screen.getByRole("button", { name: "Fetch model list" }));
    const dialog = await screen.findByRole("dialog", { name: "Pick models" });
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
            Promise.reject(
                new ConnectError("boom", Code.Internal, undefined, [
                    {
                        desc: FailureSchema,
                        value: {
                            kind: {
                                case: "internal",
                                value: { reason: Internal_Reason.GENERAL },
                            },
                            detail: "models.dev is unreachable",
                        },
                    },
                ]),
            ),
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
            create(ModelSchema, { ...model("o3"), contextWindow: 0 }),
        ],
        onChange: rejectingSave(
            [
                {
                    field: FieldViolation_Field.MODEL_CONTEXT_WINDOW,
                    rule: FieldViolation_Rule.REQUIRED,
                    modelIndex: 1,
                },
                {
                    field: FieldViolation_Field.MODEL_ID,
                    rule: FieldViolation_Rule.TAKEN,
                    modelIndex: 1,
                },
            ],
            "context window must be positive",
        ),
    });

    expect(contextWindows()).toEqual(["200K"]);
    await user.click(
        screen.getByRole("switch", { name: "gpt-4o Enable model" }),
    );

    const row = screen.getByRole("group", { name: "o3" });
    const alert = await within(row).findByRole("alert");
    expect(alert.textContent).toContain("Context window is required");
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
                field: FieldViolation_Field.MODEL_CONTEXT_WINDOW,
                rule: FieldViolation_Rule.REQUIRED,
                modelIndex: 1,
            },
            {
                field: FieldViolation_Field.PROVIDER_BASE_URL,
                rule: FieldViolation_Rule.MALFORMED,
            },
        ]),
    });

    await user.click(
        screen.getByRole("switch", { name: "gpt-4o Enable model" }),
    );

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
                field: FieldViolation_Field.MODEL_CONTEXT_WINDOW,
                rule: FieldViolation_Rule.REQUIRED,
                modelIndex: 1,
            },
        ]),
    });

    await user.click(
        screen.getByRole("switch", { name: "gpt-4o Enable model" }),
    );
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

it("drops a stale save failure when the list is replaced", async () => {
    const user = userEvent.setup();
    const props = {
        apiFormat: ApiFormat.OPENAI,
        capabilityCatalog: [],
        paramCatalog: [],
        onNewModels: vi.fn<(ids: string[]) => Promise<Model[]>>(() =>
            Promise.resolve([]),
        ),
        fetchDisabled: false,
        onChange: rejectingSave([
            {
                field: FieldViolation_Field.MODEL_CONTEXT_WINDOW,
                rule: FieldViolation_Rule.REQUIRED,
                modelIndex: 0,
            },
        ]),
        onFetch: vi.fn<() => Promise<string[]>>(() => Promise.resolve([])),
    };
    const { rerender } = render(
        <ModelList
            {...props}
            models={[model("gpt-4o")]}
        />,
    );

    await user.click(
        screen.getByRole("switch", { name: "gpt-4o Enable model" }),
    );
    expect(
        await within(screen.getByRole("group", { name: "gpt-4o" })).findByRole(
            "alert",
        ),
    ).toBeDefined();

    rerender(
        <ModelList
            {...props}
            models={[model("o3")]}
        />,
    );

    expect(screen.queryByRole("alert")).toBeNull();
});

it("keeps a failure when an update replaces the list with the same models", async () => {
    const user = userEvent.setup();
    const props = {
        apiFormat: ApiFormat.OPENAI,
        capabilityCatalog: [],
        paramCatalog: [],
        onNewModels: vi.fn<(ids: string[]) => Promise<Model[]>>(() =>
            Promise.resolve([]),
        ),
        fetchDisabled: false,
        onChange: rejectingSave([
            {
                field: FieldViolation_Field.MODEL_CONTEXT_WINDOW,
                rule: FieldViolation_Rule.REQUIRED,
                modelIndex: 0,
            },
        ]),
        onFetch: vi.fn<() => Promise<string[]>>(() => Promise.resolve([])),
    };
    const { rerender } = render(
        <ModelList
            {...props}
            models={[model("gpt-4o")]}
        />,
    );

    await user.click(
        screen.getByRole("switch", { name: "gpt-4o Enable model" }),
    );
    expect(
        await within(screen.getByRole("group", { name: "gpt-4o" })).findByRole(
            "alert",
        ),
    ).toBeDefined();

    rerender(
        <ModelList
            {...props}
            models={[model("gpt-4o")]}
        />,
    );

    expect(
        within(screen.getByRole("group", { name: "gpt-4o" })).getByRole(
            "alert",
        ),
    ).toBeDefined();
});

it("gives the copy action to the first row a failure names", async () => {
    const user = userEvent.setup();
    renderList({
        initial: [model("gpt-4o"), model("o3")],
        onChange: rejectingSave(
            [
                {
                    field: FieldViolation_Field.MODEL_CONTEXT_WINDOW,
                    rule: FieldViolation_Rule.REQUIRED,
                    modelIndex: 0,
                },
                {
                    field: FieldViolation_Field.MODEL_ID,
                    rule: FieldViolation_Rule.TAKEN,
                    modelIndex: 1,
                },
            ],
            "context window must be positive",
        ),
    });

    await user.click(
        screen.getByRole("switch", { name: "gpt-4o Enable model" }),
    );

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
                    field: FieldViolation_Field.MODEL_CONTEXT_WINDOW,
                    rule: FieldViolation_Rule.REQUIRED,
                    modelIndex: 0,
                },
                {
                    field: FieldViolation_Field.PROVIDER_BASE_URL,
                    rule: FieldViolation_Rule.MALFORMED,
                },
            ],
            "context window must be positive",
        ),
    });

    await user.click(
        screen.getByRole("switch", { name: "gpt-4o Enable model" }),
    );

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
    await user.click(screen.getByRole("button", { name: "Fetch model list" }));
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
    expect(
        within(dialog).getByText("No models match the current filter."),
    ).toBeDefined();
    expect(selectAll.getAttribute("aria-disabled")).toBe("true");
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(listed()).toEqual(["gpt-4o"]);
});

it("disables fetching models when fetchDisabled is true", () => {
    renderList({ initial: [model("gpt-4o")], fetchDisabled: true });

    expect(
        screen.getByRole("button", { name: "Fetch model list" }),
    ).toHaveProperty("disabled", true);
});
