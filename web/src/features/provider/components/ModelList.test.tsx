import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import {
    ApiFormat,
    ModelCapabilitiesSchema,
    ModelSchema,
    ModelTemplateSchema,
} from "@/gen/lemma/v1/provider_pb";

import { newModel } from "../new-model";
import type { Model } from "../store";
import { ModelList } from "./ModelList";

const model = (id: string, enabled = true): Model =>
    create(ModelSchema, { ...newModel(id, undefined), enabled });

const TEMPLATE = create(ModelTemplateSchema, {
    apiFormat: ApiFormat.OPENAI,
    capabilities: create(ModelCapabilitiesSchema, { tools: true }),
});

function Harness({
    initial,
    fetchDisabled,
    onFetch,
}: {
    initial: Model[];
    fetchDisabled: boolean;
    onFetch: () => Promise<string[]>;
}) {
    const [models, setModels] = useState(initial);
    return (
        <ModelList
            apiFormat={ApiFormat.OPENAI}
            models={models}
            capabilityCatalog={[]}
            paramCatalog={[]}
            modelTemplate={TEMPLATE}
            fetchDisabled={fetchDisabled}
            onChange={setModels}
            onFetch={onFetch}
        />
    );
}

const renderList = (
    initial: Model[],
    onFetch = vi.fn<() => Promise<string[]>>(() => Promise.resolve([])),
    fetchDisabled = false,
) =>
    render(
        <Harness
            initial={initial}
            fetchDisabled={fetchDisabled}
            onFetch={onFetch}
        />,
    );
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

it("adds a typed model enabled and ignores blanks and duplicates", async () => {
    const user = userEvent.setup();
    renderList([model("gpt-4o")]);

    await typeNewModel(user, " o3 {Enter}");
    await typeNewModel(user, "gpt-4o");
    await user.click(addButton(1));
    await typeNewModel(user, "  {Enter}");

    expect(listed()).toEqual(["gpt-4o", "o3"]);
    expect(
        screen
            .getByRole("switch", { name: "o3 Enable model" })
            .getAttribute("aria-checked"),
    ).toBe("true");
    expect(screen.getAllByLabelText("Tool calling")).toHaveLength(1);
    expect(addField()).toBeNull();
});

it("keeps the add field open while an input method composes", async () => {
    const user = userEvent.setup();
    renderList([]);

    await typeNewModel(user, "gpt");
    const field = screen.getByPlaceholderText("e.g. gpt-4o");
    fireEvent.keyDown(field, { key: "Enter", isComposing: true });
    fireEvent.keyDown(field, { key: "Enter", keyCode: 229 });
    fireEvent.keyDown(field, { key: "Escape", isComposing: true });

    expect(listed()).toEqual([]);
    expect(addField()).not.toBeNull();
});

it("closes the add field with Escape, cancel, or the toggle", async () => {
    const user = userEvent.setup();
    renderList([]);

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
    renderList([model("gpt-4o"), model("gpt-4o-mini"), model("o3")]);

    const removeButtons = screen.getAllByRole("button", {
        name: "Remove model",
    });
    await user.click(removeButtons[1]!);

    expect(listed()).toEqual(["gpt-4o", "o3"]);
});

it("changes enabled for only the selected model", async () => {
    const user = userEvent.setup();
    renderList([model("gpt-4o"), model("o3", false)]);

    const gpt = screen.getByRole("switch", { name: "gpt-4o Enable model" });
    const o3 = screen.getByRole("switch", { name: "o3 Enable model" });
    await user.click(gpt);
    expect(gpt.getAttribute("aria-checked")).toBe("false");
    expect(o3.getAttribute("aria-checked")).toBe("false");
    await user.click(o3);
    expect(o3.getAttribute("aria-checked")).toBe("true");
    expect(gpt.getAttribute("aria-checked")).toBe("false");
});

it("shows each model's name, id, capabilities, and context window", () => {
    renderList([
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
    ]);

    expect(screen.getByText("Claude Opus 5")).toBeDefined();
    expect(screen.getByText("claude-opus-5")).toBeDefined();
    expect(screen.getByLabelText("Context window").textContent).toBe("200K");
    expect(screen.getByLabelText("Image input")).toBeDefined();
    expect(screen.getByLabelText("Tool calling")).toBeDefined();
    expect(screen.queryByLabelText("Reasoning")).toBeNull();
});

it("filters listed models by id or name", async () => {
    const user = userEvent.setup();
    renderList([
        model("gpt-4o"),
        create(ModelSchema, { ...model("cx-9"), name: "Claude Opus 5" }),
        model("o3"),
    ]);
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
    renderList([model("gpt-4o"), model("o3")]);

    await user.click(screen.getAllByRole("button", { name: "Edit model" })[0]!);
    const dialog = await screen.findByRole("dialog", { name: "Edit model" });
    await user.type(within(dialog).getByLabelText("Display name"), " Omni");
    await user.click(within(dialog).getByRole("button", { name: "Save" }));

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByText("gpt-4o Omni")).toBeDefined();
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
    renderList(
        [],
        vi.fn<() => Promise<string[]>>(() =>
            Promise.reject(new ConnectError("down", Code.Unavailable)),
        ),
    );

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
    renderList([], onFetch);

    await user.click(screen.getByRole("button", { name: "Fetch model list" }));

    await vi.waitFor(() => {
        expect(onFetch).toHaveBeenCalled();
    });
    const tick = Promise.withResolvers<number>();
    setTimeout(() => tick.resolve(0), 0);
    await tick.promise;

    expect(screen.queryByRole("alert")).toBeNull();
});

it("fetches once at a time and adds picked models enabled", async () => {
    const user = userEvent.setup();
    const pending = Promise.withResolvers<string[]>();
    const onFetch = vi.fn<() => Promise<string[]>>(() => pending.promise);
    renderList([model("gpt-4o")], onFetch);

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
    await user.click(within(dialog).getByRole("checkbox", { name: "o3" }));
    await user.click(
        within(dialog).getByRole("button", { name: "Add 1 model" }),
    );

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(listed()).toEqual(["gpt-4o", "o3"]);
    expect(
        screen
            .getByRole("switch", { name: "o3 Enable model" })
            .getAttribute("aria-checked"),
    ).toBe("true");
});

it("selects all matching upstream models and can deselect them", async () => {
    const user = userEvent.setup();
    renderList(
        [model("gpt-4o")],
        vi.fn<() => Promise<string[]>>(() =>
            Promise.resolve(["gpt-4o", "o3", "o3-mini", "o4-mini"]),
        ),
    );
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
    renderList(
        [model("gpt-4o")],
        vi.fn<() => Promise<string[]>>(() => Promise.resolve([])),
        true,
    );

    expect(
        screen.getByRole("button", { name: "Fetch model list" }),
    ).toHaveProperty("disabled", true);
});
