import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { TooltipProvider } from "@/ui/primitives/tooltip";

import { TruncatedText } from "./TruncatedText";

const observers = new Set<() => void>();

class ManualResizeObserver {
    readonly #notify: () => void;

    constructor(notify: () => void) {
        this.#notify = notify;
    }

    observe() {
        observers.add(this.#notify);
    }

    disconnect() {
        observers.delete(this.#notify);
    }
}

const layOut = (contentWidth: number) => {
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(100);
    vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(
        contentWidth,
    );
    act(() => {
        for (const notify of observers) {
            notify();
        }
    });
};

beforeEach(() => {
    vi.stubGlobal("ResizeObserver", ManualResizeObserver);
});

afterEach(() => {
    observers.clear();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
});

it("takes focus and shows the whole text only while it does not fit", async () => {
    const user = userEvent.setup();
    const { unmount } = render(
        <TooltipProvider delay={0}>
            <TruncatedText>A long provider name</TruncatedText>
        </TooltipProvider>,
    );

    layOut(100);
    await user.tab();
    await user.hover(screen.getByText("A long provider name"));
    expect(screen.getAllByText("A long provider name")).toHaveLength(1);
    expect(document.activeElement).toBe(document.body);
    await user.unhover(screen.getByText("A long provider name"));

    layOut(180);
    await user.tab();
    expect(document.activeElement?.textContent).toBe("A long provider name");
    expect(await screen.findAllByText("A long provider name")).toHaveLength(2);

    unmount();
    expect(observers.size).toBe(0);
});
