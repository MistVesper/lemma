import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { expect, it } from "vitest";

import { ToggleGroup } from "./toggle-group";

const ITEMS = [
    { value: "all", label: "All" },
    { value: "labeled", label: "Labeled" },
] as const;

function Harness() {
    const [value, setValue] = useState<"all" | "labeled">("all");
    return (
        <ToggleGroup
            aria-label="Filter"
            items={ITEMS}
            value={value}
            onValueChange={setValue}
        />
    );
}

const pressed = () =>
    screen
        .getAllByRole("button", { pressed: true })
        .map((button) => button.textContent);

it("keeps exactly one item pressed", async () => {
    const user = userEvent.setup();
    render(<Harness />);
    expect(pressed()).toEqual(["All"]);

    await user.click(screen.getByRole("button", { name: "All" }));
    expect(pressed()).toEqual(["All"]);

    await user.keyboard("{ArrowRight}{Enter}");
    expect(pressed()).toEqual(["Labeled"]);
});
