import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import { Disclosure } from "./Disclosure";

function Harness() {
    const [open, setOpen] = useState(false);
    return (
        <Disclosure
            label="Custom endpoint paths"
            meta="2 set"
            open={open}
            onOpenChange={setOpen}
        >
            <input aria-label="Request path" />
        </Disclosure>
    );
}

it("reveals its children from the keyboard and removes them again", async () => {
    const user = userEvent.setup();
    render(<Harness />);
    const trigger = screen.getByRole("button", {
        name: /Custom endpoint paths\s*2 set/u,
    });
    expect(screen.queryByRole("textbox")).toBeNull();

    await user.tab();
    await user.keyboard("{Enter}");
    expect(trigger.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByRole("textbox", { name: "Request path" })).toBeDefined();

    await user.keyboard("{Enter}");
    expect(trigger.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByRole("textbox")).toBeNull();
});

it("keeps an inline action usable beside the trigger while collapsed", async () => {
    const user = userEvent.setup();
    const onAction = vi.fn<() => void>();
    render(
        <Disclosure
            label="Show details"
            open={false}
            onOpenChange={() => {}}
            action={
                <button
                    type="button"
                    onClick={onAction}
                >
                    Copy details
                </button>
            }
        >
            <p>Diagnostic detail</p>
        </Disclosure>,
    );

    expect(screen.queryByText("Diagnostic detail")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Copy details" }));
    expect(onAction).toHaveBeenCalledOnce();
});
