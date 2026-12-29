import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import type { ReactNode } from "react";
import { expect, it, vi } from "vitest";

import { Button } from "@/ui/primitives/button";

import { AnchoredPicker } from "./AnchoredPicker";
import type { AnchoredPickerGroup } from "./AnchoredPicker";

function PickerHarness({
    groups,
    onFooter,
    trigger,
    header,
    multiple,
}: {
    groups: AnchoredPickerGroup[];
    onFooter?: () => void;
    trigger?: "button" | "text";
    header?: ReactNode;
    multiple?: boolean;
}) {
    const [open, setOpen] = useState(false);
    return (
        <div>
            <button type="button">Outside</button>
            <AnchoredPicker
                open={open}
                onOpenChange={setOpen}
                header={header}
                multiple={multiple}
                trigger={
                    trigger === "text" ? (
                        "Open Picker"
                    ) : (
                        <Button>Open Picker</Button>
                    )
                }
                searchPlaceholder="Search models"
                emptyText="No matches"
                groups={groups}
                {...(onFooter === undefined
                    ? {}
                    : {
                          footerAction: {
                              label: "Manage providers",
                              onSelect: onFooter,
                          },
                      })}
            />
        </div>
    );
}

it("filters items, supports keyboard navigation and the footer", async () => {
    const user = userEvent.setup();
    const onFirst = vi.fn<() => void>();
    const onSecond = vi.fn<() => void>();
    const onThird = vi.fn<() => void>();
    const onFooter = vi.fn<() => void>();

    const groups: AnchoredPickerGroup[] = [
        {
            id: "g1",
            label: "OpenAI",
            meta: "Responses",
            items: [
                {
                    id: "1",
                    label: "gpt-4o",
                    sublabel: "Fast",
                    mono: true,
                    selected: true,
                    onSelect: onFirst,
                },
                { id: "2", label: "o3-mini", mono: true, onSelect: onSecond },
            ],
        },
        {
            id: "g2",
            items: [{ id: "3", label: "claude-sonnet", onSelect: onThird }],
        },
    ];

    render(
        <PickerHarness
            groups={groups}
            onFooter={onFooter}
        />,
    );

    await user.click(screen.getByRole("button", { name: "Open Picker" }));
    await screen.findByRole("combobox", { name: "Search models" });

    await user.hover(screen.getByRole("option", { name: /o3-mini/u }));
    await user.click(screen.getByRole("combobox", { name: "Search models" }));
    await user.keyboard("{ArrowUp}{ArrowUp}{ArrowDown}{Enter}");
    expect(onFirst).toHaveBeenCalledTimes(1);
    await waitFor(() => {
        expect(screen.queryByRole("listbox")).toBeNull();
    });

    await user.click(screen.getByRole("button", { name: "Open Picker" }));
    const searchAgain = await screen.findByRole("combobox", {
        name: "Search models",
    });
    await user.type(searchAgain, "Fast");
    expect(screen.getAllByRole("option")).toHaveLength(1);

    await user.clear(searchAgain);
    await user.type(searchAgain, "openai");
    expect(
        screen.getAllByRole("option").map(({ textContent }) => textContent),
    ).toEqual(["gpt-4oFast", "o3-mini"]);
    await user.clear(searchAgain);
    await user.type(searchAgain, "RESP");
    expect(
        within(
            screen.getByRole("group", { name: "OpenAI Responses" }),
        ).getAllByRole("option"),
    ).toHaveLength(2);
    expect(screen.queryByRole("option", { name: "claude-sonnet" })).toBeNull();

    await user.clear(searchAgain);
    await user.type(searchAgain, "zzz");
    expect(screen.getByText("No matches")).toBeDefined();
    await user.keyboard("{ArrowDown}{Enter}{Escape}");
    await waitFor(() => {
        expect(screen.queryByRole("listbox")).toBeNull();
    });

    await user.click(screen.getByRole("button", { name: "Open Picker" }));
    await user.click(
        await screen.findByRole("button", { name: "Manage providers" }),
    );
    expect(onFooter).toHaveBeenCalledTimes(1);
});

it("clicks an option directly and closes on outside click", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn<() => void>();
    const groups: AnchoredPickerGroup[] = [
        {
            id: "g1",
            label: "Primary",
            items: [{ id: "1", label: "gpt-4o", onSelect }],
        },
        { id: "g2", items: [{ id: "2", label: "o3-mini", onSelect }] },
        { id: "g3", label: "Anthropic", items: [] },
    ];

    render(
        <PickerHarness
            groups={groups}
            trigger="text"
        />,
    );
    await user.click(screen.getByRole("button", { name: "Open Picker" }));
    await user.click(await screen.findByRole("option", { name: "gpt-4o" }));
    expect(screen.queryByText("Anthropic")).toBeNull();
    expect(onSelect).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Open Picker" }));
    await screen.findByRole("listbox");
    await user.click(screen.getByRole("button", { name: "Outside" }));
    await waitFor(() => {
        expect(screen.queryByRole("listbox")).toBeNull();
    });
    expect(screen.queryAllByRole("combobox")).toHaveLength(0);
});

it("renders header controls whose keys leave the options alone", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn<() => void>();
    const onHeader = vi.fn<() => void>();
    render(
        <PickerHarness
            groups={[
                { id: "g1", items: [{ id: "1", label: "gpt-4o", onSelect }] },
            ]}
            header={
                <button
                    type="button"
                    onClick={onHeader}
                >
                    Effort
                </button>
            }
        />,
    );

    await user.click(screen.getByRole("button", { name: "Open Picker" }));
    (await screen.findByRole("button", { name: "Effort" })).focus();
    await user.keyboard("{ArrowDown}{Enter}");

    expect(onHeader).toHaveBeenCalledOnce();
    expect(onSelect).not.toHaveBeenCalled();
    expect(screen.getByRole("listbox")).toBeDefined();
});

it("keeps focus in the search field and scrolls the active option into view", async () => {
    const user = userEvent.setup();
    const scrollIntoView = vi
        .spyOn(HTMLElement.prototype, "scrollIntoView")
        .mockReturnValue();
    const items = ["alpha", "beta"].map((label) => ({
        id: `/work/${label}`,
        label,
        onSelect: vi.fn<() => void>(),
    }));
    render(<PickerHarness groups={[{ id: "g1", items }]} />);

    await user.click(screen.getByRole("button", { name: "Open Picker" }));
    const search = await screen.findByRole("combobox");
    const beta = screen.getByRole("option", { name: "beta" });
    expect(search.getAttribute("aria-expanded")).toBe("true");
    expect(search.getAttribute("aria-controls")).toBe(
        screen.getByRole("listbox").id,
    );
    expect(beta.tabIndex).toBe(-1);

    await user.keyboard("{ArrowDown}");
    expect(document.activeElement).toBe(search);
    expect(search.getAttribute("aria-activedescendant")).toBe(beta.id);
    expect(scrollIntoView).toHaveBeenLastCalledWith({ block: "nearest" });
    expect(scrollIntoView.mock.contexts.at(-1)).toBe(beta);
    scrollIntoView.mockRestore();
});

it("stays open while several options are chosen", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn<(label: string) => void>();
    const items = ["alpha", "beta"].map((label) => ({
        id: label,
        label,
        onSelect: () => onSelect(label),
    }));
    render(
        <PickerHarness
            multiple
            groups={[{ id: "g1", items }]}
        />,
    );

    await user.click(screen.getByRole("button", { name: "Open Picker" }));
    await user.click(await screen.findByRole("option", { name: "beta" }));
    await user.keyboard("{ArrowUp}{Enter}");
    expect(onSelect.mock.calls).toEqual([["beta"], ["alpha"]]);
    expect(
        screen.getByRole("listbox").getAttribute("aria-multiselectable"),
    ).toBe("true");

    await user.keyboard("{Escape}");
    await waitFor(() => {
        expect(screen.queryByRole("listbox")).toBeNull();
    });
});
