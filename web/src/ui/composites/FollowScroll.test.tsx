import { act, render, renderHook, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createContext, useContext, useMemo, useRef } from "react";
import type { ComponentProps, ReactNode, RefObject } from "react";
import { afterEach, expect, it, vi } from "vitest";

import { useFollowScroll } from "@/ui/hooks/useFollowScroll";
import { TooltipProvider } from "@/ui/primitives/tooltip";

import { FollowScroll } from "./FollowScroll";

interface MockStickContextValue {
    scrollRef: RefObject<HTMLDivElement | null>;
    contentRef: RefObject<HTMLDivElement | null>;
    isAtBottom: boolean;
    scrollToBottom: (animation?: unknown) => Promise<boolean>;
}

const mockStick = vi.hoisted(() => ({
    isAtBottom: true,
    scrollToBottom: vi.fn<(animation?: unknown) => Promise<boolean>>(() =>
        Promise.resolve(true),
    ),
    reducedMotion: false,
}));

const StickContext = createContext<MockStickContextValue | null>(null);

function MockStickToBottom({
    children,
    initial: _initial,
    resize: _resize,
    ...props
}: ComponentProps<"div"> & {
    initial?: unknown;
    resize?: unknown;
    children?: ReactNode;
}) {
    const scrollRef = useRef<HTMLDivElement>(null);
    const contentRef = useRef<HTMLDivElement>(null);
    const isAtBottom = mockStick.isAtBottom;
    const value = useMemo(
        () => ({
            scrollRef,
            contentRef,
            isAtBottom,
            scrollToBottom: mockStick.scrollToBottom,
        }),
        [isAtBottom],
    );
    return (
        <StickContext.Provider value={value}>
            <div {...props}>{children}</div>
        </StickContext.Provider>
    );
}

function useMockStickContext(): MockStickContextValue {
    const ctx = useContext(StickContext);
    if (ctx === null) {
        throw new Error("missing StickToBottom");
    }
    return ctx;
}

vi.mock("use-stick-to-bottom", () => ({
    StickToBottom: MockStickToBottom,
    useStickToBottomContext: useMockStickContext,
}));

const motionListeners = new Set<() => void>();

function installMatchMediaMock() {
    const baseMatchMedia = window.matchMedia.bind(window);
    vi.spyOn(window, "matchMedia").mockImplementation((query: string) => {
        const mql = baseMatchMedia(query);
        Object.defineProperty(mql, "matches", {
            configurable: true,
            get: () => mockStick.reducedMotion,
        });
        vi.spyOn(mql, "addEventListener").mockImplementation((_type, cb) => {
            if (typeof cb === "function") {
                motionListeners.add(() => cb(new Event("change")));
            }
        });
        vi.spyOn(mql, "removeEventListener").mockImplementation(() => {
            motionListeners.clear();
        });
        return mql;
    });
}

afterEach(() => {
    mockStick.isAtBottom = true;
    mockStick.reducedMotion = false;
    mockStick.scrollToBottom.mockClear();
    motionListeners.clear();
    vi.restoreAllMocks();
});

function JumpButton({ selector }: { selector: string }) {
    const { scrollIntoView } = useFollowScroll();
    return (
        <button
            type="button"
            onClick={() => scrollIntoView(selector)}
        >
            Jump
        </button>
    );
}

function Log({ followTrigger }: { followTrigger: string }) {
    return (
        <TooltipProvider>
            <FollowScroll
                followTrigger={followTrigger}
                scrollToBottomLabel="Scroll to latest"
                overlay={<JumpButton selector='[data-turn-id="t2"]' />}
            >
                <div>Question 1</div>
                <div data-turn-id="t2">Question 2</div>
            </FollowScroll>
        </TooltipProvider>
    );
}

it("follows the trigger, scrolls to turns, and reacts to reduced motion", async () => {
    installMatchMediaMock();
    const user = userEvent.setup();
    const scrollIntoView = vi.fn<(arg?: ScrollIntoViewOptions) => void>();
    HTMLElement.prototype.scrollIntoView = scrollIntoView;
    mockStick.isAtBottom = false;
    const { rerender } = render(<Log followTrigger="t1" />);
    expect(screen.getByRole("log")).toBeDefined();

    await user.click(screen.getByRole("button", { name: "Scroll to latest" }));
    expect(mockStick.scrollToBottom).toHaveBeenCalledWith("smooth");

    await user.click(screen.getByRole("button", { name: "Jump" }));
    expect(scrollIntoView).toHaveBeenCalledWith({
        behavior: "smooth",
        block: "start",
    });
    expect(scrollIntoView.mock.contexts.at(-1)).toBe(
        screen.getByText("Question 2"),
    );

    act(() => {
        mockStick.reducedMotion = true;
        for (const listener of motionListeners) {
            listener();
        }
    });
    mockStick.isAtBottom = true;
    rerender(<Log followTrigger="t2" />);
    expect(mockStick.scrollToBottom).toHaveBeenLastCalledWith("instant");
    expect(
        screen.queryByRole("button", { name: "Scroll to latest" }),
    ).toBeNull();
});

it("rejects useFollowScroll outside a FollowScroll", () => {
    vi.spyOn(console, "error").mockImplementation(() => {});

    expect(() => renderHook(() => useFollowScroll())).toThrow(
        "useFollowScroll is called outside a FollowScroll",
    );
});
