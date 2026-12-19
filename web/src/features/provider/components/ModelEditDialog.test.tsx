import { create } from "@bufbuild/protobuf";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import {
    ApiFormat,
    BoolDomainSchema,
    CapabilityCatalogItemSchema,
    EnumDomainSchema,
    ModelCapabilitiesSchema,
    ModelSchema,
    ParamCatalogItemSchema,
    ParamSpecSchema,
    ParamSurface,
} from "@/gen/lemma/v1/provider_pb";
import type { Model } from "@/gen/lemma/v1/provider_pb";

import { ModelEditDialog } from "./ModelEditDialog";

const capCatalog = [
    create(CapabilityCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        key: "tools",
        surface: ParamSurface.CAPABILITY,
        wire: "tools[].function",
    }),
    create(CapabilityCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        key: "image_input",
        surface: ParamSurface.CAPABILITY,
        wire: "image_url",
    }),
    create(CapabilityCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        key: "deepseek_web_search",
        surface: ParamSurface.WEB,
        wire: "deepseek_web_search",
        vendors: ["deepseek"],
    }),
];

const paramCatalog = [
    create(ParamCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        surface: ParamSurface.PILL,
        wire: "reasoning_effort",
        template: create(ParamSpecSchema, {
            key: "reasoning_effort",
            domain: {
                case: "choice",
                value: create(EnumDomainSchema, {
                    values: ["low", "medium", "high"],
                }),
            },
        }),
    }),
    create(ParamCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        surface: ParamSurface.PARAMS,
        wire: "store",
        template: create(ParamSpecSchema, {
            key: "store",
            domain: { case: "flag", value: create(BoolDomainSchema) },
        }),
    }),
];

const chatModel = (
    patch: Omit<Partial<Model>, "$typeName" | "$unknown"> = {},
): Model => ({
    ...create(ModelSchema, {
        id: "gpt-x",
        name: "GPT X",
        enabled: true,
        capabilities: create(ModelCapabilitiesSchema, { tools: true }),
    }),
    ...patch,
});

const renderDialog = (model: Model | null) => {
    const onSave = vi.fn<(model: Model) => void>();
    const onClose = vi.fn<() => void>();
    render(
        <ModelEditDialog
            model={model}
            apiFormat={ApiFormat.OPENAI}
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

const contextCount = () =>
    screen.getByRole<HTMLInputElement>("textbox", { name: "Context window" });

it("stays closed without a model", () => {
    renderDialog(null);
    expect(screen.queryByRole("dialog")).toBeNull();
});

it("edits the identity fields and falls back to the ID for a blank name", async () => {
    const { user, saved } = renderDialog(chatModel());

    expect(screen.getByRole("dialog", { name: "Edit model" })).toBeDefined();
    expect(screen.getByLabelText("Model ID")).toHaveProperty("readOnly", true);
    await user.clear(screen.getByLabelText("Display name"));
    await pick(user, "Vendor", "Anthropic");
    fireEvent.change(screen.getByLabelText("Release date"), {
        target: { value: "2026-04-24" },
    });
    await user.type(contextCount(), "131072");
    await save(user);
    expect(saved()).toMatchObject({
        name: "gpt-x",
        vendor: "anthropic",
        releaseDate: "2026-04-24",
        contextWindow: 131_072,
    });

    await user.type(screen.getByLabelText("Display name"), " Fancy ");
    await pick(user, "Vendor", "Auto");
    await user.clear(contextCount());
    await save(user);

    expect(saved()).toMatchObject({
        name: "Fancy",
        vendor: "",
        contextWindow: 0,
    });
});

it("snaps the context window slider to common sizes and never unsets it", async () => {
    const { user, saved } = renderDialog(chatModel({ contextWindow: 131_072 }));
    const slider = screen.getByRole("slider", { name: "Context window" });

    fireEvent.keyDown(slider, { key: "ArrowRight" });
    await save(user);
    expect(saved()?.contextWindow).toBe(200_000);
    fireEvent.keyDown(slider, { key: "Home" });
    await save(user);

    expect(saved()?.contextWindow).toBe(4096);
    expect(contextCount().placeholder).toBe("");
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

it("shows an empty count for a model without a context window", async () => {
    const { user, saved } = renderDialog(chatModel());

    expect(contextCount()).toHaveProperty("value", "");
    await user.clear(contextCount());
    await save(user);

    expect(saved()?.contextWindow).toBe(0);
});

it("keeps an unlisted vendor selectable", () => {
    renderDialog(chatModel({ vendor: "mistral" }));
    expect(
        screen.getByRole("combobox", { name: "Vendor" }).textContent,
    ).toContain("mistral");
});

it("switches capabilities and adds, configures, and removes web capabilities and parameters", async () => {
    const { user, saved } = renderDialog(chatModel());

    await user.click(screen.getByRole("switch", { name: "Tool calling" }));
    await user.click(screen.getByRole("switch", { name: "Image input" }));
    await user.click(
        screen.getByRole("button", { name: "Add DeepSeek web search" }),
    );
    await user.click(
        screen.getByRole("button", { name: "Remove DeepSeek web search" }),
    );
    await user.click(
        screen.getByRole("button", { name: "Add Reasoning effort" }),
    );
    expect(
        screen.queryByRole("button", { name: "Add Reasoning effort" }),
    ).toBeNull();
    await pick(user, "New session default", "high");
    await user.click(
        screen.getByRole("button", { name: "Add Store responses" }),
    );
    await user.click(
        screen.getByRole("button", { name: "Remove Store responses" }),
    );
    expect(
        screen.getByRole("button", { name: "Add Store responses" }),
    ).toBeDefined();
    await save(user);

    expect(saved()?.capabilities).toMatchObject({
        tools: false,
        imageInput: true,
        deepseekWebSearch: false,
    });
    expect(saved()?.params).toMatchObject([
        {
            key: "reasoning_effort",
            domain: {
                case: "choice",
                value: {
                    values: ["low", "medium", "high"],
                    defaultValue: "high",
                },
            },
        },
    ]);
});

it("closes without saving on cancel", async () => {
    const { user, onClose, saved } = renderDialog(chatModel());

    await user.type(screen.getByLabelText("Display name"), "!");
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(onClose).toHaveBeenCalledOnce();
    expect(saved()).toBeUndefined();
});
