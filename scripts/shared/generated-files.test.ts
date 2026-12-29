import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";

import { syncGeneratedFiles } from "./generated-files.ts";

function withTempDir(run: (dir: string) => void): void {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "lemma-generated-"));
    try {
        run(dir);
    } finally {
        fs.rmSync(dir, { recursive: true, force: true });
    }
}

void test("syncGeneratedFiles writes nested string and binary files and passes --check when unchanged", () => {
    withTempDir((dir) => {
        const files = [
            { path: "nested/doc.md", content: "# Hello\n" },
            { path: "bin/asset.bin", content: Buffer.from([1, 2, 3, 4]) },
        ];
        syncGeneratedFiles(files, {
            checkOnly: false,
            label: "sample outputs",
            recipe: "sample-gen",
            rootDir: dir,
        });

        assert.equal(
            fs.readFileSync(path.join(dir, "nested/doc.md"), "utf8"),
            "# Hello\n",
        );
        assert.deepEqual(
            fs.readFileSync(path.join(dir, "bin/asset.bin")),
            Buffer.from([1, 2, 3, 4]),
        );

        assert.doesNotThrow(() => {
            syncGeneratedFiles(files, {
                checkOnly: true,
                label: "sample outputs",
                recipe: "sample-gen",
                rootDir: dir,
            });
        });
    });
});

void test("syncGeneratedFiles reports missing and stale files on --check without modifying disk", () => {
    withTempDir((dir) => {
        const existing = path.join(dir, "docs/existing.md");
        fs.mkdirSync(path.dirname(existing), { recursive: true });
        fs.writeFileSync(existing, "old\n");

        assert.throws(
            () => {
                syncGeneratedFiles(
                    [
                        { path: "docs/existing.md", content: "new\n" },
                        { path: "docs/missing.md", content: "missing\n" },
                    ],
                    {
                        checkOnly: true,
                        label: "glossary docs",
                        recipe: "glossary-gen",
                        rootDir: dir,
                    },
                );
            },
            {
                message:
                    "Out-of-date glossary docs (run 'just glossary-gen'):\n  docs/existing.md\n  docs/missing.md",
            },
        );

        assert.equal(fs.readFileSync(existing, "utf8"), "old\n");
        assert.equal(fs.existsSync(path.join(dir, "docs/missing.md")), false);
    });
});
