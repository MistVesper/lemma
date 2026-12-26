import type { Feature } from "./feature-catalog.ts";
import { captures, rustProductionCode, stripComments } from "./source-text.ts";

const LIFECYCLE_INPUTS = [
    "Load",
    "Listed",
    "Close",
    "CallReplied",
    "CallFailed",
    "FrameArrived",
    "WatchEnded",
    "WatchFailed",
    "RetryElapsed",
];
const VARIANT = /^ {4}([A-Z]\w*)/gmu;
const REQUEST_CONSTRUCTION = /(?<!\w)Request::([A-Z]\w*)/gu;
const TOOL_SPEC_NAME = /\bToolSpec\s*\{\s*name:\s*([^,]+),/gu;
const STRING_LITERAL = /^"(\w+)"/u;

/** Texts of the Rust files that define what a feature can use. */
export interface DefinitionSources {
    request: string;
    watchRequest: string;
    surfaceInput: string;
    surfaceCrate: string[];
    toolCrate: string[];
}

/**
 * Reports `uses` items the Rust sources do not define, and defined requests,
 * user inputs, and tools that no feature uses. Requests `lemma-surface` sends
 * itself need no feature.
 */
export function checkOwnership(
    features: readonly Feature[],
    sources: DefinitionSources,
): string[] {
    const problems: string[] = [];
    const requests = [
        ...enumVariants(sources.request, "Request"),
        ...enumVariants(sources.watchRequest, "WatchRequest"),
    ];
    const inputs = enumVariants(sources.surfaceInput, "SurfaceInput");
    for (const input of LIFECYCLE_INPUTS) {
        if (!inputs.includes(input)) {
            problems.push(
                `SurfaceInput has no ${input}: update LIFECYCLE_INPUTS in scripts/features/check-ownership.ts`,
            );
        }
    }
    const userInputs = inputs.filter(
        (name) => !LIFECYCLE_INPUTS.includes(name),
    );
    const sentBySurface = new Set(
        sources.surfaceCrate.flatMap((text) =>
            captures(rustProductionCode(text), REQUEST_CONSTRUCTION),
        ),
    );

    const shared = [
        ...userInputs.map((name) => `surface.${name}`),
        ...toolNames(sources.toolCrate).map((name) => `tool.${name}`),
    ];
    const defined = new Set([
        ...requests.map((name) => `wire.${name}`),
        ...shared,
    ]);
    const needsFeature = new Set([
        ...requests
            .filter((name) => !sentBySurface.has(name))
            .map((name) => `wire.${name}`),
        ...shared,
    ]);
    for (const { id, uses } of features) {
        for (const use of uses) {
            needsFeature.delete(use);
            if (!defined.has(use)) {
                problems.push(
                    `${id}: ${use} is not a request, user input, or tool in crates/`,
                );
            }
        }
    }
    for (const use of needsFeature) {
        problems.push(`${use}: no feature lists it in uses`);
    }
    return problems;
}

function enumVariants(text: string, name: string): string[] {
    const body = new RegExp(
        String.raw`^pub enum ${name} \{\n([\s\S]*?)^\}`,
        "mu",
    ).exec(stripComments(text))?.[1];
    if (body === undefined) {
        throw new Error(`pub enum ${name} not found`);
    }
    return captures(body, VARIANT);
}

function toolNames(files: readonly string[]): string[] {
    return files
        .flatMap((text) => captures(rustProductionCode(text), TOOL_SPEC_NAME))
        .map((expression) => {
            const name = STRING_LITERAL.exec(expression)?.[1];
            if (name === undefined) {
                throw new Error(
                    `ToolSpec name must be a string literal: ${expression}`,
                );
            }
            return name;
        });
}
