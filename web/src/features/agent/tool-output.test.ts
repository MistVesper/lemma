import { describe, expect, it } from "vitest";

import {
    lastPathSegment,
    nonEmptyString,
    parseJsonObject,
    parseToolOutput,
} from "./tool-output";
import type { ToolCallRun } from "./tool-output";

const call = (
    name: string,
    output: string,
    extra: Partial<ToolCallRun> = {},
): ToolCallRun => ({
    name,
    arguments: "{}",
    output,
    details: "",
    isError: false,
    state: "done",
    ...extra,
});

const detailOf = (name: string, output: string, details = "") =>
    parseToolOutput(call(name, output, { details }), "arg").detail;

describe("tool-output", () => {
    it("extracts path segments and validates non-empty strings and plain JSON objects", () => {
        expect(lastPathSegment("C:\\work\\project\\main.rs")).toBe("main.rs");
        expect(lastPathSegment("/usr/local/bin/")).toBe("bin");
        expect(lastPathSegment("plain")).toBe("plain");
        expect(lastPathSegment("/")).toBe("/");

        expect(nonEmptyString("ok")).toBe("ok");
        expect(nonEmptyString("")).toBeUndefined();
        expect(nonEmptyString(42)).toBeUndefined();

        expect(parseJsonObject('{"a":1}')).toEqual({ a: 1 });
        expect(parseJsonObject("[1,2]")).toBeNull();
        expect(parseJsonObject("invalid")).toBeNull();
    });

    it("formats dual-channel details and raw outputs across read_file, write_file, bash, web_search, and web_fetch", () => {
        expect(
            parseToolOutput(
                call("read_file", "fn main() {}", {
                    details: JSON.stringify({ path: "src/main.rs" }),
                }),
                "fallback",
            ),
        ).toEqual({
            detail: { kind: "code", code: "fn main() {}", language: "rust" },
        });
        expect(
            parseToolOutput(
                call("read_file", "not found", { isError: true }),
                "src/lib.rs",
            ),
        ).toEqual({ detail: { kind: "output", text: "not found" } });
        expect(
            parseToolOutput(call("write_file", "wrote 10 bytes"), "README"),
        ).toEqual({ detail: { kind: "output", text: "wrote 10 bytes" } });
        expect(
            parseToolOutput(
                call("write_file", '{"success":true}', {
                    arguments: '{"path":"README.md","content":"# Hello"}',
                }),
                "README.md",
            ),
        ).toEqual({
            detail: { kind: "code", code: "# Hello", language: "markdown" },
        });
        expect(
            parseToolOutput(call("web_fetch", "raw fetch"), "https://e.com"),
        ).toEqual({ detail: { kind: "output", text: "raw fetch" } });

        expect(
            parseToolOutput(
                call("bash", "out\nerr", {
                    details: JSON.stringify({
                        stdout: "out",
                        stderr: "err",
                        stopped: "timeout",
                    }),
                }),
                "ls",
            ),
        ).toEqual({ detail: { kind: "output", text: "out\nerr\n[timeout]" } });
        expect(
            parseToolOutput(
                call("bash", "", { details: JSON.stringify({ exit_code: 2 }) }),
                "false",
            ),
        ).toEqual({ detail: { kind: "output", text: "exit 2" } });
        expect(
            parseToolOutput(
                call("bash", "streaming chunk...", {
                    state: "running",
                    details: JSON.stringify({
                        stdout: "ignored while running",
                    }),
                }),
                "cargo test",
            ),
        ).toEqual({ detail: { kind: "output", text: "streaming chunk..." } });
        expect(
            parseToolOutput(call("bash", '{"name":"lemma"}'), "cat pkg.json"),
        ).toEqual({ detail: { kind: "output", text: '{"name":"lemma"}' } });

        expect(
            parseToolOutput(
                call("web_search", "1. Docs - https://example.com", {
                    details: JSON.stringify({
                        provider: "exa",
                        note: "Showing top result",
                        results: [
                            null,
                            {
                                title: "Docs",
                                url: "https://example.com",
                                summary: "Summary text",
                            },
                        ],
                    }),
                }),
                "lemma",
            ),
        ).toEqual({
            via: "exa",
            detail: {
                kind: "web",
                note: "Showing top result",
                hits: [
                    {
                        title: "Docs",
                        url: "https://example.com",
                        snippet: "Summary text",
                    },
                ],
            },
        });
        expect(
            parseToolOutput(call("web_search", "unstructured"), "lemma"),
        ).toEqual({ detail: { kind: "output", text: "unstructured" } });

        expect(
            parseToolOutput(
                call("web_fetch", "Fetched markdown body", {
                    details: JSON.stringify({
                        provider: "native",
                        title: "Page",
                    }),
                }),
                "https://example.com",
            ),
        ).toEqual({
            via: "native",
            detail: { kind: "output", text: "Page\n\nFetched markdown body" },
        });

        expect(parseToolOutput(call("custom_tool", "done"), "")).toEqual({
            detail: { kind: "output", text: "done" },
        });
    });

    it("parses partial web search hits, fetched pages, and quiet bash runs", () => {
        expect(
            detailOf(
                "web_search",
                "",
                JSON.stringify({
                    results: [
                        "skip-non-object",
                        {
                            title: "Rust",
                            url: "https://rust-lang.org",
                            snippet: "Lang",
                        },
                        { url: "https://doc.rust-lang.org", summary: "Docs" },
                        { text: "Fallback text" },
                        {},
                    ],
                }),
            ),
        ).toEqual({
            kind: "web",
            hits: [
                {
                    title: "Rust",
                    url: "https://rust-lang.org",
                    snippet: "Lang",
                },
                {
                    title: "https://doc.rust-lang.org",
                    url: "https://doc.rust-lang.org",
                    snippet: "Docs",
                },
                { title: "", url: "", snippet: "Fallback text" },
                { title: "", url: "", snippet: "" },
            ],
        });
        expect(
            detailOf(
                "web_fetch",
                "",
                JSON.stringify({ title: "Title", content: "Body" }),
            ),
        ).toEqual({ kind: "output", text: "Title\n\nBody" });
        expect(
            detailOf("web_fetch", JSON.stringify({ text: "Only text" })),
        ).toEqual({ kind: "output", text: "Only text" });
        expect(
            detailOf("web_fetch", JSON.stringify({ title: "Only title" })),
        ).toEqual({ kind: "output", text: "Only title" });
        expect(detailOf("web_fetch", "{}")).toEqual({
            kind: "output",
            text: "{}",
        });
        expect(detailOf("bash", "", JSON.stringify({ exit_code: 0 }))).toEqual({
            kind: "output",
            text: "",
        });
    });
});
