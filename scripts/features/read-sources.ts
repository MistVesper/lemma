import type { PathRule } from "../repo-check/path-rules.ts";
import { git, readText } from "../shared/repository.ts";
import type { ClientSources } from "./check-client-calls.ts";
import { parseJourneys } from "./check-journeys.ts";
import type { Journey } from "./check-journeys.ts";
import type { DefinitionSources } from "./check-ownership.ts";
import type { Client } from "./feature-catalog.ts";

const REQUEST = "crates/lemma-core/src/wire/request.rs";
const WATCH_REQUEST = "crates/lemma-core/src/wire/watch_request.rs";
const SURFACE_INPUT = "crates/lemma-surface/src/surface_input.rs";
const SURFACE_CRATE = /^crates\/lemma-surface\/src\/.+\.rs$/u;
const TOOL_CRATE = /^crates\/lemma-tool\/src\/.+\.rs$/u;
const WEB_FEATURES = /^web\/src\/features\/(?!.+\.test\.tsx?$).+\.tsx?$/u;
const ANDROID_UI = /^android-native\/src\/main\/kotlin\/.+\/ui\/.+\.kt$/u;
const ANDROID_API =
    /^android-native\/src\/main\/kotlin\/.+\/UniffiLemmaApi\.kt$/u;
const JOURNEYS: readonly { client: Client; pattern: RegExp }[] = [
    { client: "web", pattern: /^e2e\/journeys\/web-[^/]+\.spec\.ts$/u },
    { client: "desktop", pattern: /^e2e\/journeys\/desktop-[^/]+\.spec\.ts$/u },
    {
        client: "android",
        pattern: /^android-native\/src\/test\/.+\/e2e\/[^/]+Test\.kt$/u,
    },
];

function exactFilePattern(file: string): RegExp {
    return new RegExp(`^${file.replaceAll(".", String.raw`\.`)}$`, "u");
}

export const FEATURE_SOURCE_PATH_RULES: readonly PathRule[] = [
    { name: "FEATURE_REQUEST", pattern: exactFilePattern(REQUEST) },
    { name: "FEATURE_WATCH_REQUEST", pattern: exactFilePattern(WATCH_REQUEST) },
    { name: "FEATURE_SURFACE_INPUT", pattern: exactFilePattern(SURFACE_INPUT) },
    { name: "FEATURE_SURFACE_CRATE", pattern: SURFACE_CRATE },
    { name: "FEATURE_TOOL_CRATE", pattern: TOOL_CRATE },
    { name: "FEATURE_WEB_FEATURES", pattern: WEB_FEATURES },
    { name: "FEATURE_ANDROID_UI", pattern: ANDROID_UI },
    { name: "FEATURE_ANDROID_API", pattern: ANDROID_API },
    ...JOURNEYS.map(({ client, pattern }) => ({
        name: `FEATURE_JOURNEY_${client.toUpperCase()}`,
        pattern,
    })),
];

export function readDefinitionSources(): DefinitionSources {
    return {
        request: requireText(REQUEST),
        watchRequest: requireText(WATCH_REQUEST),
        surfaceInput: requireText(SURFACE_INPUT),
        surfaceCrate: textsOf(SURFACE_CRATE),
        toolCrate: textsOf(TOOL_CRATE),
    };
}

export function readClientSources(): ClientSources {
    return {
        web: textsOf(WEB_FEATURES),
        androidUi: textsOf(ANDROID_UI),
        androidApi: textsOf(ANDROID_API),
    };
}

export function readJourneys(): Journey[] {
    return JOURNEYS.flatMap(({ client, pattern }) =>
        filesOf(pattern).flatMap(({ file, text }) =>
            parseJourneys({ client, file, text }),
        ),
    );
}

function requireText(file: string): string {
    const text = readText(file);
    if (text === null) {
        throw new Error(`${file} is missing`);
    }
    return text;
}

function textsOf(pattern: RegExp): string[] {
    return filesOf(pattern).map(({ text }) => text);
}

function filesOf(pattern: RegExp): { file: string; text: string }[] {
    return git(["ls-files", "--cached", "--others", "--exclude-standard", "-z"])
        .split("\0")
        .filter((file) => pattern.test(file))
        .flatMap((file) => {
            const text = readText(file);
            return text === null ? [] : [{ file, text }];
        });
}
