import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import * as React from "react";
import { expect, it, vi } from "vitest";

import { NumberField } from "./NumberField";

function ClampingField({
    onValueChange,
}: {
    onValueChange: (value: number | null) => void;
}) {
    const [value, setValue] = React.useState<number | null>(0.5);
    return (
        <NumberField
            aria-label="Temperature"
            value={value}
            min={0}
            max={2}
            step={0.1}
            onValueChange={(next) => {
                setValue(next);
                onValueChange(next);
            }}
        />
    );
}

it("shows the value in the requested format", () => {
    const format = { maximumFractionDigits: 0 };
    render(
        <NumberField
            aria-label="Temperature"
            value={1234.5}
            format={format}
            onValueChange={vi.fn<(value: number | null) => void>()}
        />,
    );
    const input = screen.getByRole<HTMLInputElement>("textbox", {
        name: "Temperature",
    });

    expect(input.value).toBe(
        new Intl.NumberFormat(undefined, format).format(1234.5),
    );
});

it("formats ungrouped integers and rounds emitted values when integer is set", async () => {
    const user = userEvent.setup();
    const onValueChange = vi.fn<(value: number | null) => void>();
    const { container } = render(
        <NumberField
            aria-label="Tokens"
            value={131_072}
            integer
            width="md"
            onValueChange={onValueChange}
        />,
    );
    const input = screen.getByRole<HTMLInputElement>("textbox", {
        name: "Tokens",
    });

    expect(input.value).toBe("131072");
    expect(
        container
            .querySelector('[data-slot="number-field"]')
            ?.classList.contains("w-32"),
    ).toBe(true);

    await user.clear(input);
    await user.type(input, "12.6");
    expect(onValueChange.mock.lastCall?.[0]).toBe(13);
});

it("applies the compact width class when width is sm", () => {
    const { container } = render(
        <NumberField
            aria-label="Limit"
            value={10}
            width="sm"
            onValueChange={vi.fn<(value: number | null) => void>()}
        />,
    );

    expect(
        container
            .querySelector('[data-slot="number-field"]')
            ?.classList.contains("w-28"),
    ).toBe(true);
});

it("reports the parsed number for typed input", async () => {
    const user = userEvent.setup();
    const onValueChange = vi.fn<(value: number | null) => void>();
    render(
        <NumberField
            aria-label="Temperature"
            value={null}
            onValueChange={onValueChange}
        />,
    );
    const input = screen.getByRole<HTMLInputElement>("textbox", {
        name: "Temperature",
    });
    expect(input.value).toBe("");

    await user.type(input, "0.7");

    expect(onValueChange.mock.lastCall?.[0]).toBe(0.7);
});

it("reports null when the field is cleared", async () => {
    const user = userEvent.setup();
    const onValueChange = vi.fn<(value: number | null) => void>();
    render(
        <NumberField
            aria-label="Temperature"
            value={0.7}
            onValueChange={onValueChange}
        />,
    );

    await user.clear(
        screen.getByRole<HTMLInputElement>("textbox", { name: "Temperature" }),
    );

    expect(onValueChange.mock.lastCall?.[0]).toBeNull();
});

it("clamps a typed value to the maximum on blur", async () => {
    const user = userEvent.setup();
    const onValueChange = vi.fn<(value: number | null) => void>();
    render(<ClampingField onValueChange={onValueChange} />);
    const input = screen.getByRole<HTMLInputElement>("textbox", {
        name: "Temperature",
    });

    await user.clear(input);
    await user.type(input, "9");
    await user.tab();

    expect(onValueChange.mock.lastCall?.[0]).toBe(2);
    expect(input.value).toBe("2");
});
