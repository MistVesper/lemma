import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { handleSquirrelStartup } from "./squirrel";

interface FakeChild {
    on: (event: string, listener: () => void) => void;
    emit: (event: string) => void;
}

const createFakeChild = (): FakeChild => {
    const listeners = new Map<string, () => void>();
    return {
        on: (event, listener) => {
            listeners.set(event, listener);
        },
        emit: (event) => {
            listeners.get(event)?.();
        },
    };
};

const mocks = vi.hoisted(() => ({
    spawn: vi.fn<
        (
            command: string,
            args: readonly string[],
            options: { detached: boolean },
        ) => FakeChild
    >(),
}));

vi.mock("node:child_process", () => ({ spawn: mocks.spawn }));

const EXEC_PATH =
    "C:\\Users\\alice\\AppData\\Local\\lemma\\app-0.1.0\\Lemma.exe";
const UPDATE_EXE = "C:\\Users\\alice\\AppData\\Local\\lemma\\Update.exe";

let child: FakeChild;

beforeEach(() => {
    child = createFakeChild();
    mocks.spawn.mockReturnValue(child);
});

afterEach(() => {
    vi.clearAllMocks();
});

it.each(["darwin", "linux"] as const)(
    "ignores Squirrel flags on %s",
    (platform) => {
        const quit = vi.fn<() => void>();

        const handled = handleSquirrelStartup(
            quit,
            platform,
            [EXEC_PATH, "--squirrel-install"],
            EXEC_PATH,
        );

        expect(handled).toBe(false);
        expect(mocks.spawn).not.toHaveBeenCalled();
        expect(quit).not.toHaveBeenCalled();
    },
);

it.each([
    ["no flag", [EXEC_PATH]],
    ["first run", [EXEC_PATH, "--squirrel-firstrun"]],
    ["unrelated flag", [EXEC_PATH, "--open-dev"]],
])("continues normal startup on Windows with %s", (_label, argv) => {
    const quit = vi.fn<() => void>();

    const handled = handleSquirrelStartup(quit, "win32", argv, EXEC_PATH);

    expect(handled).toBe(false);
    expect(mocks.spawn).not.toHaveBeenCalled();
    expect(quit).not.toHaveBeenCalled();
});

it("quits immediately on --squirrel-obsolete", () => {
    const quit = vi.fn<() => void>();

    const handled = handleSquirrelStartup(
        quit,
        "win32",
        [EXEC_PATH, "--squirrel-obsolete"],
        EXEC_PATH,
    );

    expect(handled).toBe(true);
    expect(mocks.spawn).not.toHaveBeenCalled();
    expect(quit).toHaveBeenCalledTimes(1);
});

it.each([
    ["--squirrel-install", "--createShortcut=Lemma.exe"],
    ["--squirrel-updated", "--createShortcut=Lemma.exe"],
    ["--squirrel-uninstall", "--removeShortcut=Lemma.exe"],
])(
    "runs Update.exe with %s and quits when it closes",
    (command, expectedArg) => {
        const quit = vi.fn<() => void>();

        const handled = handleSquirrelStartup(
            quit,
            "win32",
            [EXEC_PATH, command],
            EXEC_PATH,
        );

        expect(handled).toBe(true);
        expect(mocks.spawn).toHaveBeenCalledWith(UPDATE_EXE, [expectedArg], {
            detached: true,
        });
        expect(quit).not.toHaveBeenCalled();

        child.emit("close");
        expect(quit).toHaveBeenCalledTimes(1);
    },
);

it("quits once when Update.exe fails to spawn and also emits close", () => {
    const quit = vi.fn<() => void>();

    const handled = handleSquirrelStartup(
        quit,
        "win32",
        [EXEC_PATH, "--squirrel-install"],
        EXEC_PATH,
    );

    expect(handled).toBe(true);
    child.emit("error");
    child.emit("close");
    expect(quit).toHaveBeenCalledTimes(1);
});
