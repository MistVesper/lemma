import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import {
    DropdownMenu,
    DropdownMenuCheckboxItem,
    DropdownMenuContent,
    DropdownMenuGroup,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuRadioGroup,
    DropdownMenuRadioItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from "./dropdown-menu";

it("opens the menu and runs an item's action", async () => {
    const user = userEvent.setup();
    const onRename = vi.fn<() => void>();
    const onDelete = vi.fn<() => void>();
    render(
        <DropdownMenu>
            <DropdownMenuTrigger>Actions</DropdownMenuTrigger>
            <DropdownMenuContent>
                <DropdownMenuItem onClick={onRename}>Rename</DropdownMenuItem>
                <DropdownMenuItem
                    variant="destructive"
                    onClick={onDelete}
                >
                    Delete
                </DropdownMenuItem>
            </DropdownMenuContent>
        </DropdownMenu>,
    );

    await user.click(screen.getByRole("button", { name: "Actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Rename" }));
    expect(onRename).toHaveBeenCalledOnce();

    await user.click(screen.getByRole("button", { name: "Actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
    expect(onDelete).toHaveBeenCalledOnce();
});

it("picks one radio item and toggles a checkbox item", async () => {
    const user = userEvent.setup();
    const onPick = vi.fn<(value: string) => void>();
    const onToggle = vi.fn<(checked: boolean) => void>();
    render(
        <DropdownMenu>
            <DropdownMenuTrigger>Options</DropdownMenuTrigger>
            <DropdownMenuContent>
                <DropdownMenuGroup>
                    <DropdownMenuLabel>Search</DropdownMenuLabel>
                    <DropdownMenuRadioGroup
                        value="off"
                        onValueChange={onPick}
                    >
                        <DropdownMenuRadioItem value="off">
                            Off
                        </DropdownMenuRadioItem>
                        <DropdownMenuRadioItem value="web">
                            Web
                        </DropdownMenuRadioItem>
                    </DropdownMenuRadioGroup>
                </DropdownMenuGroup>
                <DropdownMenuSeparator />
                <DropdownMenuCheckboxItem
                    checked
                    onCheckedChange={onToggle}
                >
                    Panel
                </DropdownMenuCheckboxItem>
            </DropdownMenuContent>
        </DropdownMenu>,
    );

    await user.click(screen.getByRole("button", { name: "Options" }));
    expect(
        (await screen.findByRole("group", { name: "Search" })).textContent,
    ).toContain("Off");
    expect(
        screen
            .getByRole("menuitemradio", { name: "Off" })
            .getAttribute("aria-checked"),
    ).toBe("true");
    expect(screen.getByRole("separator")).toBeDefined();

    await user.click(screen.getByRole("menuitemradio", { name: "Web" }));
    expect(onPick).toHaveBeenCalledWith("web", expect.anything());

    await user.click(screen.getByRole("menuitemcheckbox", { name: "Panel" }));
    expect(onToggle).toHaveBeenCalledWith(false, expect.anything());
});
