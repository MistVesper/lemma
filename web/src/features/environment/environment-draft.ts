import type { Environment, EnvVar } from "./store";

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

/** The rows of the environment form. */
export interface EnvironmentDraft {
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

/** The rows that edit `environment`. */
export function draftOf({
    extraPath,
    variables,
}: Environment): EnvironmentDraft {
    return {
        paths: extraPath.map(newPathRow),
        variables: variables.map(newVariableRow),
    };
}

/** The environment that `draft` describes, with its rows in order. */
export function environmentOf({
    paths,
    variables,
}: EnvironmentDraft): Environment {
    return {
        extraPath: paths.map(({ path }) => path),
        variables: variables.map(({ key, value }) => ({ key, value })),
    };
}

/** Whether `draft` describes another environment than `stored`. */
export function isChanged(
    { paths, variables }: EnvironmentDraft,
    stored: Environment,
): boolean {
    return (
        paths.length !== stored.extraPath.length ||
        variables.length !== stored.variables.length ||
        paths.some(({ path }, index) => path !== stored.extraPath[index]) ||
        variables.some(({ key, value }, index) => {
            const variable = stored.variables[index];
            return key !== variable?.key || value !== variable.value;
        })
    );
}
