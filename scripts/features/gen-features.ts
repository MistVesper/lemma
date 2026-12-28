import fs from "node:fs";
import path from "node:path";

import { MESSAGE_DIR, readI18nSources } from "../i18n/read-i18n.ts";
import { ROOT_DIR } from "../shared/repository.ts";
import { readCatalog } from "./feature-catalog.ts";
import { readJourneys } from "./read-sources.ts";
import { renderMatrix } from "./render-matrix.ts";

const TARGETS = [
    { rel: "docs/features/matrix.md", language: "en" },
    { rel: "docs/features/matrix.zh.md", language: "zh" },
] as const;

function main(): void {
    const checkOnly = process.argv.includes("--check");
    const sources = {
        features: readCatalog(),
        journeys: readJourneys(),
        entries: readI18nSources(path.join(ROOT_DIR, MESSAGE_DIR)),
    };
    const stale: string[] = [];
    for (const { rel, language } of TARGETS) {
        const expected = Buffer.from(renderMatrix(sources, language), "utf8");
        const file = path.join(ROOT_DIR, rel);
        if (!checkOnly) {
            fs.writeFileSync(file, expected);
            console.log(`Generated ${rel}`);
        } else if (
            !fs.existsSync(file) ||
            !fs.readFileSync(file).equals(expected)
        ) {
            stale.push(rel);
        }
    }
    if (stale.length > 0) {
        throw new Error(
            `Out-of-date feature matrices (run 'just features-gen'):\n  ${stale.join("\n  ")}`,
        );
    }
}

main();
