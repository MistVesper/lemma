import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { Environment } from "@/gen/wire/Environment";
import type { EnvVar } from "@/gen/wire/EnvVar";

import type { EnvironmentSettings } from "./store";

/**
 * One edited directory; `id` stays with the row while others come and go, and
 * `stored` tells whether the engine stored it before.
 */
export interface PathRow {
    id: number;
    stored: boolean;
    path: string;
}

/** One edited variable, with the same `id` and `stored`. */
export interface VariableRow {
    id: number;
    stored: boolean;
    key: string;
    value: string;
}

/** The content of the environment form. */
export interface EnvironmentDraft {
    /** Id of the chosen shell; empty lets the engine pick one. */
    shell: string;
    paths: readonly PathRow[];
    variables: readonly VariableRow[];
}

/**
 * The rows that `sent` held when the engine refused it; the rows of `failure`
 * index them. An edit replaces the row object, so an edited row is no longer in
 * `sent`.
 */
export interface RefusedDraft {
    failure: ClientFailure;
    sent: EnvironmentDraft;
}

let lastRowId = 0;

export function newPathRow(path: string, stored: boolean): PathRow {
    lastRowId += 1;
    return { id: lastRowId, stored, path };
}

export function newVariableRow(
    { key, value }: EnvVar,
    stored: boolean,
): VariableRow {
    lastRowId += 1;
    return { id: lastRowId, stored, key, value };
}

/** The draft that edits `environment`. */
export function draftOf({
    shell = "",
    extraPath,
    variables,
}: Environment): EnvironmentDraft {
    return {
        shell,
        paths: extraPath.map((path) => newPathRow(path, true)),
        variables: variables.map((variable) => newVariableRow(variable, true)),
    };
}

/** `draft` without the rows that were added and never filled in. */
export function filledRows({
    shell,
    paths,
    variables,
}: EnvironmentDraft): EnvironmentDraft {
    return {
        shell,
        paths: paths.filter(({ stored, path }) => stored || path.trim() !== ""),
        variables: variables.filter(
            ({ stored, key, value }) =>
                stored || key.trim() !== "" || value !== "",
        ),
    };
}

/** The settings that `draft` describes, with its rows in order. */
export function settingsOf({
    shell,
    paths,
    variables,
}: EnvironmentDraft): EnvironmentSettings {
    return {
        ...(shell !== "" && { shell }),
        extraPath: paths.map(({ path }) => path),
        variables: variables.map(({ key, value }) => ({ key, value })),
    };
}

/** Whether `draft` describes other settings than `stored`. */
export function isChanged(
    { shell, paths, variables }: EnvironmentDraft,
    stored: Environment,
): boolean {
    return (
        shell !== (stored.shell ?? "") ||
        paths.length !== stored.extraPath.length ||
        variables.length !== stored.variables.length ||
        paths.some(({ path }, index) => path !== stored.extraPath[index]) ||
        variables.some(({ key, value }, index) => {
            const variable = stored.variables[index];
            return key !== variable?.key || value !== variable.value;
        })
    );
}

/**
 * `draft` once the engine stored `sent` as `environment`, whose rows keep the
 * order they were sent in. Rows edited since then keep their text.
 */
export function withStored(
    draft: EnvironmentDraft,
    sent: EnvironmentDraft,
    { shell = "", extraPath, variables }: Environment,
): EnvironmentDraft {
    const sentPaths = new Map(sent.paths.map((row, index) => [row.id, index]));
    const sentVariables = new Map(
        sent.variables.map((row, index) => [row.id, index]),
    );
    return {
        shell: draft.shell === sent.shell ? shell : draft.shell,
        paths: draft.paths.map((row) => {
            const index = sentPaths.get(row.id);
            if (index === undefined) {
                return row;
            }
            return row === sent.paths[index]
                ? { ...row, stored: true, path: extraPath[index] ?? row.path }
                : { ...row, stored: true };
        }),
        variables: draft.variables.map((row) => {
            const index = sentVariables.get(row.id);
            if (index === undefined) {
                return row;
            }
            return row === sent.variables[index]
                ? { ...row, stored: true, ...variables[index] }
                : { ...row, stored: true };
        }),
    };
}
