import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import { Select } from "./Select";

const providers = [
    { value: "openai", label: "OpenAI" },
    { value: "anthropic", label: "Anthropic" },
];

it("displays the selected label and reports picked choices", async () => {
    const user = userEvent.setup();
    const onValueChange = vi.fn<(value: string) => void>();

    function Harness() {
        const [value, setValue] = useState("openai");
        return (
            <Select
                aria-label="Provider"
                items={providers}
                value={value}
                width="full"
                onValueChange={(next) => {
                    setValue(next);
                    onValueChange(next);
                }}
            />
        );
    }

    render(<Harness />);
    const trigger = screen.getByRole("combobox", { name: "Provider" });
    expect(trigger.textContent).toBe("OpenAI");
    expect(trigger.className).toContain("w-full");

    await user.click(trigger);
    await user.click(await screen.findByRole("option", { name: "Anthropic" }));

    expect(onValueChange).toHaveBeenCalledWith("anthropic");
    expect(trigger.textContent).toBe("Anthropic");
});

it("supports an explicit null option in items", async () => {
    const user = userEvent.setup();
    const onValueChange = vi.fn<(value: string | null) => void>();
    const items: { value: string | null; label: string }[] = [
        { value: null, label: "Not sent" },
        { value: "low", label: "low" },
    ];

    render(
        <Select
            aria-label="Effort"
            items={items}
            value="low"
            width="min"
            onValueChange={onValueChange}
        />,
    );
    const trigger = screen.getByRole("combobox", { name: "Effort" });
    expect(trigger.className).toContain("min-w-36");

    await user.click(trigger);
    await user.click(await screen.findByRole("option", { name: "Not sent" }));

    expect(onValueChange).toHaveBeenCalledWith(null);
});

it("shows placeholder when value is null and reports the picked item", async () => {
    const user = userEvent.setup();
    const onValueChange = vi.fn<(value: string) => void>();

    render(
        <Select
            id="model-select"
            items={providers}
            value={null}
            placeholder="No models"
            width="fill"
            aria-invalid
            onValueChange={onValueChange}
        />,
    );
    const trigger = screen.getByRole("combobox");
    expect(trigger.id).toBe("model-select");
    expect(trigger.textContent).toBe("No models");
    expect(trigger.getAttribute("aria-invalid")).toBe("true");
    expect(trigger.className).toContain("flex-1");

    await user.click(trigger);
    await user.click(await screen.findByRole("option", { name: "OpenAI" }));

    expect(onValueChange).toHaveBeenCalledWith("openai");
});
