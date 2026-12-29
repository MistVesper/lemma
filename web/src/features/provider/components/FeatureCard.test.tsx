import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { ParamSpec } from "@/gen/wire/ParamSpec";
import type { ModelFeatureKey } from "@/i18n/model-feature-keys";
import { wireParamItem } from "@/testing/wire";

import { FeatureCard } from "./FeatureCard";

function renderParamCard(
    key: ModelFeatureKey,
    wire: string,
    vendors: readonly string[],
    initial: ParamSpec,
    catalog: ParamCatalogItem,
) {
    const onChange = vi.fn<(spec: ParamSpec) => void>();
    const onUnmount = vi.fn<() => void>();

    function Harness() {
        const [spec, setSpec] = useState(initial);
        return (
            <FeatureCard
                entry={{ key, wire, vendors }}
                param={{ spec, catalog }}
                onChangeParam={(next) => {
                    setSpec(next);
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

it("shows a web capability flag's wire field and vendor badges without domain controls", async () => {
    const user = userEvent.setup();
    const onUnmount = vi.fn<() => void>();
    render(
        <FeatureCard
            entry={{
                key: "deepseek_web_search",
                wire: 'tools[].type: "deepseek_web_search"',
                vendors: ["deepseek", "unknown_vendor"],
            }}
            onUnmount={onUnmount}
        />,
    );

    expect(screen.getByText("DeepSeek web search")).toBeDefined();
    expect(
        screen.getByText('tools[].type: "deepseek_web_search"'),
    ).toBeDefined();
    expect(screen.getByText("DeepSeek")).toBeDefined();
    expect(screen.queryByRole("combobox")).toBeNull();
    await user.click(
        screen.getByRole("button", { name: "Remove DeepSeek web search" }),
    );
    expect(onUnmount).toHaveBeenCalledOnce();
});

it("sets a boolean default or leaves the field unsent", async () => {
    const initial: ParamSpec = { key: "store", domain: { kind: "bool" } };
    const { user, last } = renderParamCard(
        "store",
        "store",
        ["openai"],
        initial,
        wireParamItem({ template: initial }),
    );

    await pick(user, "New session default", "false");
    expect(last()?.domain).toMatchObject({
        kind: "bool",
        default_value: false,
    });
    await pick(user, "New session default", "Not sent");
    expect(last()?.domain).toEqual({ kind: "bool" });
});

it("narrows a choice parameter and drops a default it stops allowing", async () => {
    const template: ParamSpec = {
        key: "reasoning_effort",
        domain: { kind: "enum", values: ["low", "medium", "high"] },
    };
    const initial: ParamSpec = {
        key: "reasoning_effort",
        domain: {
            kind: "enum",
            values: ["low", "high"],
            default_value: "high",
        },
    };
    const { user, last } = renderParamCard(
        "reasoning_effort",
        "reasoning_effort",
        [],
        initial,
        wireParamItem({ apiFormat: "openai-chat-completions", template }),
    );

    await user.click(checkbox("high"));
    expect(last()?.domain).toEqual({ kind: "enum", values: ["low"] });
    expect(checkbox("low").getAttribute("aria-disabled")).toBe("true");
    await pick(user, "New session default", "low");
    await user.click(checkbox("medium"));
    expect(last()?.domain).toMatchObject({
        kind: "enum",
        values: ["low", "medium"],
        default_value: "low",
    });
});

it("falls back to spec values when the catalog template is no choice", async () => {
    const initial: ParamSpec = {
        key: "thinking",
        domain: { kind: "enum", values: ["enabled", "disabled"] },
    };
    const { user, last } = renderParamCard(
        "thinking",
        "thinking.type",
        [],
        initial,
        wireParamItem({ template: { ...initial, domain: { kind: "bool" } } }),
    );
    await user.click(checkbox("disabled"));
    expect(last()?.domain).toMatchObject({ kind: "enum", values: ["enabled"] });
});

it("edits upper-limited and general integer ranges", async () => {
    const maxTokTemplate: ParamSpec = {
        key: "max_tokens",
        domain: { kind: "int_range", min: 1, max: 32_768 },
    };
    const maxTok = renderParamCard(
        "max_tokens",
        "max_tokens",
        [],
        maxTokTemplate,
        wireParamItem({ template: maxTokTemplate, step: 1 }),
    );
    await maxTok.user.clear(textbox("Upper limit"));
    expect(maxTok.last()?.domain).toEqual({ kind: "int_range", min: 1 });
    await maxTok.user.type(textbox("Upper limit"), "8192");
    await maxTok.user.type(textbox("New session default"), "2048");
    expect(maxTok.last()?.domain).toMatchObject({
        kind: "int_range",
        min: 1,
        max: 8192,
        default_value: 2048,
    });
});

it("edits general intRange min/max, floatRange, unbounded seed, and stringList", async () => {
    const budgetTemplate: ParamSpec = {
        key: "thinking_budget",
        domain: { kind: "int_range", min: -1, max: 32_768 },
    };
    const budgetInitial: ParamSpec = {
        key: "thinking_budget",
        domain: { kind: "int_range", max: 32_768 },
    };
    const budget = renderParamCard(
        "thinking_budget",
        "thinkingBudget",
        ["legacy"],
        budgetInitial,
        wireParamItem({ template: budgetTemplate }),
    );
    expect(screen.getByText("Legacy")).toBeDefined();
    await replace(budget.user, "Minimum", "0");
    await budget.user.clear(textbox("Minimum"));
    expect(budget.last()?.domain).toMatchObject({ kind: "int_range", min: -1 });
    await replace(budget.user, "Minimum", "0");
    await replace(budget.user, "Maximum", "4096");
    expect(budget.last()?.domain).toMatchObject({
        kind: "int_range",
        min: 0,
        max: 4096,
    });
});

it("edits the bounds of a float range", async () => {
    const tempTemplate: ParamSpec = {
        key: "temperature",
        domain: { kind: "float_range", min: 0, max: 2 },
    };
    const { unmount } = render(
        <FeatureCard
            entry={{ key: "temperature", wire: "temperature", vendors: [] }}
            param={{
                spec: tempTemplate,
                catalog: wireParamItem({ template: tempTemplate }),
            }}
            onChangeParam={() => {}}
            onUnmount={() => {}}
        />,
    );
    unmount();

    const temp = renderParamCard(
        "temperature",
        "temperature",
        ["generic"],
        tempTemplate,
        wireParamItem({ template: tempTemplate }),
    );
    await temp.user.clear(textbox("Minimum"));
    await temp.user.clear(textbox("Maximum"));
    await temp.user.type(textbox("New session default"), "0.7");
    expect(temp.last()?.domain).toMatchObject({
        kind: "float_range",
        default_value: 0.7,
    });
});

it("edits an unbounded integer range and the length of a string list", async () => {
    const seedSpec: ParamSpec = { key: "seed", domain: { kind: "int_range" } };
    const seed = renderParamCard(
        "seed",
        "seed",
        [],
        seedSpec,
        wireParamItem({ template: seedSpec }),
    );
    await seed.user.type(textbox("New session default"), "42");
    expect(seed.last()?.domain).toMatchObject({
        kind: "int_range",
        default_value: 42,
    });
    await seed.user.clear(textbox("New session default"));
    expect(seed.last()?.domain).toEqual({ kind: "int_range" });

    const stopSpec: ParamSpec = {
        key: "stop",
        domain: { kind: "string_list", max_items: 4 },
    };
    const stop = renderParamCard(
        "stop",
        "stop",
        [],
        stopSpec,
        wireParamItem({ template: stopSpec }),
    );
    await stop.user.clear(textbox("Max sequences"));
    expect(stop.last()?.domain).toMatchObject({
        kind: "string_list",
        max_items: 4,
    });
    await replace(stop.user, "Max sequences", "2");
    expect(stop.last()?.domain).toMatchObject({
        kind: "string_list",
        max_items: 2,
    });
});
