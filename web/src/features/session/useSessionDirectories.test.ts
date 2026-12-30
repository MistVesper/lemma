import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";

import { ready } from "@/store/loaded-hook";
import { wireSession } from "@/testing/wire";

import { useSessionStore } from "./store";
import {
    useNewSessionDirectories,
    useSessionDirectories,
} from "./useSessionDirectories";

const RECENT_KEY = "lemma.recentDirectories";

const listed = (id: string, ...directories: string[]) => ({
    session: wireSession({ id, directories }),
});

const renderSelection = () => renderHook(() => useNewSessionDirectories());

const storedRecent = (): unknown =>
    JSON.parse(localStorage.getItem(RECENT_KEY) ?? "null");

beforeEach(() => {
    localStorage.clear();
    useSessionStore.setState({
        data: ready([
            listed("c3", "C:\\work\\docs", "C:\\work\\project"),
            listed("c2"),
            listed("c1", "C:\\work\\project"),
        ]),
    });
});

afterEach(() => {
    const { result } = renderSelection();
    act(() => {
        result.current.selectDirectories([]);
    });
    localStorage.clear();
});

it.each([
    ["one directory", "c1", ["C:\\work\\project"]],
    ["several directories", "c3", ["C:\\work\\docs", "C:\\work\\project"]],
    ["a generated workspace", "c2", []],
    ["an unlisted session", "c9", undefined],
])("reads the bound directories of %s", (_case, id, directories) => {
    const { result } = renderHook(() => useSessionDirectories(id));

    expect(result.current).toEqual(directories);
});

it("offers stored directories, then those of the sessions, each once", () => {
    localStorage.setItem(
        RECENT_KEY,
        JSON.stringify([
            "C:\\work\\stored",
            "C:\\work\\docs",
            "",
            123,
            "C:\\work\\stored",
        ]),
    );

    const { result } = renderSelection();

    expect(result.current.directories).toEqual([]);
    expect(result.current.recentDirectories).toEqual([
        "C:\\work\\stored",
        "C:\\work\\docs",
        "C:\\work\\project",
    ]);
});

it.each([
    ["malformed JSON", "{not-json"],
    ["non-array JSON", JSON.stringify({ dir: "C:\\work\\a" })],
])("ignores %s in localStorage", (_case, raw) => {
    localStorage.setItem(RECENT_KEY, raw);

    const { result } = renderSelection();

    expect(result.current.recentDirectories).toEqual([
        "C:\\work\\docs",
        "C:\\work\\project",
    ]);
});

it("keeps the selection in the order the engine stores it, for every caller", () => {
    const first = renderSelection();
    const second = renderSelection();

    act(() => {
        first.result.current.selectDirectories(["/work/b", "/work/a"]);
    });
    expect(second.result.current.directories).toEqual(["/work/a", "/work/b"]);

    act(() => {
        second.result.current.selectDirectories([]);
    });
    expect(first.result.current.directories).toEqual([]);
    expect(storedRecent()).toEqual(["/work/b", "/work/a"]);
});

it("remembers every chosen directory in recency order", () => {
    const { result } = renderSelection();

    for (let i = 1; i <= 10; i++) {
        act(() => {
            result.current.selectDirectories([`/work/dir-${i}`]);
        });
    }
    act(() => {
        result.current.selectDirectories(["/work/dir-5"]);
    });

    const expected = [5, 10, 9, 8, 7, 6, 4, 3, 2, 1].map(
        (i) => `/work/dir-${i}`,
    );
    expect(storedRecent()).toEqual(expected);
    expect(result.current.recentDirectories).toEqual([
        ...expected,
        "C:\\work\\docs",
        "C:\\work\\project",
    ]);
});
