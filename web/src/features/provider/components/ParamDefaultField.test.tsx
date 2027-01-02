import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import type { ParamSpec } from "@/gen/wire/ParamSpec";
import { wireParamItem } from "@/testing/wire";

import { ParamDefaultField } from "./ParamDefaultField";

function renderField(initial: ParamSpec, template = initial) {
    const onChange = vi.fn<(spec: ParamSpec) => void>();

    function Harness() {
        const [spec, setSpec] = useState(initial);
        return (
            <ParamDefaultField
                spec={spec}
                catalog={wireParamItem({ template })}
                onChange={(next) => {
                    setSpec(next);
                    onChange(next);
                }}
            />
        );
    }

    render(<Harness />);
    return {
        user: userEvent.setup(),
        last: () => onChange.mock.lastCall?.[0].domain,
    };
}

const pick = async (user: UserEvent, option: string) => {
    await user.click(screen.getByRole("combobox", { name: "Default" }));
    await user.click(await screen.findByRole("option", { name: option }));
};

const textbox = (name: string) =>
    screen.getByRole<HTMLInputElement>("textbox", { name });

const replace = async (user: UserEvent, name: string, text: string) => {
    await user.tripleClick(textbox(name));
    await user.keyboard(text);
};

const openBounds = async (user: UserEvent, summary: string) => {
    await user.click(
        screen.getByRole("button", { name: `Allowed range ${summary}` }),
    );
    await screen.findByRole("dialog", { name: "Allowed range" });
};

it("sets a boolean default or leaves the field unsent", async () => {
    const { user, last } = renderField({
        key: "store",
        domain: { kind: "bool" },
    });

    await pick(user, "Off false");
    expect(last()).toEqual({ kind: "bool", default_value: false });
    await pick(user, "Not sent");
    expect(last()).toEqual({ kind: "bool" });
});

it("drops and offers options, and unsets a default that is no longer offered", async () => {
    const { user, last } = renderField(
        {
            key: "reasoning_effort",
            domain: {
                kind: "enum",
                values: ["low", "high"],
                default_value: "high",
            },
        },
        {
            key: "reasoning_effort",
            domain: { kind: "enum", values: ["low", "medium", "high"] },
        },
    );

    await user.click(screen.getByRole("button", { name: "Default high" }));
    expect(await screen.findByText("Custom options")).toBeDefined();
    await user.click(screen.getByRole("menuitem", { name: "Remove high" }));
    expect(last()).toEqual({ kind: "enum", values: ["low"] });
    expect(
        screen
            .getByRole("menuitem", { name: "Remove low" })
            .getAttribute("aria-disabled"),
    ).toBe("true");
    await user.click(screen.getByRole("menuitem", { name: "Add medium" }));
    expect(last()).toEqual({ kind: "enum", values: ["low", "medium"] });
    await user.click(screen.getByRole("menuitemradio", { name: "low" }));
    expect(last()).toEqual({
        kind: "enum",
        values: ["low", "medium"],
        default_value: "low",
    });
    await user.click(screen.getByRole("button", { name: "Default low" }));
    await user.click(
        await screen.findByRole("menuitemradio", { name: "Not sent" }),
    );
    expect(last()).toEqual({ kind: "enum", values: ["low", "medium"] });
});

it("edits the default of a count inline and its upper limit in a popover", async () => {
    const { user, last } = renderField({
        key: "max_tokens",
        domain: { kind: "int_range", min: 1, max: 32_768 },
    });

    expect(screen.getAllByRole("textbox")).toHaveLength(1);
    await user.type(textbox("Default"), "2048");
    await openBounds(user, "≤32K");
    expect(screen.queryByRole("textbox", { name: "Minimum" })).toBeNull();
    await user.clear(textbox("Upper limit"));
    expect(last()).toEqual({ kind: "int_range", min: 1, default_value: 2048 });
    await user.type(textbox("Upper limit"), "8192");
    expect(last()).toEqual({
        kind: "int_range",
        min: 1,
        max: 8192,
        default_value: 2048,
    });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    const trigger = screen.getByRole("button", { name: "Allowed range ≤8192" });
    expect(document.activeElement).toBe(trigger);
});

it("edits both bounds of an integer range and restores the catalog minimum", async () => {
    const { user, last } = renderField({
        key: "thinking_budget",
        domain: { kind: "int_range", min: -1, max: 32_768 },
    });

    await openBounds(user, "-1–32K");
    await replace(user, "Minimum", "0");
    expect(last()).toMatchObject({ min: 0 });
    await user.clear(textbox("Minimum"));
    expect(last()).toMatchObject({ min: -1 });
    await replace(user, "Maximum", "4096");
    expect(last()).toEqual({ kind: "int_range", min: -1, max: 4096 });
});

it("keeps the bounds of a float range when a field is cleared", async () => {
    const { user, last } = renderField({
        key: "temperature",
        domain: { kind: "float_range", min: 0, max: 2 },
    });

    await user.type(textbox("Default"), "0.7");
    await openBounds(user, "0–2");
    await user.clear(textbox("Minimum"));
    await user.clear(textbox("Maximum"));
    expect(last()).toEqual({
        kind: "float_range",
        min: 0,
        max: 2,
        default_value: 0.7,
    });
});

it.each([
    [{ min: 1 }, "No limit"],
    [{ min: 1024 }, "≥1024"],
    [{ min: 1024, max: 32_000 }, "1024–32K"],
])("summarizes the bounds %o as %s", (bounds, summary) => {
    renderField({
        key: "thinking_budget_tokens",
        domain: { kind: "int_range", ...bounds },
    });

    expect(
        screen.getByRole("button", { name: `Allowed range ${summary}` }),
    ).toBeDefined();
});

it("shows no bounds for an unbounded integer", async () => {
    const { user, last } = renderField({
        key: "seed",
        domain: { kind: "int_range" },
    });

    expect(screen.getAllByRole("textbox")).toHaveLength(1);
    expect(screen.queryByRole("button")).toBeNull();
    await user.type(textbox("Default"), "42");
    expect(last()).toEqual({ kind: "int_range", default_value: 42 });
    await user.clear(textbox("Default"));
    expect(last()).toEqual({ kind: "int_range" });
});

it("edits the length of a string list and keeps it when cleared", async () => {
    const { user, last } = renderField({
        key: "stop",
        domain: { kind: "string_list", max_items: 4 },
    });

    await user.clear(textbox("Max sequences"));
    expect(last()).toEqual({ kind: "string_list", max_items: 4 });
    await replace(user, "Max sequences", "2");
    expect(last()).toEqual({ kind: "string_list", max_items: 2 });
});
