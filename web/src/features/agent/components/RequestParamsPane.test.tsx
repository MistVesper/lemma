import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import { requestParams } from "@/features/provider";
import type { ParamState } from "@/features/provider";
import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import { wireModel, wireParamItem } from "@/testing/wire";
import { TooltipProvider } from "@/ui";

import { paneParams } from "../param-surfaces";
import { RequestParamsPane } from "./RequestParamsPane";

const CATALOG: ParamCatalogItem[] = [
    wireParamItem({
        apiFormat: "openai",
        wire: "store",
        surface: "params",
        template: { key: "store", domain: { kind: "bool" } },
    }),
    wireParamItem({
        apiFormat: "openai",
        wire: "tool_choice",
        surface: "params",
        template: {
            key: "tool_choice",
            domain: { kind: "enum", values: ["auto", "required", "none"] },
        },
    }),
    wireParamItem({
        apiFormat: "openai",
        wire: "temperature",
        surface: "params",
        step: 0.1,
        template: {
            key: "temperature",
            domain: { kind: "float_range", min: 0, max: 2 },
        },
    }),
    wireParamItem({
        apiFormat: "openai",
        wire: "max_completion_tokens",
        surface: "params",
        step: 1,
        template: {
            key: "max_completion_tokens",
            domain: { kind: "int_range", min: 1, max: 16384 },
        },
    }),
    wireParamItem({
        apiFormat: "openai",
        wire: "seed",
        surface: "params",
        step: 1,
        template: { key: "seed", domain: { kind: "int_range" } },
    }),
    wireParamItem({
        apiFormat: "openai",
        wire: "stop",
        surface: "params",
        template: {
            key: "stop",
            domain: { kind: "string_list", max_items: 2 },
        },
    }),
    wireParamItem({
        apiFormat: "openai",
        wire: "web_search_options.search_context_size",
        surface: "web",
        template: {
            key: "web_search_context_size",
            domain: { kind: "enum", values: ["high"] },
        },
    }),
];

const chatModel: Model = wireModel({
    id: "m1",
    name: "m1",
    params: [
        { key: "store", domain: { kind: "bool" } },
        {
            key: "tool_choice",
            domain: { kind: "enum", values: ["auto", "required", "none"] },
        },
        { key: "temperature", domain: { kind: "float_range", min: 0, max: 2 } },
        {
            key: "max_completion_tokens",
            domain: { kind: "int_range", min: 1, max: 16384 },
        },
        { key: "seed", domain: { kind: "int_range" } },
        { key: "stop", domain: { kind: "string_list", max_items: 2 } },
        {
            key: "web_search_context_size",
            domain: { kind: "enum", values: ["high"] },
        },
    ],
});

function renderPane(model: Model = chatModel) {
    const onChange = vi.fn<(name: string, state: ParamState) => void>();

    function Harness() {
        const [stored, setStored] = useState<Record<string, ParamState>>({});
        return (
            <TooltipProvider>
                <RequestParamsPane
                    params={paneParams(
                        requestParams(model, "openai", CATALOG, stored),
                        "builtin",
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

it("switches bool, choice, and float parameters on and off and shows wire names on hover", async () => {
    const { user, onChange } = renderPane();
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
    expect(onChange).toHaveBeenLastCalledWith("tool_choice", {
        kind: "choice",
        on: true,
        value: "required",
    });
    expect(
        screen.getByRole("switch", { name: "Search context size" }),
    ).toBeDefined();

    await toggle(user, "Temperature");
    fireEvent.keyDown(screen.getByRole("slider", { name: "Temperature" }), {
        key: "ArrowRight",
    });
    expect(onChange).toHaveBeenLastCalledWith("temperature", {
        kind: "float",
        on: true,
        value: 0.1,
    });
    await user.tripleClick(textbox("Temperature"));
    await user.keyboard("0.5");
    await toggle(user, "Temperature");
    expect(onChange).toHaveBeenLastCalledWith("temperature", {
        kind: "float",
        on: false,
        value: 0.5,
    });
    expect(screen.queryByRole("slider", { name: "Temperature" })).toBeNull();

    await user.hover(screen.getByRole("button", { name: "About Temperature" }));
    expect(await screen.findByText("temperature")).toBeDefined();
});

it("renders bounded integer sliders and unbounded integer inputs", async () => {
    const { user, onChange } = renderPane();

    await toggle(user, "Max completion tokens");
    expect(
        screen.getByRole("slider", { name: "Max completion tokens" }),
    ).toBeDefined();

    await toggle(user, "Seed");
    expect(screen.queryByRole("slider", { name: "Seed" })).toBeNull();
    await user.tripleClick(textbox("Seed"));
    await user.keyboard("42");
    expect(onChange).toHaveBeenLastCalledWith("seed", {
        kind: "int",
        on: true,
        value: 42,
    });
    const calls = onChange.mock.calls.length;
    await user.clear(textbox("Seed"));
    expect(onChange).toHaveBeenCalledTimes(calls);
});

it("adds distinct stop strings up to the cap, guards IME Enter, and removes them", async () => {
    const { user, onChange } = renderPane();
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
