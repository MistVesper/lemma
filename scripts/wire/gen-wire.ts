import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

import { ROOT_DIR } from "../shared/repository.ts";
import { isRecord } from "../shared/type-guards.ts";

/** The parts of the WebAssembly API used here, which `@types/node` leaves out. */
declare const WebAssembly: {
    Module: {
        new (bytes: Uint8Array): object;
        imports: (module: object) => { module: string; name: string }[];
    };
};

const GEN_DIR = path.join(ROOT_DIR, "web/src/gen");
const WIRE_DIR = path.join(GEN_DIR, "wire");
const SURFACE_DIR = path.join(GEN_DIR, "surface");

fs.rmSync(GEN_DIR, { recursive: true, force: true });
exportTypes("lemma-core", "export-wire", WIRE_DIR);
exportTypes("lemma-surface", "export-surface", SURFACE_DIR);
importWireTypes();
fs.writeFileSync(path.join(GEN_DIR, "surface.wasm"), buildSurfaceWasm());

function exportTypes(crate: string, bin: string, outDir: string): void {
    execFileSync(
        "cargo",
        [
            "run",
            `--package=${crate}`,
            "--features=ts",
            `--bin=${bin}`,
            "--",
            outDir,
        ],
        { cwd: ROOT_DIR, stdio: "inherit" },
    );
}

/**
 * Makes the surface types import the wire types from `wire/`, and removes the
 * copies `export-surface` wrote beside them.
 */
function importWireTypes(): void {
    const wireFiles = new Set(fs.readdirSync(WIRE_DIR));
    for (const file of fs.readdirSync(SURFACE_DIR)) {
        const target = path.join(SURFACE_DIR, file);
        if (wireFiles.has(file)) {
            fs.rmSync(target);
            continue;
        }
        const text = fs.readFileSync(target, "utf8");
        const linked = text.replaceAll(
            /from "\.\/(\w+)"/gu,
            (source, type: string) =>
                wireFiles.has(`${type}.ts`) ? `from "../wire/${type}"` : source,
        );
        fs.writeFileSync(target, linked);
    }
}

/**
 * Builds `lemma-surface` as a WebAssembly module. Clients instantiate it
 * without imports, so one that needs any fails the build.
 */
function buildSurfaceWasm(): Uint8Array {
    const messages = execFileSync(
        "cargo",
        [
            "rustc",
            "--package=lemma-surface",
            "--lib",
            "--crate-type=cdylib",
            "--target=wasm32-unknown-unknown",
            "--release",
            "--message-format=json-render-diagnostics",
        ],
        {
            cwd: ROOT_DIR,
            encoding: "utf8",
            stdio: ["ignore", "pipe", "inherit"],
        },
    );
    const file = messages
        .split("\n")
        .flatMap((line) => artifactFiles(line))
        .find((artifact) => artifact.endsWith(".wasm"));
    if (file === undefined) {
        throw new Error("cargo built no .wasm file for lemma-surface");
    }
    const wasm = fs.readFileSync(file);
    const imports = WebAssembly.Module.imports(new WebAssembly.Module(wasm));
    if (imports.length > 0) {
        const names = imports.map(({ module, name }) => `${module}.${name}`);
        throw new Error(`${file} imports ${names.join(", ")}`);
    }
    return wasm;
}

/** The files a line of Cargo's JSON output reports as built. */
function artifactFiles(line: string): string[] {
    const message: unknown = line === "" ? null : JSON.parse(line);
    if (
        !isRecord(message) ||
        message["reason"] !== "compiler-artifact" ||
        !Array.isArray(message["filenames"])
    ) {
        return [];
    }
    return message["filenames"].filter((file) => typeof file === "string");
}
