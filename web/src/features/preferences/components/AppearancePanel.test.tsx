import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ThemeProvider } from "next-themes";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { i18n } from "@/i18n";

import { isThemePreference, THEME_STORAGE_KEY } from "../theme";
import { AppearancePanel } from "./AppearancePanel";

const renderPanel = () =>
    render(
        <ThemeProvider
            attribute="class"
            storageKey={THEME_STORAGE_KEY}
            scriptProps={{ type: "application/json" }}
        >
            <AppearancePanel />
        </ThemeProvider>,
    );

const tile = (name: string) =>
    screen.getByRole<HTMLInputElement>("radio", { name });

const checked = (name: string) => tile(name).checked;

const shown = (selectName: string) =>
    screen.getByRole("combobox", { name: selectName }).textContent;

beforeEach(() => {
    localStorage.clear();
    document.documentElement.className = "";
});

afterEach(async () => {
    vi.restoreAllMocks();
    document.documentElement.classList.remove("theme-transition");
    await i18n.changeLanguage("en");
});

function mockAnimationFrames() {
    let nextId = 1;
    const frames = new Map<number, FrameRequestCallback>();
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((cb) => {
        const id = nextId++;
        frames.set(id, cb);
        return id;
    });
    vi.spyOn(window, "cancelAnimationFrame").mockImplementation((id) => {
        frames.delete(id);
    });
    return {
        flush: () => {
            const pending = [...frames.values()];
            frames.clear();
            for (const cb of pending) {
                cb(0);
            }
        },
        pendingCount: () => frames.size,
    };
}

function runningAnimation(): Animation {
    const animation = new Animation(
        new KeyframeEffect(
            document.documentElement,
            [{ opacity: 1 }, { opacity: 0 }],
            { duration: 60_000 },
        ),
    );
    animation.play();
    return animation;
}

it("renders the appearance heading, all three theme tiles, and the language select", () => {
    renderPanel();

    expect(
        screen.getByRole("heading", { level: 1, name: "Appearance" }),
    ).toBeDefined();
    expect(
        screen.queryByRole("heading", { level: 2, name: "Appearance" }),
    ).toBeNull();
    const group = screen.getByRole("group", { name: "Theme" });
    expect(
        ["Light", "Dark", "System"].map(
            (name) =>
                within(group).getByRole<HTMLInputElement>("radio", { name })
                    .checked,
        ),
    ).toEqual([false, false, true]);
    expect(shown("Language")).toBe("System");
});

it("falls back to system when the theme preference is unknown or undefined", () => {
    expect(isThemePreference(undefined)).toBe(false);
    localStorage.setItem(THEME_STORAGE_KEY, "sepia");
    renderPanel();

    expect(["Light", "Dark", "System"].map(checked)).toEqual([
        false,
        false,
        true,
    ]);
});

it("selects a theme by click and by keyboard", async () => {
    const user = userEvent.setup();
    renderPanel();

    await user.click(tile("Light"));
    expect(checked("Light")).toBe(true);
    expect(localStorage.getItem(THEME_STORAGE_KEY)).toBe("light");

    tile("Light").focus();
    await user.keyboard("{ArrowRight}");
    expect(checked("Dark")).toBe(true);
    expect(localStorage.getItem(THEME_STORAGE_KEY)).toBe("dark");

    await user.keyboard("{ArrowRight}");
    expect(checked("System")).toBe(true);
    expect(localStorage.getItem(THEME_STORAGE_KEY)).toBe("system");
});

it("adds and removes the theme-transition class across rapid theme switches", async () => {
    const raf = mockAnimationFrames();
    const first = runningAnimation();
    const second = runningAnimation();
    const getAnimations = vi
        .spyOn(document.documentElement, "getAnimations")
        .mockReturnValueOnce([first])
        .mockReturnValueOnce([second]);
    renderPanel();

    fireEvent.click(tile("Dark"));
    expect(
        document.documentElement.classList.contains("theme-transition"),
    ).toBe(true);
    expect(localStorage.getItem(THEME_STORAGE_KEY)).toBe("dark");

    raf.flush();
    expect(getAnimations).toHaveBeenCalledWith({ subtree: true });
    expect(
        document.documentElement.classList.contains("theme-transition"),
    ).toBe(true);

    fireEvent.click(tile("Light"));
    fireEvent.click(tile("System"));
    expect(raf.pendingCount()).toBe(1);
    expect(localStorage.getItem(THEME_STORAGE_KEY)).toBe("system");

    raf.flush();
    expect(getAnimations).toHaveBeenCalledTimes(2);

    await act(async () => {
        first.finish();
        await Promise.allSettled([first.finished]);
        await Promise.resolve();
    });
    expect(
        document.documentElement.classList.contains("theme-transition"),
    ).toBe(true);

    await act(async () => {
        second.finish();
        await Promise.allSettled([second.finished]);
        await Promise.resolve();
    });
    expect(
        document.documentElement.classList.contains("theme-transition"),
    ).toBe(false);
});

it("removes the theme-transition class immediately when no animations run", () => {
    const raf = mockAnimationFrames();
    vi.spyOn(document.documentElement, "getAnimations").mockReturnValue([]);
    renderPanel();

    fireEvent.click(tile("Dark"));
    expect(
        document.documentElement.classList.contains("theme-transition"),
    ).toBe(true);

    raf.flush();
    expect(
        document.documentElement.classList.contains("theme-transition"),
    ).toBe(false);
});

it("removes the theme-transition class when unmounted mid-transition", async () => {
    const raf = mockAnimationFrames();
    const pending = runningAnimation();
    vi.spyOn(document.documentElement, "getAnimations").mockReturnValue([
        pending,
    ]);
    const first = renderPanel();

    fireEvent.click(tile("Dark"));
    expect(raf.pendingCount()).toBe(1);
    first.unmount();
    expect(raf.pendingCount()).toBe(0);
    expect(
        document.documentElement.classList.contains("theme-transition"),
    ).toBe(false);

    const second = renderPanel();
    fireEvent.click(tile("Light"));
    raf.flush();
    expect(
        document.documentElement.classList.contains("theme-transition"),
    ).toBe(true);

    second.unmount();
    expect(
        document.documentElement.classList.contains("theme-transition"),
    ).toBe(false);
    await act(async () => {
        pending.finish();
        await Promise.allSettled([pending.finished]);
        await Promise.resolve();
    });
    expect(
        document.documentElement.classList.contains("theme-transition"),
    ).toBe(false);
});

it("switches the interface language and returns to the system language", async () => {
    const user = userEvent.setup();
    renderPanel();
    const pick = async (selectName: string, option: string) => {
        await user.click(screen.getByRole("combobox", { name: selectName }));
        await user.click(await screen.findByRole("option", { name: option }));
    };

    expect(shown("Language")).toBe("System");
    expect(localStorage.getItem("lemma.lang")).toBeNull();

    await pick("Language", "中文");
    expect(i18n.language).toBe("zh");
    expect(localStorage.getItem("lemma.lang")).toBe("zh");
    expect(shown("语言")).toBe("中文");

    await pick("语言", "English");
    expect(i18n.language).toBe("en");
    expect(localStorage.getItem("lemma.lang")).toBe("en");
    expect(shown("Language")).toBe("English");

    await pick("Language", "中文");
    await pick("语言", "跟随系统");
    expect(i18n.language).toBe("en");
    expect(localStorage.getItem("lemma.lang")).toBeNull();
    expect(shown("Language")).toBe("System");
});

it("opens with the stored language selected", () => {
    localStorage.setItem("lemma.lang", "en");
    renderPanel();

    expect(shown("Language")).toBe("English");
});
