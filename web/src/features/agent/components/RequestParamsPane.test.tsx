import { create } from "@bufbuild/protobuf";
import { TooltipProvider } from "@lemma/ui";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import { requestParams } from "@/features/provider";
import type { ModelFeatures, ParamState } from "@/features/provider";
import { WebSearchMode } from "@/gen/lemma/v1/agent_pb";
import {
    AnthropicCacheTtl,
    AnthropicFeaturesSchema,
} from "@/gen/lemma/v1/anthropic_pb";
import { GeminiFeaturesSchema } from "@/gen/lemma/v1/gemini_pb";
import {
    OpenaiChatFeaturesSchema,
    OpenaiPromptCacheMode,
    OpenaiPromptCacheTtl,
    OpenaiSearchContextSize,
    OpenaiToolChoice,
} from "@/gen/lemma/v1/openai_chat_pb";

import { paneParams } from "../param-surfaces";
import { RequestParamsPane } from "./RequestParamsPane";

const chat: ModelFeatures = {
    case: "openaiChat",
    value: create(OpenaiChatFeaturesSchema, {
        store: {},
        toolChoice: {},
        temperature: { min: 0, max: 2 },
        maxCompletionTokens: { max: 16384 },
        maxTokens: { max: 0 },
        stop: { maxSequences: 2 },
        promptCacheOptions: {},
        webSearchOptions: { contextSizes: [OpenaiSearchContextSize.HIGH] },
    }),
};

function renderPane(features: ModelFeatures) {
    const onChange = vi.fn<(name: string, state: ParamState) => void>();

    function Harness() {
        const [stored, setStored] = useState<Record<string, ParamState>>({});
        return (
            <TooltipProvider>
                <RequestParamsPane
                    params={paneParams(
                        requestParams(features, stored),
                        WebSearchMode.BUILTIN,
                    )}
                    onChange={(name, state) => {
                        onChange(name, state);
                        setStored((current) => ({ ...current, [name]: state }));
                    }}
                    onClose={vi.fn<() => void>()}
                />
            </TooltipProvider>
        );
    }

    render(<Harness />);
    return { user: userEvent.setup(), onChange };
}

const toggle = (user: UserEvent, name: string) =>
    user.click(screen.getByRole("switch", { name }));

const textbox = (name: string) =>
    screen.getByRole<HTMLInputElement>("textbox", { name });

const pick = async (user: UserEvent, select: string, option: string) => {
    await user.click(screen.getByRole("combobox", { name: select }));
    await user.click(await screen.findByRole("option", { name: option }));
};

it("switches a parameter on to reveal its value and off to stop sending it", async () => {
    const { user, onChange } = renderPane(chat);
    expect(
        screen
            .getByRole("switch", { name: "Store responses" })
            .getAttribute("aria-checked"),
    ).toBe("false");
    expect(
        screen.queryByRole("combobox", { name: "Store responses" }),
    ).toBeNull();

    await toggle(user, "Store responses");
    await pick(user, "Store responses", "false");
    expect(onChange).toHaveBeenLastCalledWith("store", {
        kind: "bool",
        on: true,
        value: false,
    });

    await toggle(user, "Tool choice");
    await pick(user, "Tool choice", "required");
    expect(onChange).toHaveBeenLastCalledWith("toolChoice", {
        kind: "number",
        on: true,
        value: OpenaiToolChoice.REQUIRED,
    });
    expect(
        screen.getByRole("switch", { name: "Web search options" }),
    ).toBeDefined();

    await toggle(user, "Temperature");
    fireEvent.keyDown(screen.getByRole("slider", { name: "Temperature" }), {
        key: "ArrowRight",
    });
    expect(onChange).toHaveBeenLastCalledWith("temperature", {
        kind: "number",
        on: true,
        value: 1.1,
    });
    await user.tripleClick(textbox("Temperature"));
    await user.keyboard("0.5");
    await toggle(user, "Temperature");
    expect(onChange).toHaveBeenLastCalledWith("temperature", {
        kind: "number",
        on: false,
        value: 0.5,
    });
    expect(screen.queryByRole("slider", { name: "Temperature" })).toBeNull();
});

it("slides token limits within a declared cap and keeps the number when cleared", async () => {
    const { user, onChange } = renderPane(chat);

    await toggle(user, "Max completion tokens");
    expect(onChange).toHaveBeenLastCalledWith("maxCompletionTokens", {
        kind: "number",
        on: true,
        value: 16384,
    });
    expect(
        screen.getByRole("slider", { name: "Max completion tokens" }),
    ).toBeDefined();

    await toggle(user, "Max tokens");
    expect(screen.queryByRole("slider", { name: "Max tokens" })).toBeNull();
    await user.tripleClick(textbox("Max tokens"));
    await user.keyboard("2048");
    expect(onChange).toHaveBeenLastCalledWith("maxTokens", {
        kind: "number",
        on: true,
        value: 2048,
    });
    const calls = onChange.mock.calls.length;
    await user.clear(textbox("Max tokens"));

    expect(onChange).toHaveBeenCalledTimes(calls);
});

it("adds distinct stop strings up to the cap and removes them", async () => {
    const { user, onChange } = renderPane(chat);
    await toggle(user, "Stop strings");
    const input = textbox("Stop strings");

    await user.type(input, "END{Enter}END{Enter}{Enter}");
    expect(onChange).toHaveBeenLastCalledWith("stop", {
        kind: "list",
        on: true,
        value: ["END"],
    });
    await user.type(input, "STOP");
    fireEvent.keyDown(input, { key: "Enter", isComposing: true });
    expect(onChange).toHaveBeenCalledTimes(2);
    await user.type(input, "{Enter}");

    expect(onChange).toHaveBeenLastCalledWith("stop", {
        kind: "list",
        on: true,
        value: ["END", "STOP"],
    });
    expect(textbox("Stop strings").disabled).toBe(true);
    expect(textbox("Stop strings").placeholder).toBe("Up to 2 stop strings");
    await user.click(screen.getByRole("button", { name: "Remove END" }));
    expect(onChange).toHaveBeenLastCalledWith("stop", {
        kind: "list",
        on: true,
        value: ["STOP"],
    });
});

it("sets a prompt cache mode and TTL and names the wire field on hover", async () => {
    const { user, onChange } = renderPane(chat);

    await toggle(user, "Prompt cache options");
    await pick(user, "Cache mode", "explicit");
    await pick(user, "Cache TTL", "30m");
    expect(onChange).toHaveBeenLastCalledWith("promptCacheOptions", {
        kind: "cache",
        on: true,
        mode: OpenaiPromptCacheMode.EXPLICIT,
        ttl: OpenaiPromptCacheTtl.OPENAI_PROMPT_CACHE_TTL_30M,
    });

    await user.hover(screen.getByRole("button", { name: "About Temperature" }));
    expect(await screen.findByText("temperature")).toBeDefined();
});

it("bounds built-in search uses, caches without modes, and takes a bare seed", async () => {
    const { user, onChange } = renderPane({
        case: "anthropic",
        value: create(AnthropicFeaturesSchema, {
            cacheControl: {},
            webSearch: { maxUsesLimit: 5 },
        }),
    });

    await toggle(user, "Cache lifetime");
    expect(screen.queryByRole("combobox", { name: "Cache mode" })).toBeNull();
    await pick(user, "Cache TTL", "1h");
    expect(onChange).toHaveBeenLastCalledWith("cacheControl", {
        kind: "cache",
        on: true,
        mode: undefined,
        ttl: AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_1H,
    });
    await toggle(user, "Built-in web search");
    expect(
        screen.getByRole("slider", { name: "Built-in web search" }),
    ).toBeDefined();

    const gemini = renderPane({
        case: "gemini",
        value: create(GeminiFeaturesSchema, { seed: {} }),
    });
    await toggle(gemini.user, "Seed");
    expect(screen.queryByRole("slider", { name: "Seed" })).toBeNull();
    await gemini.user.type(textbox("Seed"), "42");
    expect(gemini.onChange).toHaveBeenLastCalledWith("seed", {
        kind: "number",
        on: true,
        value: 42,
    });
});
