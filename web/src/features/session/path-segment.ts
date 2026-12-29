/**
 * Terminal path segment of `path`, or `path` itself when no separator is
 * present.
 */
export function lastPathSegment(path: string): string {
    return path.split(/[\\/]/u).findLast((part) => part !== "") ?? path;
}
