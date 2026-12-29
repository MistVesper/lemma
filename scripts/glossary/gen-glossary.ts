import { syncGeneratedFiles } from "../shared/generated-files.ts";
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

    syncGeneratedFiles(
        TARGETS.map(({ rel, lang }) => ({
            path: rel,
            content: renderGlossaryMarkdown(glossary, lang),
        })),
        {
            checkOnly,
            label: "glossary docs",
            recipe: "glossary-gen",
            rootDir: ROOT_DIR,
        },
    );

    const forbiddenProblems = checkForbiddenTerms(glossary, ROOT_DIR);
    if (forbiddenProblems.length > 0) {
        throw new Error(
            `Forbidden Chinese terminology found:\n  ${forbiddenProblems.join("\n  ")}`,
        );
    }
}

main();
