import type { Client, Feature } from "./feature-catalog.ts";
import { captures, stripComments } from "./source-text.ts";

const PLAYWRIGHT_TEST =
    /(?<![\w.])test(?:\(|\.(?:only|skip|fixme|fail)\(\s*(?=["'`]))\s*(?:(["'`])((?:\\.|(?!\1)[^\\])*)\1)?/gu;
const KOTLIN_TEST =
    /(\/\*\*(?:(?!\*\/)[\s\S])*\*\/\s*)?(?:@(?!Test\b)\w+(?:\([^()]*\))?\s*)*@Test\b[\s\S]*?\bfun\s+(\w+|`[^`]+`)/gu;
const FEATURE_TAG = /@feature:(\S+)/gu;

export interface JourneyFile {
    client: Client;
    file: string;
    text: string;
}

export interface Journey {
    client: Client;
    file: string;
    name: string;
    featureIds: string[];
}

/** The tests of a journey file with the ids of their `@feature:<id>` tags. */
export function parseJourneys({ client, file, text }: JourneyFile): Journey[] {
    if (file.endsWith(".kt")) {
        return [...text.matchAll(KOTLIN_TEST)].map(([, doc, name]) => ({
            client,
            file,
            name: name ?? "",
            featureIds: captures(doc ?? "", FEATURE_TAG),
        }));
    }
    return [...stripComments(text).matchAll(PLAYWRIGHT_TEST)].map(
        ([, , title]) => ({
            client,
            file,
            name: title ?? "a test without a literal title",
            featureIds: captures(title ?? "", FEATURE_TAG),
        }),
    );
}

export function checkJourneys(
    features: readonly Feature[],
    journeys: readonly Journey[],
): string[] {
    const byId = new Map(features.map((feature) => [feature.id, feature]));
    return journeys.flatMap(({ client, file, name, featureIds }) => {
        if (featureIds.length === 0) {
            return [`${file}: "${name}" has no @feature:<id> tag`];
        }
        return featureIds.flatMap((id) => {
            const feature = byId.get(id);
            if (feature === undefined) {
                return [`${file}: @feature:${id} is not in the catalog`];
            }
            const { kind } = feature.status[client];
            return kind === "yes"
                ? []
                : [`${file}: @feature:${id} is ${kind} for ${client}`];
        });
    });
}
