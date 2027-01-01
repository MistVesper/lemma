import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import type { Model } from "@/gen/wire/Model";
import {
    wireCapabilityItem,
    wireModelWithoutWindow,
    wireParamItem,
} from "@/testing/wire";

import { ModelEditDialog } from "./ModelEditDialog";

const capCatalog = [
    wireCapabilityItem({ key: "tools", wire: "tools[].function" }),
    wireCapabilityItem({ key: "image_input", wire: "image_url" }),
    wireCapabilityItem({
        key: "developer_role",
        wire: 'messages[0].role: "developer"',
        vendors: ["openai"],
    }),
    wireCapabilityItem({
        key: "deepseek_web_search",
        surface: "web",
        wire: 'tools[].type: "deepseek_web_search"',
        vendors: ["deepseek"],
    }),
];

const paramCatalog = [
    wireParamItem({
        surface: "pill",
        vendors: ["openai", "deepseek"],
        template: {
            key: "reasoning_effort",
            domain: { kind: "enum", values: ["low", "medium", "high"] },
        },
    }),
    wireParamItem({
        vendors: ["legacy"],
        template: { key: "max_tokens", domain: { kind: "int_range", min: 1 } },
    }),
    wireParamItem({
        vendors: ["generic"],
        template: {
            key: "top_k",
            domain: { kind: "int_range", min: 1, max: 100 },
        },
    }),
    wireParamItem({ template: { key: "store", domain: { kind: "bool" } } }),
];

/** A chat model whose context window is unknown unless `patch` names one. */
const chatModel = (patch: Partial<Model> = {}): Model => ({
    ...wireModelWithoutWindow({
        id: "gpt-x",
        name: "GPT X",
        capabilities: ["tools"],
    }),
    ...patch,
});

const renderDialog = (model: Model | null, baseUrl = "https://proxy.dev") => {
    const onSave = vi.fn<(model: Model) => void>();
    const onClose = vi.fn<() => void>();
    render(
        <ModelEditDialog
            flow={
                model === null ? undefined : { model, open: true, version: 1 }
            }
            apiFormat="openai-chat-completions"
            baseUrl={baseUrl}
            capabilityCatalog={capCatalog}
            paramCatalog={paramCatalog}
            onSave={onSave}
            onClose={onClose}
        />,
    );
    return {
        user: userEvent.setup(),
        onClose,
        saved: () => onSave.mock.lastCall?.[0],
    };
};

const save = (user: UserEvent) =>
    user.click(screen.getByRole("button", { name: "Save" }));

const pick = async (user: UserEvent, select: string, option: string) => {
    await user.click(screen.getByRole("combobox", { name: select }));
    await user.click(await screen.findByRole("option", { name: option }));
};

const openParameters = (user: UserEvent) =>
    user.click(screen.getByRole("tab", { name: /^Parameters/u }));

const openLibrary = async (user: UserEvent) => {
    await user.click(screen.getByRole("button", { name: "Add parameter" }));
    return screen.findByRole("combobox", { name: "Search parameters…" });
};

const libraryGroups = () =>
    within(screen.getByRole("listbox"))
        .getAllByRole("group")
        .map((group) => [
            group.firstElementChild?.textContent,
            within(group).getAllByRole("option").length,
        ]);

const contextCount = () =>
    screen.getByRole<HTMLInputElement>("textbox", { name: "Context window" });

it("stays closed without a model", () => {
    renderDialog(null);
    expect(screen.queryByRole("dialog")).toBeNull();
});

it("edits the metadata and falls back to the ID for a blank name", async () => {
    const { user, saved } = renderDialog(chatModel());

    const dialog = screen.getByRole("dialog", { name: "GPT X" });
    expect(dialog.textContent).toContain("gpt-x · OpenAI Chat Completions");
    await user.clear(screen.getByLabelText("Display name"));
    expect(screen.getByRole("dialog", { name: "gpt-x" })).toBeDefined();
    await pick(user, "Vendor", "Anthropic");
    fireEvent.change(screen.getByLabelText("Release date"), {
        target: { value: "2026-04-24" },
    });
    await user.type(contextCount(), "131072");
    expect(contextCount().parentElement?.textContent).toBe("128K");
    await save(user);
    expect(saved()).toMatchObject({
        name: "gpt-x",
        vendor: "anthropic",
        releaseDate: "2026-04-24",
        contextWindow: 131_072,
    });

    await user.type(screen.getByLabelText("Display name"), " Fancy ");
    await pick(user, "Vendor", "Auto-detect · OpenAI");
    await user.clear(contextCount());
    await save(user);

    expect(saved()).toMatchObject({ name: "Fancy", vendor: "" });
    expect(saved()).not.toHaveProperty("contextWindow");
});

it("snaps the context window slider to common sizes between 4K and 4M", async () => {
    const { user, saved } = renderDialog(chatModel({ contextWindow: 131_072 }));
    const slider = screen.getByRole("slider", { name: "Context window" });

    fireEvent.keyDown(slider, { key: "ArrowRight" });
    await save(user);
    expect(saved()?.contextWindow).toBe(200_000);
    fireEvent.keyDown(slider, { key: "Home" });
    await save(user);
    expect(saved()?.contextWindow).toBe(4096);
    fireEvent.keyDown(slider, { key: "End" });
    await save(user);
    expect(saved()?.contextWindow).toBe(4_194_304);
});

it("places a count between stops at the nearest stop", async () => {
    const { user, saved } = renderDialog(
        chatModel({ contextWindow: 1_000_000 }),
    );

    fireEvent.keyDown(screen.getByRole("slider", { name: "Context window" }), {
        key: "ArrowRight",
    });
    await save(user);

    expect(saved()?.contextWindow).toBe(2_097_152);
});

it("leaves an unknown context window empty until the slider moves from its 128K stop", async () => {
    const { user, saved } = renderDialog(chatModel());

    expect(contextCount()).toHaveProperty("value", "");
    await save(user);
    expect(saved()).not.toHaveProperty("contextWindow");

    fireEvent.keyDown(screen.getByRole("slider", { name: "Context window" }), {
        key: "ArrowRight",
    });
    await save(user);
    expect(saved()?.contextWindow).toBe(200_000);
});

it("names the vendor found from the endpoint", () => {
    renderDialog(
        chatModel({ id: "custom", vendor: "" }),
        "https://dashscope.aliyuncs.com/compatible-mode/v1",
    );
    expect(
        screen.getByRole("combobox", { name: "Vendor" }).textContent,
    ).toContain("Auto-detect · Qwen");
});

it("keeps an unlisted vendor selectable", () => {
    renderDialog(chatModel({ vendor: "mistral" }));
    expect(
        screen.getByRole("combobox", { name: "Vendor" }).textContent,
    ).toContain("mistral");
});

it("switches model capabilities and lists the other ones as parameters", async () => {
    const { user, saved } = renderDialog(chatModel());

    expect(screen.queryByRole("switch", { name: "Developer role" })).toBeNull();
    await user.click(screen.getByRole("switch", { name: "Tool calling" }));
    await user.click(screen.getByRole("switch", { name: "Image input" }));
    await openParameters(user);
    expect(screen.getByText("No parameters")).toBeDefined();
    await openLibrary(user);
    await user.click(screen.getByRole("option", { name: /^Developer role/u }));
    await user.keyboard("{Escape}");

    const row = screen.getByRole("group", { name: "Developer role" });
    expect(row.textContent).toContain("OpenAI");
    expect(row.textContent).toContain("Enabled");
    await save(user);
    expect(saved()?.capabilities).toEqual(["developer_role", "image_input"]);
});

it("groups the library by vendor scope and adds several parameters in a row", async () => {
    const { user, saved } = renderDialog(chatModel());
    await openParameters(user);
    await openLibrary(user);

    expect(libraryGroups()).toEqual([
        ["OpenAI", 2],
        ["Standard", 1],
        ["Generic", 1],
        ["Other vendors", 1],
        ["Legacy", 1],
    ]);
    await user.click(
        screen.getByRole("option", { name: /^Reasoning effort/u }),
    );
    await user.click(screen.getByRole("option", { name: /^Store responses/u }));
    expect(screen.queryByRole("option", { name: /^Store/u })).toBeNull();
    expect(screen.getByRole("tab", { name: "Parameters 2" })).toBeDefined();
    await user.keyboard("{Escape}");

    const effort = screen.getByRole("group", { name: "Reasoning effort" });
    await user.click(
        within(effort).getByRole("button", { name: "Default Not sent" }),
    );
    await user.click(
        await screen.findByRole("menuitemradio", { name: "high" }),
    );
    await user.click(
        screen.getByRole("button", { name: "Remove Store responses" }),
    );
    await save(user);

    expect(saved()?.params).toEqual([
        {
            key: "reasoning_effort",
            domain: {
                kind: "enum",
                values: ["low", "medium", "high"],
                default_value: "high",
            },
        },
    ]);
});

it("finds parameters by request path and leads to a mounted one", async () => {
    const { user } = renderDialog(
        chatModel({
            vendor: "mistral",
            id: "m",
            params: [{ key: "store", domain: { kind: "bool" } }],
        }),
    );
    await openParameters(user);
    const search = await openLibrary(user);
    expect(screen.queryByRole("option", { name: /^Store/u })).toBeNull();

    await user.type(search, "zzz");
    expect(screen.getByText("No matching parameters")).toBeDefined();
    await user.clear(search);
    await user.type(search, "messages[0]");
    expect(libraryGroups()).toEqual([["Other vendors", 1]]);
    await user.clear(search);
    await user.type(search, "store{Enter}");

    expect(screen.queryByRole("listbox")).toBeNull();
    expect(
        screen.getByRole("group", { name: "Store responses" }),
    ).toBeDefined();
    expect(screen.getByRole("tab", { name: "Parameters 1" })).toBeDefined();
});

it("closes without saving on cancel", async () => {
    const { user, onClose, saved } = renderDialog(chatModel());

    await user.type(screen.getByLabelText("Display name"), "!");
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(onClose).toHaveBeenCalledOnce();
    expect(saved()).toBeUndefined();
});
