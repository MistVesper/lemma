import type { Environment, EnvironmentSettings, EnvVar } from "./store";

/** One edited directory; `id` stays with the row while others come and go. */
export interface PathRow {
    id: number;
    path: string;
}

/** One edited variable; `id` stays with the row while others come and go. */
export interface VariableRow {
    id: number;
    key: string;
    value: string;
}

/** The content of the environment form. */
export interface EnvironmentDraft {
    /** Id of the chosen shell; empty lets the engine pick one. */
    shell: string;
    paths: PathRow[];
    variables: VariableRow[];
}

let lastRowId = 0;

export function newPathRow(path: string): PathRow {
    lastRowId += 1;
    return { id: lastRowId, path };
}

export function newVariableRow({ key, value }: EnvVar): VariableRow {
    lastRowId += 1;
    return { id: lastRowId, key, value };
}

/** The draft that edits `environment`. */
export function draftOf({
    shell = "",
    extraPath,
    variables,
}: Environment): EnvironmentDraft {
    return {
        shell,
        paths: extraPath.map(newPathRow),
        variables: variables.map(newVariableRow),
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

/** Whether the draft describes other settings than `stored`. */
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
