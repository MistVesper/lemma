import { create } from "@bufbuild/protobuf";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import {
    ApiFormat,
    BoolDomainSchema,
    EnumDomainSchema,
    FloatRangeDomainSchema,
    IntRangeDomainSchema,
    ParamCatalogItemSchema,
    ParamSpecSchema,
    StringListDomainSchema,
} from "@/gen/lemma/v1/provider_pb";
import type { ParamCatalogItem, ParamSpec } from "@/gen/lemma/v1/provider_pb";

import type { ModelFeatureKey } from "../model-features";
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

it("renders nothing for an empty ParamSpec domain case", () => {
    render(
        <FeatureCard
            entry={{ key: "stream", wire: "stream", vendors: [] }}
            param={{
                spec: create(ParamSpecSchema, { key: "stream" }),
                catalog: create(ParamCatalogItemSchema),
            }}
            onChangeParam={() => {}}
            onUnmount={() => {}}
        />,
    );
    expect(screen.queryByRole("combobox")).toBeNull();
});

it("sets a boolean default or leaves the field unsent", async () => {
    const initial = create(ParamSpecSchema, {
        key: "store",
        domain: { case: "flag", value: create(BoolDomainSchema) },
    });
    const { user, last } = renderParamCard(
        "store",
        "store",
        ["openai"],
        initial,
        create(ParamCatalogItemSchema, { template: initial }),
    );

    await pick(user, "New session default", "false");
    expect(last()?.domain).toMatchObject({
        case: "flag",
        value: { defaultValue: false },
    });
    await pick(user, "New session default", "Not sent");
    expect(last()?.domain).toEqual({
        case: "flag",
        value: create(BoolDomainSchema),
    });
});

it("narrows a choice parameter and drops a default it stops allowing", async () => {
    const template = create(ParamSpecSchema, {
        key: "reasoning_effort",
        domain: {
            case: "choice",
            value: create(EnumDomainSchema, {
                values: ["low", "medium", "high"],
            }),
        },
    });
    const initial = create(ParamSpecSchema, {
        key: "reasoning_effort",
        domain: {
            case: "choice",
            value: create(EnumDomainSchema, {
                values: ["low", "high"],
                defaultValue: "high",
            }),
        },
    });
    const { user, last } = renderParamCard(
        "reasoning_effort",
        "reasoning_effort",
        [],
        initial,
        create(ParamCatalogItemSchema, {
            apiFormat: ApiFormat.OPENAI,
            template,
        }),
    );

    await user.click(checkbox("high"));
    expect(last()?.domain).toEqual({
        case: "choice",
        value: create(EnumDomainSchema, { values: ["low"] }),
    });
    expect(checkbox("low").getAttribute("aria-disabled")).toBe("true");
    await pick(user, "New session default", "low");
    await user.click(checkbox("medium"));
    expect(last()?.domain).toMatchObject({
        case: "choice",
        value: { values: ["low", "medium"], defaultValue: "low" },
    });
});

it("falls back to spec values when catalog choice template is absent", async () => {
    const initial = create(ParamSpecSchema, {
        key: "thinking",
        domain: {
            case: "choice",
            value: create(EnumDomainSchema, {
                values: ["enabled", "disabled"],
            }),
        },
    });
    const { user, last } = renderParamCard(
        "thinking",
        "thinking.type",
        [],
        initial,
        create(ParamCatalogItemSchema),
    );
    await user.click(checkbox("disabled"));
    expect(last()?.domain).toMatchObject({
        case: "choice",
        value: { values: ["enabled"] },
    });
});

it("edits upper-limited and general intRange, floatRange, unbounded seed, and stringList domains", async () => {
    const maxTokTemplate = create(ParamSpecSchema, {
        key: "max_tokens",
        domain: {
            case: "intRange",
            value: create(IntRangeDomainSchema, { min: 1n, max: 32_768n }),
        },
    });
    const maxTok = renderParamCard(
        "max_tokens",
        "max_tokens",
        [],
        maxTokTemplate,
        create(ParamCatalogItemSchema, { template: maxTokTemplate, step: 1 }),
    );
    await maxTok.user.clear(textbox("Upper limit"));
    expect(maxTok.last()?.domain).toEqual({
        case: "intRange",
        value: create(IntRangeDomainSchema, { min: 1n }),
    });
    await maxTok.user.type(textbox("Upper limit"), "8192");
    await maxTok.user.type(textbox("New session default"), "2048");
    expect(maxTok.last()?.domain).toMatchObject({
        case: "intRange",
        value: { min: 1n, max: 8192n, defaultValue: 2048n },
    });
});

it("edits general intRange min/max, floatRange, unbounded seed, and stringList", async () => {
    const budgetTemplate = create(ParamSpecSchema, {
        key: "thinking_budget",
        domain: {
            case: "intRange",
            value: create(IntRangeDomainSchema, { min: -1n, max: 32_768n }),
        },
    });
    const budgetInitial = create(ParamSpecSchema, {
        key: "thinking_budget",
        domain: {
            case: "intRange",
            value: create(IntRangeDomainSchema, { max: 32_768n }),
        },
    });
    const budget = renderParamCard(
        "thinking_budget",
        "thinkingBudget",
        ["legacy"],
        budgetInitial,
        create(ParamCatalogItemSchema, { template: budgetTemplate }),
    );
    expect(screen.getByText("Legacy")).toBeDefined();
    await replace(budget.user, "Minimum", "0");
    await budget.user.clear(textbox("Minimum"));
    expect(budget.last()?.domain).toMatchObject({
        case: "intRange",
        value: { min: -1n },
    });
    await replace(budget.user, "Minimum", "0");
    await replace(budget.user, "Maximum", "4096");
    expect(budget.last()?.domain).toMatchObject({
        case: "intRange",
        value: { min: 0n, max: 4096n },
    });
});

it("edits floatRange, seed, and stop stringList bounds", async () => {
    const tempTemplate = create(ParamSpecSchema, {
        key: "temperature",
        domain: {
            case: "floatRange",
            value: create(FloatRangeDomainSchema, { min: 0, max: 2 }),
        },
    });
    const { unmount } = render(
        <FeatureCard
            entry={{ key: "temperature", wire: "temperature", vendors: [] }}
            param={{
                spec: tempTemplate,
                catalog: create(ParamCatalogItemSchema),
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
        create(ParamCatalogItemSchema, { template: tempTemplate }),
    );
    await temp.user.clear(textbox("Minimum"));
    await temp.user.clear(textbox("Maximum"));
    await temp.user.type(textbox("New session default"), "0.7");
    expect(temp.last()?.domain).toMatchObject({
        case: "floatRange",
        value: { defaultValue: 0.7 },
    });
});

it("edits unbounded seed and stringList maxSequences", async () => {
    const seedSpec = create(ParamSpecSchema, {
        key: "seed",
        domain: { case: "intRange", value: create(IntRangeDomainSchema) },
    });
    const seed = renderParamCard(
        "seed",
        "seed",
        [],
        seedSpec,
        create(ParamCatalogItemSchema),
    );
    await seed.user.type(textbox("New session default"), "42");
    expect(seed.last()?.domain).toMatchObject({
        case: "intRange",
        value: { defaultValue: 42n },
    });
    await seed.user.clear(textbox("New session default"));
    expect(seed.last()?.domain).toEqual({
        case: "intRange",
        value: create(IntRangeDomainSchema),
    });

    const stopSpec = create(ParamSpecSchema, {
        key: "stop",
        domain: {
            case: "stringList",
            value: create(StringListDomainSchema, { maxItems: 4 }),
        },
    });
    const stop = renderParamCard(
        "stop",
        "stop",
        [],
        stopSpec,
        create(ParamCatalogItemSchema),
    );
    await stop.user.clear(textbox("Max sequences"));
    expect(stop.last()?.domain).toMatchObject({
        case: "stringList",
        value: { maxItems: 4 },
    });
    await replace(stop.user, "Max sequences", "2");
    expect(stop.last()?.domain).toMatchObject({
        case: "stringList",
        value: { maxItems: 2 },
    });
});
