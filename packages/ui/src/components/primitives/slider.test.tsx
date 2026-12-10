import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import { Slider } from "./slider";

it("shows the labelled value and reports a keyboard step", async () => {
    const user = userEvent.setup();
    const onValueChange = vi.fn<(value: number | readonly number[]) => void>();
    render(
        <Slider
            aria-label="Temperature"
            value={0.5}
            min={0}
            max={1}
            step={0.1}
            onValueChange={onValueChange}
        />,
    );
    const slider = screen.getByRole("slider", { name: "Temperature" });
    expect(slider.getAttribute("aria-valuenow")).toBe("0.5");

    await user.tab();
    await user.keyboard("{ArrowRight}");

    expect(onValueChange.mock.calls[0]?.[0]).toBe(0.6);
});

it("renders one labelled thumb per value of a range", () => {
    render(
        <Slider
            aria-label="Context window"
            defaultValue={[0.2, 0.8]}
            min={0}
            max={1}
            step={0.1}
        />,
    );

    expect(
        screen.getAllByRole("slider", { name: "Context window" }),
    ).toHaveLength(2);
});
