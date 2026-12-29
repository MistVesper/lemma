import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import PlusIcon from "lucide-react/icons/plus";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import { TooltipProvider } from "@/ui/primitives/tooltip";

import { SidebarGroupHeader } from "./SidebarGroupHeader";

function Harness({
    tooltip,
    active = false,
    onAction,
}: {
    tooltip?: string | undefined;
    active?: boolean;
    onAction?: (() => void) | undefined;
}) {
    const [open, setOpen] = useState(true);
    return (
        <TooltipProvider delay={0}>
            <SidebarGroupHeader
                label="alpha"
                tooltip={tooltip}
                active={active}
                action={
                    onAction === undefined
                        ? undefined
                        : {
                              label: "New session in alpha",
                              icon: <PlusIcon />,
                              onClick: onAction,
                          }
                }
                open={open}
                onOpenChange={setOpen}
            >
                <p>Session row</p>
            </SidebarGroupHeader>
        </TooltipProvider>
    );
}

it("collapses and expands its children and toggles aria-expanded", async () => {
    const user = userEvent.setup();
    render(<Harness />);
    const toggle = screen.getByRole("button", { name: "alpha" });

    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByText("Session row")).toBeDefined();

    await user.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByText("Session row")).toBeNull();

    await user.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByText("Session row")).toBeDefined();
});

it("marks the label with aria-current when active", () => {
    const { rerender } = render(<Harness active />);
    const toggle = screen.getByRole("button", { name: "alpha" });
    expect(toggle.querySelector('[aria-current="true"]')?.textContent).toBe(
        "alpha",
    );

    rerender(<Harness active={false} />);
    expect(toggle.querySelector('[aria-current="true"]')).toBeNull();
});

it("shows the group tooltip on hover and fires the action button without toggling", async () => {
    const user = userEvent.setup();
    const onAction = vi.fn<() => void>();
    render(
        <Harness
            tooltip="/work/alpha"
            onAction={onAction}
        />,
    );

    const toggle = screen.getByRole("button", { name: "alpha" });
    await user.hover(toggle);
    expect(await screen.findByText("/work/alpha")).toBeDefined();

    const action = screen.getByRole("button", { name: "New session in alpha" });
    await user.hover(action);
    expect(await screen.findByText("New session in alpha")).toBeDefined();
    await user.click(action);

    expect(onAction).toHaveBeenCalledOnce();
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
});
