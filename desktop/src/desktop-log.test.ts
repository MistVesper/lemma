import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ userData: "" }));

vi.mock("electron", () => ({ app: { getPath: () => mocks.userData } }));

const loadLog = () => {
    vi.resetModules();
    return import("./desktop-log");
};

const LINE = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}Z /u;

let userData: string;

beforeEach(() => {
    userData = fs.mkdtempSync(path.join(os.tmpdir(), "lemma-desktop-log-"));
    mocks.userData = userData;
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 11, 18, 9, 30, 15, 250));
});

afterEach(() => {
    fs.rmSync(userData, { recursive: true, force: true });
    vi.useRealTimers();
    vi.restoreAllMocks();
});

it("creates the log directory and appends a timestamped line to the daily file", async () => {
    const { appendDesktopLog } = await loadLog();
    const directory = path.join(userData, "logs");
    expect(fs.existsSync(directory)).toBe(false);

    appendDesktopLog("engine start failed: boom");

    const file = path.join(directory, "desktop.2026-12-18.log");
    expect(fs.readFileSync(file, "utf8")).toMatch(
        new RegExp(`${LINE.source}engine start failed: boom\\n$`, "u"),
    );
});

it("appends every later line to the same daily file", async () => {
    const { appendDesktopLog } = await loadLog();

    appendDesktopLog("engine start failed: boom");
    appendDesktopLog("engine exited after ready with code 9");

    const lines = fs
        .readFileSync(
            path.join(userData, "logs", "desktop.2026-12-18.log"),
            "utf8",
        )
        .split("\n");
    expect(lines).toHaveLength(3);
    expect(lines[0]).toMatch(LINE);
    expect(lines[1]).toMatch(LINE);
    expect(lines[2]).toBe("");
});

it("keeps the newest seven desktop logs and leaves other files alone", async () => {
    const { appendDesktopLog } = await loadLog();
    const directory = path.join(userData, "logs");
    fs.mkdirSync(directory);
    for (let day = 1; day <= 9; day += 1) {
        fs.writeFileSync(
            path.join(directory, `desktop.2026-12-0${day}.log`),
            `old ${day}\n`,
        );
    }
    fs.writeFileSync(path.join(directory, "lemma.2026-12-01.log"), "engine\n");
    fs.writeFileSync(path.join(directory, "desktop.notes.txt"), "notes\n");

    appendDesktopLog("engine killed after the 5000ms stop grace period");

    expect(fs.readdirSync(directory).toSorted()).toEqual([
        "desktop.2026-12-04.log",
        "desktop.2026-12-05.log",
        "desktop.2026-12-06.log",
        "desktop.2026-12-07.log",
        "desktop.2026-12-08.log",
        "desktop.2026-12-09.log",
        "desktop.2026-12-18.log",
        "desktop.notes.txt",
        "lemma.2026-12-01.log",
    ]);
});

it("retains logs only on the first write", async () => {
    const { appendDesktopLog } = await loadLog();
    const directory = path.join(userData, "logs");

    appendDesktopLog("first");
    fs.writeFileSync(path.join(directory, "desktop.2026-12-01.log"), "old\n");
    appendDesktopLog("second");

    expect(fs.existsSync(path.join(directory, "desktop.2026-12-01.log"))).toBe(
        true,
    );
});

it("reports a failed write once and keeps logging afterwards", async () => {
    const { appendDesktopLog } = await loadLog();
    const blocked = path.join(userData, "blocked");
    fs.writeFileSync(blocked, "not a directory\n");
    mocks.userData = blocked;
    const error = vi.spyOn(console, "error").mockImplementation(() => {});

    expect(() => {
        appendDesktopLog("first");
        appendDesktopLog("second");
    }).not.toThrow();

    expect(error).toHaveBeenCalledTimes(1);

    mocks.userData = userData;
    appendDesktopLog("third");

    expect(error).toHaveBeenCalledTimes(1);
    expect(
        fs.readFileSync(
            path.join(userData, "logs", "desktop.2026-12-18.log"),
            "utf8",
        ),
    ).toContain("third");
});
