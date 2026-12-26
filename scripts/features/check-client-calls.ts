import type { Feature } from "./feature-catalog.ts";
import { captures, stripComments } from "./source-text.ts";

const WEB_SEND = /\bsend\(\s*"(\w+)"/gu;
const WEB_APPLY = /\bapply\(\s*\{\s*case:\s*"(\w+)"/gu;
const WEB_CLIENT_CALL = /Client\s*\.\s*(\w+)\(/gu;
const ANDROID_APPLY = /\bapply\(\s*SurfaceInput\.(\w+)/gu;
const ANDROID_API_CALL = /\bapi\s*\.\s*(\w+)\(/gu;
const ANDROID_REQUEST = /\bcall\(\s*Request\.(\w+)/gu;
const ANDROID_WATCH = /\bengine\s*\.\s*(watch\w+)\(/gu;

/** Texts of the production files that call the engine from each client. */
export interface ClientSources {
    web: string[];
    androidUi: string[];
    androidApi: string[];
}

/**
 * Reports a `yes` whose client never makes one of the calls in `uses`, and a
 * `gap` whose client makes all of them. The desktop client runs the web code.
 */
export function checkClientCalls(
    features: readonly Feature[],
    sources: ClientSources,
): string[] {
    const calls = {
        web: webCalls(sources.web),
        android: androidCalls(sources.androidUi, sources.androidApi),
    };
    const problems: string[] = [];
    for (const { id, uses, status } of features) {
        const callable = uses.filter((use) => !use.startsWith("tool."));
        for (const client of ["web", "android"] as const) {
            const missing = callable.filter((use) => !calls[client].has(use));
            const { kind } = status[client];
            if (kind === "yes") {
                for (const use of missing) {
                    problems.push(
                        `${id}: ${client} is yes, but ${client} never calls ${use}`,
                    );
                }
            } else if (
                kind === "gap" &&
                callable.length > 0 &&
                missing.length === 0
            ) {
                problems.push(
                    `${id}: ${client} is a gap, but ${client} calls ${callable.join(", ")}`,
                );
            }
        }
    }
    return problems;
}

function webCalls(files: readonly string[]): Set<string> {
    const code = files.map(stripComments).join("\n");
    return new Set([
        ...captures(code, WEB_SEND).map((name) => `surface.${pascal(name)}`),
        ...captures(code, WEB_APPLY).map((name) => `surface.${pascal(name)}`),
        ...captures(code, WEB_CLIENT_CALL).map(
            (name) => `wire.${pascal(name)}`,
        ),
    ]);
}

function androidCalls(
    uiFiles: readonly string[],
    apiFiles: readonly string[],
): Set<string> {
    const ui = uiFiles.map(stripComments).join("\n");
    const api = apiFiles.map(stripComments).join("\n");
    const sentByApi = new Set([
        ...captures(api, ANDROID_REQUEST),
        ...captures(api, ANDROID_WATCH).map(pascal),
    ]);
    return new Set([
        ...captures(ui, ANDROID_APPLY).map((name) => `surface.${name}`),
        ...captures(ui, ANDROID_API_CALL)
            .map(pascal)
            .filter((name) => sentByApi.has(name))
            .map((name) => `wire.${name}`),
    ]);
}

function pascal(name: string): string {
    return `${name.charAt(0).toUpperCase()}${name.slice(1)}`;
}
