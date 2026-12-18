import {
    act,
    fireEvent,
    render,
    renderHook,
    screen,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createContext, useContext, useMemo, useRef } from "react";
import type { ComponentProps, ReactNode, RefObject } from "react";
import { afterEach, expect, it, vi } from "vitest";

import { TooltipProvider } from "@/ui/primitives/tooltip";

import { FollowScroll } from "./FollowScroll";
import { useFollowScroll } from "./useFollowScroll";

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

function requireElement(parent: HTMLElement, selector: string): HTMLElement {
    const element = parent.querySelector(selector);
    if (!(element instanceof HTMLElement)) {
        throw new TypeError(`Missing element: ${selector}`);
    }
    return element;
}

function rect(top: number): DOMRect {
    return {
        top,
        bottom: top + 40,
        left: 0,
        right: 680,
        width: 680,
        height: 40,
        x: 0,
        y: top,
        toJSON: () => ({}),
    };
}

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
                <div data-follow-sticky="">Question 1</div>
                <div data-turn-id="t2">Question 2</div>
            </FollowScroll>
        </TooltipProvider>
    );
}

it("follows the trigger, coalesces scroll reads in rAF, shades stuck headers, and reacts to reduced motion", async () => {
    installMatchMediaMock();
    const rafQueue: FrameRequestCallback[] = [];
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((cb) => {
        rafQueue.push(cb);
        return rafQueue.length;
    });
    const cancelSpy = vi
        .spyOn(window, "cancelAnimationFrame")
        .mockImplementation(() => {});

    const user = userEvent.setup();
    const scrollIntoView = vi.fn<(arg?: ScrollIntoViewOptions) => void>();
    HTMLElement.prototype.scrollIntoView = scrollIntoView;
    mockStick.isAtBottom = false;
    const { container, rerender, unmount } = render(<Log followTrigger="t1" />);
    expect(screen.getByRole("log")).toBeDefined();

    await user.click(screen.getByRole("button", { name: "Scroll to latest" }));
    expect(mockStick.scrollToBottom).toHaveBeenCalledWith("smooth");

    const scroller = requireElement(container, '[data-slot="follow-scroll"]');
    const sticky = requireElement(container, "[data-follow-sticky]");
    vi.spyOn(scroller, "getBoundingClientRect").mockReturnValue(rect(0));
    vi.spyOn(sticky, "getBoundingClientRect").mockReturnValue(rect(5));
    Object.defineProperty(scroller, "scrollTop", {
        value: 120,
        configurable: true,
    });
    rafQueue.length = 0;
    fireEvent.scroll(scroller);
    fireEvent.scroll(scroller);
    expect(rafQueue).toHaveLength(1);
    act(() => {
        for (const cb of rafQueue.splice(0)) {
            cb(16);
        }
    });
    const shade = requireElement(
        container,
        '[data-slot="follow-scroll-shade"]',
    );
    expect(shade.dataset.stuck).toBe("");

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

    fireEvent.scroll(scroller);
    unmount();
    expect(cancelSpy).toHaveBeenCalled();
});

it("rejects useFollowScroll outside a FollowScroll", () => {
    vi.spyOn(console, "error").mockImplementation(() => {});

    expect(() => renderHook(() => useFollowScroll())).toThrow(
        "useFollowScroll is called outside a FollowScroll",
    );
});
