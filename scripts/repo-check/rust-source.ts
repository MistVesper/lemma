const WORD_CHAR = /[A-Za-z0-9_]/u;
const CHAR_LITERAL =
    /^'(?:\\(?:x[0-9A-Fa-f]{2}|u\{[0-9A-Fa-f_]+\}|.)|[^'\\])'/u;

/**
 * If `code[index]` starts a Rust string, raw string, or char literal, returns
 * the index immediately after its closing delimiter; otherwise returns `-1`.
 */
export function skipRustLiteral(code: string, index: number): number {
    const ch = code[index] ?? "";
    const next = code[index + 1] ?? "";
    const prev = index > 0 ? (code[index - 1] ?? "") : "";
    const startsWord = prev === "" || !WORD_CHAR.test(prev);

    if (startsWord && ch === "r" && (next === '"' || next === "#")) {
        return skipRawString(code, index + 1);
    }
    if (
        startsWord &&
        ch === "b" &&
        next === "r" &&
        (code[index + 2] === '"' || code[index + 2] === "#")
    ) {
        return skipRawString(code, index + 2);
    }
    if (startsWord && ch === "b" && next === '"') {
        return skipQuotedString(code, index + 1);
    }
    if (ch === '"') {
        return skipQuotedString(code, index);
    }
    if (ch === "'") {
        const match = CHAR_LITERAL.exec(code.slice(index));
        return match === null ? -1 : index + match[0].length;
    }
    return -1;
}

/**
 * Strips `//` line comments and nested block comments while keeping string and
 * char literals intact and preserving every newline so 1-based line numbers
 * remain exact.
 */
export function stripRustComments(source: string): string {
    return stripRust(source, false);
}

/**
 * Strips Rust comments and replaces string, raw string, and char literals with
 * empty placeholders.
 */
export function stripRustCommentsAndStrings(source: string): string {
    return stripRust(source, true);
}

/**
 * Finds the matching `]` for the `[` at `openIndex`, skipping string, raw
 * string, and char literals. Returns `-1` when unbalanced.
 */
export function findMatchingBracket(code: string, openIndex: number): number {
    return findMatching(code, openIndex, "[", "]");
}

/**
 * Finds the matching `)` for the `(` at `openIndex`, skipping string, raw
 * string, and char literals. Returns `-1` when unbalanced.
 */
export function findMatchingParen(code: string, openIndex: number): number {
    return findMatching(code, openIndex, "(", ")");
}

/**
 * Splits a comma-separated Rust attribute argument list at top-level commas,
 * respecting nested parentheses, brackets, braces, and literals.
 */
export function splitTopLevelArgs(text: string): string[] {
    const args: string[] = [];
    let parenDepth = 0;
    let bracketDepth = 0;
    let braceDepth = 0;
    let start = 0;
    let i = 0;

    while (i < text.length) {
        const literalEnd = skipRustLiteral(text, i);
        if (literalEnd !== -1) {
            i = literalEnd;
            continue;
        }
        const ch = text[i] ?? "";
        if (ch === "(") {
            parenDepth += 1;
        } else if (ch === ")") {
            parenDepth -= 1;
        } else if (ch === "[") {
            bracketDepth += 1;
        } else if (ch === "]") {
            bracketDepth -= 1;
        } else if (ch === "{") {
            braceDepth += 1;
        } else if (ch === "}") {
            braceDepth -= 1;
        } else if (
            ch === "," &&
            parenDepth === 0 &&
            bracketDepth === 0 &&
            braceDepth === 0
        ) {
            const segment = text.slice(start, i).trim();
            if (segment !== "") {
                args.push(segment);
            }
            start = i + 1;
        }
        i += 1;
    }

    const tail = text.slice(start).trim();
    if (tail !== "") {
        args.push(tail);
    }
    return args;
}

function stripRust(source: string, replaceLiterals: boolean): string {
    let out = "";
    let i = 0;
    while (i < source.length) {
        const ch = source[i] ?? "";
        const next = source[i + 1] ?? "";
        if (ch === "/" && next === "/") {
            i += 2;
            while (i < source.length && source[i] !== "\n") {
                i += 1;
            }
            continue;
        }
        if (ch === "/" && next === "*") {
            let depth = 1;
            let newlines = 0;
            i += 2;
            while (i < source.length && depth > 0) {
                if (source[i] === "/" && source[i + 1] === "*") {
                    depth += 1;
                    i += 2;
                } else if (source[i] === "*" && source[i + 1] === "/") {
                    depth -= 1;
                    i += 2;
                } else {
                    if (source[i] === "\n") {
                        newlines += 1;
                    }
                    i += 1;
                }
            }
            out += newlines > 0 ? "\n".repeat(newlines) : " ";
            continue;
        }
        const literalEnd = skipRustLiteral(source, i);
        if (literalEnd !== -1) {
            if (replaceLiterals) {
                out += ch === "'" ? "''" : '""';
            } else {
                out += source.slice(i, literalEnd);
            }
            i = literalEnd;
            continue;
        }
        out += ch;
        i += 1;
    }
    return out;
}

function findMatching(
    code: string,
    openIndex: number,
    open: string,
    close: string,
): number {
    if (code[openIndex] !== open) {
        return -1;
    }
    let depth = 0;
    let i = openIndex;
    while (i < code.length) {
        const literalEnd = skipRustLiteral(code, i);
        if (literalEnd !== -1) {
            i = literalEnd;
            continue;
        }
        const ch = code[i];
        if (ch === open) {
            depth += 1;
        } else if (ch === close) {
            depth -= 1;
            if (depth === 0) {
                return i;
            }
        }
        i += 1;
    }
    return -1;
}

function skipQuotedString(code: string, quoteIndex: number): number {
    let i = quoteIndex + 1;
    while (i < code.length && code[i] !== '"') {
        i += code[i] === "\\" ? 2 : 1;
    }
    return i < code.length ? i + 1 : code.length;
}

function skipRawString(code: string, afterRIndex: number): number {
    let hashes = 0;
    let i = afterRIndex;
    while (code[i] === "#") {
        hashes += 1;
        i += 1;
    }
    if (code[i] !== '"') {
        return -1;
    }
    i += 1;
    const closing = `"${"#".repeat(hashes)}`;
    const end = code.indexOf(closing, i);
    return end === -1 ? code.length : end + closing.length;
}
