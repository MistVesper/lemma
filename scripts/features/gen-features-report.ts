import { readCatalog } from "./feature-catalog.ts";
import { readJourneys } from "./read-sources.ts";
import { renderReport } from "./render-report.ts";

console.log(renderReport(readCatalog(), readJourneys()));
