import fs from "node:fs";
import path from "node:path";

import { ROOT_DIR } from "../shared/repository.ts";
import { checkForbiddenTerms } from "./check-forbidden.ts";
import { checkGlossaryAnchors, readGlossary } from "./glossary.ts";
import { renderGlossaryMarkdown } from "./render-glossary.ts";

const TARGETS = [
    { rel: "docs/glossary/README.md", lang: "en" },
    { rel: "docs/glossary/README.zh.md", lang: "zh" },
] as const;

function main(): void {
    const checkOnly = process.argv.includes("--check");
    const glossary = readGlossary();
    const anchorProblems = checkGlossaryAnchors(glossary, ROOT_DIR);
    if (anchorProblems.length > 0) {
        throw new Error(
            `Broken glossary anchors:\n  ${anchorProblems.join("\n  ")}`,
        );
    }

    const stale: string[] = [];
    for (const { rel, lang } of TARGETS) {
        const expected = Buffer.from(
            renderGlossaryMarkdown(glossary, lang),
            "utf8",
        );
        const abs = path.join(ROOT_DIR, rel);
        if (checkOnly) {
            const current = fs.existsSync(abs) ? fs.readFileSync(abs) : null;
            if (current === null || !current.equals(expected)) {
                stale.push(rel);
            }
        } else {
            fs.mkdirSync(path.dirname(abs), { recursive: true });
            fs.writeFileSync(abs, expected);
            console.log(`Generated ${rel}`);
        }
    }

    if (checkOnly && stale.length > 0) {
        throw new Error(
            `Out-of-date glossary docs (run 'just glossary-gen'):\n  ${stale.join("\n  ")}`,
        );
    }

    const forbiddenProblems = checkForbiddenTerms(glossary, ROOT_DIR);
    if (forbiddenProblems.length > 0) {
        throw new Error(
            `Forbidden Chinese terminology found:\n  ${forbiddenProblems.join("\n  ")}`,
        );
    }
}

main();
