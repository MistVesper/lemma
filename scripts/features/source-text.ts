const STRING_OR_COMMENT = /"(?:\\.|[^"\\\n])*"|(?<!:)\/\/.*|\/\*[\s\S]*?\*\//gu;
const RUST_TEST_MODULE = /^#\[cfg\(test\)\]\nmod tests \{/mu;

/** Blanks the comments of Rust, Kotlin, or TypeScript source text. */
export function stripComments(text: string): string {
    return text.replaceAll(STRING_OR_COMMENT, (match) =>
        match.startsWith('"') ? match : " ",
    );
}

/** Rust source text without comments and without its unit test module. */
export function rustProductionCode(text: string): string {
    const testModule = text.search(RUST_TEST_MODULE);
    return stripComments(testModule === -1 ? text : text.slice(0, testModule));
}

/** The first capture group of every match of `pattern`. */
export function captures(text: string, pattern: RegExp): string[] {
    return [...text.matchAll(pattern)].flatMap((match) => match[1] ?? []);
}
