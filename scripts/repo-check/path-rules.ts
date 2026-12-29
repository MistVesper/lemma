export interface PathRule {
    readonly name: string;
    readonly pattern: RegExp;
}

export const SKILL_MD = /^\.agents\/skills\/[^/]+\/SKILL\.md$/u;

export function checkPathRuleCoverage(
    paths: readonly string[],
    rules: readonly PathRule[],
    problems: string[],
): void {
    for (const { name, pattern } of rules) {
        if (!paths.some((file) => pattern.test(file))) {
            problems.push(
                `repo-check: path rule ${name} (${String(pattern)}) matched 0 repository files`,
            );
        }
    }
}
