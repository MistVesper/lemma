import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuTrigger,
} from "@/ui/primitives/dropdown-menu";
import { TooltipProvider } from "@/ui/primitives/tooltip";

import { IconButton } from "./IconButton";

it("names itself by its label and shows the label on hover", async () => {
    const user = userEvent.setup();
    const onClick = vi.fn<() => void>();
    render(
        <TooltipProvider delay={0}>
            <IconButton
                label="Edit model"
                onClick={onClick}
            >
                <svg />
            </IconButton>
        </TooltipProvider>,
    );
    const button = screen.getByRole("button", { name: "Edit model" });

    await user.hover(button);
    expect(await screen.findByText("Edit model")).toBeDefined();
    await user.click(button);
    expect(onClick).toHaveBeenCalledOnce();
});

it("opens the menu it is the trigger of and takes focus back", async () => {
    const user = userEvent.setup();
    render(
        <TooltipProvider delay={0}>
            <DropdownMenu>
                <DropdownMenuTrigger
                    render={
                        <IconButton label="More options">
                            <svg />
                        </IconButton>
                    }
                />
                <DropdownMenuContent>
                    <DropdownMenuItem>Rename</DropdownMenuItem>
                </DropdownMenuContent>
            </DropdownMenu>
        </TooltipProvider>,
    );
    const trigger = screen.getByRole("button", { name: "More options" });
    expect(trigger.getAttribute("aria-haspopup")).toBe("menu");

    await user.click(trigger);
    await user.click(await screen.findByRole("menuitem", { name: "Rename" }));

    expect(screen.queryByRole("menu")).toBeNull();
    expect(document.activeElement).toBe(trigger);
});
