import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import { Tabs, TabsList, TabsPanel, TabsTab } from "./tabs";

function Harness({ items }: { items: readonly string[] }) {
    const [active, setActive] = useState("One");
    return (
        <Tabs
            value={active}
            onValueChange={(next: string) => setActive(next)}
        >
            <TabsList aria-label="Views">
                {items.map((item) => (
                    <TabsTab
                        key={item}
                        value={item}
                        entering={item === "Three"}
                    >
                        {item}
                    </TabsTab>
                ))}
            </TabsList>
            <TabsPanel value={active}>{`Content ${active}`}</TabsPanel>
        </Tabs>
    );
}

it("shows the panel of the picked tab and moves between tabs by keyboard", async () => {
    const user = userEvent.setup();
    render(<Harness items={["One", "Two"]} />);

    expect(screen.getByRole("tablist", { name: "Views" })).toBeDefined();
    expect(screen.getByRole("tabpanel", { name: "One" }).textContent).toBe(
        "Content One",
    );

    await user.click(screen.getByRole("tab", { name: "Two" }));
    expect(
        screen.getByRole("tab", { name: "Two", selected: true }),
    ).toBeDefined();
    expect(screen.getByRole("tabpanel", { name: "Two" }).textContent).toBe(
        "Content Two",
    );

    await user.keyboard("{ArrowLeft}{Enter}");
    expect(
        screen.getByRole("tab", { name: "One", selected: true }),
    ).toBeDefined();
});

it("scrolls only a tab that was just added into view", () => {
    const scrollIntoView = vi
        .spyOn(HTMLElement.prototype, "scrollIntoView")
        .mockReturnValue();
    const { rerender } = render(<Harness items={["One", "Two"]} />);
    expect(scrollIntoView).not.toHaveBeenCalled();

    rerender(<Harness items={["One", "Two", "Three"]} />);
    expect(scrollIntoView.mock.contexts).toEqual([
        screen.getByRole("tab", { name: "Three" }),
    ]);
    scrollIntoView.mockRestore();
});
