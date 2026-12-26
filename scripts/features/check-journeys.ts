import { CLIENTS } from "./feature-catalog.ts";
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

/**
 * Problems with the journeys of all clients: a client without journeys, a
 * missing or invalid tag, and a feature with a journey in only one of the two
 * interfaces that offer it, the React one of web and desktop and the Android
 * one.
 */
export function checkJourneys(
    features: readonly Feature[],
    journeys: readonly Journey[],
): string[] {
    return [
        ...checkEveryClientHasJourneys(journeys),
        ...checkTags(features, journeys),
        ...checkParity(features, journeys),
    ];
}

function checkEveryClientHasJourneys(journeys: readonly Journey[]): string[] {
    return CLIENTS.filter(
        (client) => !journeys.some((journey) => journey.client === client),
    ).map((client) => `${client} has no journeys`);
}

function checkTags(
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

function checkParity(
    features: readonly Feature[],
    journeys: readonly Journey[],
): string[] {
    const covers = (id: string, client: Client) =>
        journeys.some(
            (journey) =>
                journey.client === client && journey.featureIds.includes(id),
        );
    return features.flatMap(({ id, status }) => {
        const reactCovered = covers(id, "web") || covers(id, "desktop");
        const androidCovered = covers(id, "android");
        const reactSupported =
            status.web.kind === "yes" || status.desktop.kind === "yes";
        const androidSupported = status.android.kind === "yes";
        if (reactCovered && androidSupported && !androidCovered) {
            return [
                `${id}: android is yes and lacks an @feature:${id} journey`,
            ];
        }
        if (androidCovered && reactSupported && !reactCovered) {
            return [
                `${id}: web or desktop is yes and lacks an @feature:${id} journey`,
            ];
        }
        return [];
    });
}
