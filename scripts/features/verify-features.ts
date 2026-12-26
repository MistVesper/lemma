import { reportProblems } from "../repo-check/report-problems.ts";
import { checkClientCalls } from "./check-client-calls.ts";
import { checkJourneys } from "./check-journeys.ts";
import { checkOwnership } from "./check-ownership.ts";
import { readCatalog } from "./feature-catalog.ts";
import {
    readClientSources,
    readDefinitionSources,
    readJourneys,
} from "./read-sources.ts";

const features = readCatalog();
const journeys = readJourneys();

reportProblems(
    [
        ...checkOwnership(features, readDefinitionSources()),
        ...checkClientCalls(features, readClientSources()),
        ...checkJourneys(features, journeys),
    ],
    `${features.length} features and ${journeys.length} journeys`,
);
