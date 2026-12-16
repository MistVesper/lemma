import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";

import { TooltipProvider } from "@/ui/primitives/tooltip";

import { CopyButton } from "./CopyButton";

it("copies its text and names itself copied for a moment", async () => {
    const user = userEvent.setup();
    render(
        <TooltipProvider>
            <CopyButton
                text="Use **bold**"
                label="Copy"
                copiedLabel="Copied"
                failedLabel="Copy failed"
            />
        </TooltipProvider>,
    );

    await user.click(screen.getByRole("button", { name: "Copy" }));

    expect(await navigator.clipboard.readText()).toBe("Use **bold**");
    expect(await screen.findByRole("button", { name: "Copied" })).toBeDefined();
});
