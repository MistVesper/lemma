import path from "node:path";

import { MESSAGE_DIR, readI18nSources } from "../i18n/read-i18n.ts";
import { syncGeneratedFiles } from "../shared/generated-files.ts";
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
    syncGeneratedFiles(
        TARGETS.map(({ rel, language }) => ({
            path: rel,
            content: renderMatrix(sources, language),
        })),
        {
            checkOnly,
            label: "feature matrices",
            recipe: "features-gen",
            rootDir: ROOT_DIR,
        },
    );
}

main();
