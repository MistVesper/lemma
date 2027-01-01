import assert from "node:assert/strict";
import test from "node:test";

import type { TextEntry } from "./architecture-rules.ts";
import {
    TS_ONLY_CONTRACTS,
    UNIFFI_ONLY_CONTRACTS,
    checkContractDeriveParity,
} from "./contract-derive-parity.ts";

function tsOnlyFixture(exclude: readonly string[] = []): TextEntry {
    const lines: string[] = [];
    for (const name of TS_ONLY_CONTRACTS) {
        if (exclude.includes(name)) {
            continue;
        }
        lines.push(
            '#[cfg_attr(feature = "ts", derive(ts_rs::TS))]',
            `pub enum ${name} { A }`,
        );
    }
    return {
        path: "crates/lemma-core/src/wire/frames.rs",
        text: lines.join("\n"),
    };
}

void test("checkContractDeriveParity accepts paired structs, enums, multiline cfg_attr, and reordered attrs", () => {
    const source: TextEntry = {
        path: "crates/lemma-core/src/sample.rs",
        text: `
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SimpleStruct {
    pub id: String,
}

#[cfg_attr(
    feature = "ts",
    ts(optional_fields),
    derive(Clone, ts_rs::TS)
)]
#[cfg_attr(
    feature = "uniffi",
    derive(uniffi::Enum)
)]
pub enum ComplexEnum {
    First,
    Second,
}
`,
    };
    const problems: string[] = [];
    checkContractDeriveParity([tsOnlyFixture(), source], problems);
    assert.deepEqual(problems, []);
});

void test("checkContractDeriveParity reports R1 missing pair in both directions with line numbers", () => {
    const source: TextEntry = {
        path: "crates/lemma-core/src/r1.rs",
        text: [
            '#[cfg_attr(feature = "ts", derive(ts_rs::TS))]',
            "pub struct TsOnlyMissingUniffi {",
            "    pub id: i32,",
            "}",
            "",
            '#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]',
            "pub enum UniffiOnlyMissingTs {",
            "    A,",
            "}",
        ].join("\n"),
    };
    const problems: string[] = [];
    checkContractDeriveParity([tsOnlyFixture(), source], problems);
    assert.deepEqual(problems, [
        "crates/lemma-core/src/r1.rs:2: pub struct TsOnlyMissingUniffi derives ts_rs::TS without uniffi::Record",
        "crates/lemma-core/src/r1.rs:7: pub enum UniffiOnlyMissingTs derives uniffi::Enum without ts_rs::TS",
    ]);
});

void test("checkContractDeriveParity reports R2 kind mismatches", () => {
    const source: TextEntry = {
        path: "crates/lemma-core/src/r2.rs",
        text: `
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub struct WrongStruct;

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub enum WrongEnum { A }
`,
    };
    const problems: string[] = [];
    checkContractDeriveParity([tsOnlyFixture(), source], problems);
    assert.deepEqual(problems, [
        "crates/lemma-core/src/r2.rs:4: pub struct WrongStruct derives uniffi::Enum instead of uniffi::Record",
        "crates/lemma-core/src/r2.rs:8: pub enum WrongEnum derives uniffi::Record instead of uniffi::Enum",
    ]);
});

void test("checkContractDeriveParity reports R3 bare and misgated derives", () => {
    const source: TextEntry = {
        path: "crates/lemma-core/src/r3.rs",
        text: `
#[derive(ts_rs::TS)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct BareTs;

#[cfg_attr(feature = "uniffi", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", derive(uniffi::Enum))]
pub enum SwappedGates { A }
`,
    };
    const problems: string[] = [];
    checkContractDeriveParity([tsOnlyFixture(), source], problems);
    assert.deepEqual(problems, [
        'crates/lemma-core/src/r3.rs:4: pub struct BareTs must gate ts_rs::TS behind #[cfg_attr(feature = "ts", derive(ts_rs::TS))]',
        "crates/lemma-core/src/r3.rs:4: pub struct BareTs derives uniffi::Record without ts_rs::TS",
        'crates/lemma-core/src/r3.rs:8: pub enum SwappedGates must gate ts_rs::TS behind #[cfg_attr(feature = "ts", derive(ts_rs::TS))]',
        'crates/lemma-core/src/r3.rs:8: pub enum SwappedGates must gate uniffi::Enum behind #[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]',
    ]);
});

void test("checkContractDeriveParity reports R4 missing and stale allowlist entries", () => {
    const staleEntry: TextEntry = {
        path: "crates/lemma-core/src/wire/client_frame.rs",
        text: `
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ClientFrame { A }
`,
    };
    const problems: string[] = [];
    checkContractDeriveParity(
        [tsOnlyFixture(["ClientFrame", "ServerFrame"]), staleEntry],
        problems,
    );
    assert.deepEqual(problems, [
        "scripts/repo-check/contract-derive-parity.ts: TS_ONLY_CONTRACTS lists ClientFrame, which no longer derives only ts",
        "scripts/repo-check/contract-derive-parity.ts: TS_ONLY_CONTRACTS lists ServerFrame, which was not found with a contract derive",
    ]);
});

void test("checkContractDeriveParity ignores non-contract items, comments, field attrs, and test modules", () => {
    const source: TextEntry = {
        path: "crates/lemma-core/src/ignored.rs",
        text: `
#![allow(dead_code)]

pub struct PlainStruct {
    pub x: i32,
}

// #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CommentedOut;

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum WithFieldAttr {
    Bool {
        #[cfg_attr(
            feature = "ts",
            ts(type = "{ kind: \\"bool\\", on: boolean }")
        )]
        state: i32,
    },
}

#[cfg(test)]
mod tests {
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub struct TestOnlyStruct;
}
`,
    };
    const problems: string[] = [];
    checkContractDeriveParity([tsOnlyFixture(), source], problems);
    assert.deepEqual(problems, []);
});

void test("checkContractDeriveParity reports empty guard when no contract types are found", () => {
    assert.equal(UNIFFI_ONLY_CONTRACTS.size, 0);
    const problems: string[] = [];
    checkContractDeriveParity(
        [{ path: "crates/lemma-core/src/empty.rs", text: "pub struct Plain;" }],
        problems,
    );
    assert.deepEqual(problems, [
        "scripts/repo-check/contract-derive-parity.ts: found no ts-rs or UniFFI contract types in PURE_CRATES",
    ]);
});
