import assert from "node:assert/strict";
import test from "node:test";

import {
    findMatchingBracket,
    findMatchingParen,
    skipRustLiteral,
    splitTopLevelArgs,
    stripRustComments,
    stripRustCommentsAndStrings,
} from "./rust-source.ts";

void test("stripRustComments removes line and nested block comments while preserving line numbers", () => {
    const source = [
        'const A: &str = "keep // and /* */";',
        "// line comment",
        "/* outer",
        "   /* nested",
        "      comment */",
        "   still outer */",
        "pub struct Kept;",
    ].join("\n");

    const stripped = stripRustComments(source);
    assert.equal(stripped.split("\n").length, source.split("\n").length);
    assert.equal(
        stripped.split("\n")[0],
        'const A: &str = "keep // and /* */";',
    );
    assert.equal(stripped.split("\n")[6], "pub struct Kept;");
});

void test("stripRustComments keeps raw strings intact while stripRustCommentsAndStrings replaces them", () => {
    const source = 'const S: &str = r#"// not comment ] ) /* neither */"#;';
    assert.equal(stripRustComments(source), source);
    assert.equal(stripRustCommentsAndStrings(source), 'const S: &str = "";');
});

void test("findMatchingBracket skips brackets inside strings, raw strings, and char literals", () => {
    const attr =
        '#[expect(reason = "a]b", raw = r#"c]d"#, escaped = "x\\"]y", ch = \']\')] tail';
    const open = attr.indexOf("[");
    const close = findMatchingBracket(attr, open);
    assert.equal(
        attr.slice(open, close + 1),
        attr.slice(open, attr.length - 5),
    );
    assert.equal(findMatchingBracket("#[unclosed", 1), -1);
});

void test("findMatchingParen skips parens inside escaped quotes, raw strings, and char literals", () => {
    const call =
        'cfg_attr(feature = "ts", ts(type = "x)\\"y", raw = r#")"#), ch = \')\') tail';
    const open = call.indexOf("(");
    const close = findMatchingParen(call, open);
    assert.equal(
        call.slice(open, close + 1),
        call.slice(open, call.length - 5),
    );
    assert.equal(findMatchingParen("cfg_attr(unclosed", 8), -1);
});

void test("skipRustLiteral ignores Rust lifetimes and raw identifiers", () => {
    const lifetime = "fn foo<'a>(x: &'a str, r#type: char) -> char { '\\'' }";
    assert.equal(skipRustLiteral(lifetime, lifetime.indexOf("'a")), -1);
    assert.equal(skipRustLiteral(lifetime, lifetime.indexOf("r#type")), -1);
    const charIndex = lifetime.indexOf("'\\''");
    assert.equal(skipRustLiteral(lifetime, charIndex), charIndex + 4);
});

void test("splitTopLevelArgs splits only at top-level commas", () => {
    const args = splitTopLevelArgs(
        'feature = "ts", ts(type = "a, b"), derive(Clone, ts_rs::TS),',
    );
    assert.deepEqual(args, [
        'feature = "ts"',
        'ts(type = "a, b")',
        "derive(Clone, ts_rs::TS)",
    ]);
});
