import { create } from "@bufbuild/protobuf";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import {
    OpenaiChatFeaturesSchema,
    OpenaiReasoningEffort,
} from "@/gen/lemma/v1/openai_chat_pb";

import type { Model } from "../store";
import { ModelEditDialog } from "./ModelEditDialog";

const chatModel = (patch: Partial<Model> = {}): Model => ({
    id: "gpt-x",
    name: "GPT X",
    enabled: true,
    contextWindow: undefined,
    vendor: "",
    releaseDate: "",
    features: {
        case: "openaiChat",
        value: create(OpenaiChatFeaturesSchema, { tools: true }),
    },
    ...patch,
});

const renderDialog = (model: Model | null) => {
    const onSave = vi.fn<(model: Model) => void>();
    const onClose = vi.fn<() => void>();
    render(
        <ModelEditDialog
            model={model}
            apiFormat="openai"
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
        contextWindow: undefined,
    });
});

it("snaps the context window slider to common sizes or leaves it unset", async () => {
    const { user, saved } = renderDialog(chatModel({ contextWindow: 131_072 }));
    const slider = screen.getByRole("slider", { name: "Context window" });

    fireEvent.keyDown(slider, { key: "ArrowRight" });
    await save(user);
    expect(saved()?.contextWindow).toBe(200_000);
    fireEvent.keyDown(slider, { key: "Home" });
    await save(user);

    expect(saved()?.contextWindow).toBeUndefined();
    expect(contextCount().placeholder).toBe("Not set");
});

it("keeps an unlisted vendor selectable", () => {
    renderDialog(chatModel({ vendor: "mistral" }));

    expect(
        screen.getByRole("combobox", { name: "Vendor" }).textContent,
    ).toContain("mistral");
});

it("switches capabilities and mounts, configures, and unmounts request features", async () => {
    const { user, saved } = renderDialog(chatModel());

    await user.click(screen.getByRole("switch", { name: "Tool calling" }));
    await user.click(screen.getByRole("switch", { name: "Image input" }));
    await user.click(
        screen.getByRole("button", { name: "Mount Reasoning effort" }),
    );
    expect(
        screen.queryByRole("button", { name: "Mount Reasoning effort" }),
    ).toBeNull();
    await pick(user, "New session default", "high");
    await user.click(
        screen.getByRole("button", { name: "Mount Store responses" }),
    );
    await user.click(
        screen.getByRole("button", { name: "Unmount Store responses" }),
    );
    expect(
        screen.getByRole("button", { name: "Mount Store responses" }),
    ).toBeDefined();
    await save(user);

    expect(saved()?.features).toEqual({
        case: "openaiChat",
        value: create(OpenaiChatFeaturesSchema, {
            imageInput: true,
            reasoningEffort: {
                values: [
                    OpenaiReasoningEffort.NONE,
                    OpenaiReasoningEffort.MINIMAL,
                    OpenaiReasoningEffort.LOW,
                    OpenaiReasoningEffort.MEDIUM,
                    OpenaiReasoningEffort.HIGH,
                    OpenaiReasoningEffort.XHIGH,
                    OpenaiReasoningEffort.MAX,
                ],
                defaultValue: OpenaiReasoningEffort.HIGH,
            },
        }),
    });
});

it("closes without saving on cancel", async () => {
    const { user, onClose, saved } = renderDialog(chatModel());

    await user.type(screen.getByLabelText("Display name"), "!");
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(onClose).toHaveBeenCalledOnce();
    expect(saved()).toBeUndefined();
});
