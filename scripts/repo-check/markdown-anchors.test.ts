import assert from "node:assert/strict";
import test from "node:test";

import {
    checkMarkdownAnchor,
    extractHeadingAnchors,
    headingSlug,
} from "./markdown-anchors.ts";

void test("headingSlug matches GitHub and VS Code heading anchor rules", () => {
    assert.equal(headingSlug("Git and documentation"), "git-and-documentation");
    assert.equal(
        headingSlug("Testing: replace, don't layer"),
        "testing-replace-dont-layer",
    );
    assert.equal(
        headingSlug("`lemma_db` and [links](foo.md)"),
        "lemma_db-and-links",
    );
    assert.equal(headingSlug("一次 turn 的完整链路"), "一次-turn-的完整链路");
});

void test("extractHeadingAnchors skips fenced code blocks and numbers duplicates", () => {
    const markdown = [
        "# Title",
        "## Overview",
        "```md",
        "## Ignored heading",
        "```",
        "## Overview",
        "### Sub-heading ###",
    ].join("\n");

    const anchors = extractHeadingAnchors(markdown);
    assert.deepEqual(
        [...anchors],
        ["title", "overview", "overview-1", "sub-heading"],
    );
});

void test("checkMarkdownAnchor reports missing headings and allows valid or non-md fragments", () => {
    const anchorsByFile = new Map<string, Set<string>>([
        [
            "AGENTS.md",
            extractHeadingAnchors("# AGENTS.md\n## Git and documentation\n"),
        ],
    ]);

    assert.equal(
        checkMarkdownAnchor(
            "docs/development.md:53",
            "../AGENTS.md#git-and-documentation",
            "AGENTS.md",
            "git-and-documentation",
            anchorsByFile,
        ),
        null,
    );
    assert.equal(
        checkMarkdownAnchor(
            "docs/development.md:53",
            "../AGENTS.md#git",
            "AGENTS.md",
            "git",
            anchorsByFile,
        ),
        "docs/development.md:53: broken Markdown anchor `../AGENTS.md#git` (no heading `#git` in AGENTS.md)",
    );
    assert.equal(
        checkMarkdownAnchor(
            "docs/notes.md:1",
            "../src/lib.rs#L10",
            "src/lib.rs",
            "L10",
            anchorsByFile,
        ),
        null,
    );
});
