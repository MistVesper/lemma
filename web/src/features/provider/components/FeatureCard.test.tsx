import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import { AnthropicCacheTtl } from "@/gen/lemma/v1/anthropic_pb";
import {
    OpenaiPromptCacheMode,
    OpenaiPromptCacheTtl,
    OpenaiReasoningEffort,
    OpenaiThinkingType,
} from "@/gen/lemma/v1/openai_chat_pb";

import { ANTHROPIC_SPECS } from "../feature-catalog/anthropic";
import { ANTHROPIC_CACHE_TTLS } from "../feature-catalog/anthropic-gemini-enum-choices";
import { mountConfig } from "../feature-catalog/feature-config";
import type { FeatureConfig } from "../feature-catalog/feature-config";
import type { FeatureSpec } from "../feature-catalog/feature-spec";
import { GEMINI_SPECS } from "../feature-catalog/gemini";
import { OPENAI_CHAT_SPECS } from "../feature-catalog/openai-chat";
import {
    OPENAI_REASONING_EFFORTS,
    OPENAI_THINKING_TYPES,
} from "../feature-catalog/openai-enum-choices";
import type { FeatureName } from "../model-features";
import { FeatureCard } from "./FeatureCard";

function renderCard(
    name: FeatureName,
    spec: FeatureSpec,
    initial: FeatureConfig,
) {
    const onChange = vi.fn<(config: FeatureConfig) => void>();
    const onUnmount = vi.fn<() => void>();

    function Harness() {
        const [config, setConfig] = useState(initial);
        return (
            <FeatureCard
                entry={{ name, spec, config }}
                config={config}
                onChange={(next) => {
                    setConfig(next);
                    onChange(next);
                }}
                onUnmount={onUnmount}
            />
        );
    }

    render(<Harness />);
    return {
        user: userEvent.setup(),
        onUnmount,
        last: () => onChange.mock.lastCall?.[0],
    };
}

const pick = async (user: UserEvent, select: string, option: string) => {
    await user.click(screen.getByRole("combobox", { name: select }));
    await user.click(await screen.findByRole("option", { name: option }));
};

const checkbox = (name: string) => screen.getByRole("checkbox", { name });

const textbox = (name: string) =>
    screen.getByRole<HTMLInputElement>("textbox", { name });

const replace = async (user: UserEvent, name: string, text: string) => {
    await user.tripleClick(textbox(name));
    await user.keyboard(text);
};

it("shows a flag feature's wire field and vendors with nothing to configure", async () => {
    const { user, onUnmount } = renderCard(
        "deepseekWebSearch",
        OPENAI_CHAT_SPECS.deepseekWebSearch,
        { kind: "flag" },
    );

    expect(screen.getByText("DeepSeek web search")).toBeDefined();
    expect(
        screen.getByText('tools[].type: "deepseek_web_search"'),
    ).toBeDefined();
    expect(screen.getByText("DeepSeek")).toBeDefined();
    expect(screen.queryByRole("combobox")).toBeNull();
    await user.click(
        screen.getByRole("button", { name: "Unmount DeepSeek web search" }),
    );
    expect(onUnmount).toHaveBeenCalledOnce();
});

it("sets a boolean default or leaves the field unsent", async () => {
    const { user, last } = renderCard("store", OPENAI_CHAT_SPECS.store, {
        kind: "bool",
        defaultValue: undefined,
    });

    await pick(user, "New session default", "false");
    expect(last()).toEqual({ kind: "bool", defaultValue: false });
    await pick(user, "New session default", "Not sent");
    expect(last()).toEqual({ kind: "bool", defaultValue: undefined });
});

it("narrows a choice feature and drops a default it stops allowing", async () => {
    const { user, last } = renderCard(
        "reasoningEffort",
        OPENAI_CHAT_SPECS.reasoningEffort,
        {
            kind: "enum",
            choices: OPENAI_REASONING_EFFORTS,
            allowed: [OpenaiReasoningEffort.LOW, OpenaiReasoningEffort.HIGH],
            defaultValue: OpenaiReasoningEffort.HIGH,
        },
    );

    await user.click(checkbox("high"));
    expect(last()).toMatchObject({
        allowed: [OpenaiReasoningEffort.LOW],
        defaultValue: undefined,
    });
    expect(checkbox("low").getAttribute("aria-disabled")).toBe("true");
    await pick(user, "New session default", "low");
    await user.click(checkbox("medium"));

    expect(last()).toMatchObject({
        allowed: [OpenaiReasoningEffort.LOW, OpenaiReasoningEffort.MEDIUM],
        defaultValue: OpenaiReasoningEffort.LOW,
    });
});

it("treats an empty choice list as every value allowed", async () => {
    const { user, last } = renderCard("thinking", OPENAI_CHAT_SPECS.thinking, {
        kind: "thinkingTypes",
        choices: OPENAI_THINKING_TYPES,
        allowed: [],
        defaultValue: undefined,
    });

    expect(checkbox("enabled").getAttribute("aria-checked")).toBe("true");
    await user.click(checkbox("disabled"));

    expect(last()).toMatchObject({ allowed: [OpenaiThinkingType.ENABLED] });
});

it("sets a prompt cache mode and TTL, unsent once both are cleared", async () => {
    const spec = OPENAI_CHAT_SPECS.promptCacheOptions;
    const { user, last } = renderCard(
        "promptCacheOptions",
        spec,
        mountConfig(spec),
    );

    expect(checkbox("30m").getAttribute("aria-disabled")).toBe("true");
    await pick(user, "Default mode", "explicit");
    await pick(user, "Default TTL", "30m");
    expect(last()).toMatchObject({
        defaultValue: {
            mode: OpenaiPromptCacheMode.EXPLICIT,
            ttl: OpenaiPromptCacheTtl.OPENAI_PROMPT_CACHE_TTL_30M,
        },
    });
    await pick(user, "Default mode", "Not sent");
    await pick(user, "Default TTL", "Not sent");

    expect(last()).toMatchObject({ defaultValue: undefined });
});

it("drops a cache TTL default the model stops allowing", async () => {
    const { user, last } = renderCard(
        "cacheControl",
        ANTHROPIC_SPECS.cacheControl,
        {
            kind: "cacheTtl",
            modes: [],
            choices: ANTHROPIC_CACHE_TTLS,
            allowed: [],
            defaultValue: {
                mode: undefined,
                ttl: AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_1H,
            },
        },
    );

    expect(screen.queryByRole("combobox", { name: "Default mode" })).toBeNull();
    await user.click(checkbox("1h"));

    expect(last()).toMatchObject({
        allowed: [AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_5M],
        defaultValue: undefined,
    });
});

it("caps a token limit, lifts the cap when cleared, and sets a default", async () => {
    const spec = OPENAI_CHAT_SPECS.maxTokens;
    const { user, last } = renderCard("maxTokens", spec, mountConfig(spec));

    await user.clear(textbox("Upper limit"));
    expect(last()).toMatchObject({ max: 0 });
    expect(textbox("Upper limit").placeholder).toBe("No limit");
    await user.type(textbox("Upper limit"), "8192");
    await user.type(textbox("New session default"), "2048");

    expect(last()).toMatchObject({ max: 8192, defaultValue: 2048 });
});

it("bounds an integer range and keeps a required bound when cleared", async () => {
    const spec = OPENAI_CHAT_SPECS.topK;
    const { user, last } = renderCard("topK", spec, mountConfig(spec));

    expect(screen.getByText("Generic")).toBeDefined();
    await user.clear(textbox("Minimum"));
    expect(last()).toMatchObject({ min: 1 });
    await replace(user, "Minimum", "5");
    await user.clear(textbox("Maximum"));
    expect(last()).toMatchObject({ max: 100 });
    await replace(user, "Maximum", "50");
    await user.type(textbox("New session default"), "20");

    expect(last()).toMatchObject({ min: 5, max: 50, defaultValue: 20 });
});

it("keeps a fractional range default as typed", async () => {
    const spec = OPENAI_CHAT_SPECS.temperature;
    const { user, last } = renderCard("temperature", spec, mountConfig(spec));

    await user.type(textbox("New session default"), "0.7");

    expect(last()).toMatchObject({ defaultValue: 0.7 });
});

it("sets or clears a seed default", async () => {
    const spec = GEMINI_SPECS.seed;
    const { user, last } = renderCard("seed", spec, mountConfig(spec));

    await user.type(textbox("New session default"), "42");
    expect(last()).toEqual({ kind: "seed", defaultValue: 42 });
    await user.clear(textbox("New session default"));

    expect(last()).toEqual({ kind: "seed", defaultValue: undefined });
});

it("caps built-in search uses and their default", async () => {
    const spec = ANTHROPIC_SPECS.webSearch;
    const { user, last } = renderCard("webSearch", spec, mountConfig(spec));

    await user.type(textbox("Upper limit"), "5");
    await user.type(textbox("New session default"), "3");
    expect(last()).toEqual({ kind: "maxUses", limit: 5, defaultValue: 3 });
    await user.clear(textbox("Upper limit"));

    expect(last()).toEqual({
        kind: "maxUses",
        limit: undefined,
        defaultValue: 3,
    });
});

it("limits stop sequences and keeps the count when cleared", async () => {
    const spec = OPENAI_CHAT_SPECS.stop;
    const { user, last } = renderCard("stop", spec, mountConfig(spec));

    await user.clear(textbox("Max sequences"));
    expect(last()).toEqual({ kind: "stop", cap: 4, maxSequences: 4 });
    await replace(user, "Max sequences", "2");

    expect(last()).toEqual({ kind: "stop", cap: 4, maxSequences: 2 });
});
