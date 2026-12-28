import fs from "node:fs";
import path from "node:path";

import { readThemes } from "../design-token/read-theme.ts";
import { readTokenFile } from "../design-token/token-tree.ts";
import { ROOT_DIR } from "../shared/repository.ts";
import { readCatalog } from "./feature-catalog.ts";
import { readRecordings } from "./read-recordings.ts";
import { readJourneys } from "./read-sources.ts";
import { renderJourneysAtlas } from "./render-journeys-atlas.ts";
import { renderJourneysSummary } from "./render-journeys-summary.ts";

const ATLAS = "tmp/reports/journeys-atlas.html";
const TOKENS = path.join(ROOT_DIR, "design/tokens.json");

const journeys = readJourneys();
const recordings = readRecordings(journeys);
const page = renderJourneysAtlas({
    features: readCatalog(),
    journeys,
    recordings,
    themes: readThemes(readTokenFile(TOKENS), TOKENS),
    generatedAt: new Date(),
});
const target = path.join(ROOT_DIR, ATLAS);
fs.mkdirSync(path.dirname(target), { recursive: true });
fs.writeFileSync(target, page);

console.log(renderJourneysSummary(journeys, recordings));
console.error(`Generated ${ATLAS} (${Buffer.byteLength(page)} bytes)`);
