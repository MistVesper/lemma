import fs from "node:fs";
import path from "node:path";

import { DOC_PAIRING_PATH_RULES } from "../doc-pairing/translation-pairing.ts";
import { FEATURE_SOURCE_PATH_RULES } from "../features/read-sources.ts";
import { ROOT_DIR, git, readText } from "../shared/repository.ts";
import {
    ARCHITECTURE_PATH_RULES,
    CRATE_DAG,
    PURE_CRATES,
    checkCrateArchitecture,
    checkCrateDag,
    checkNpmDependencyRanges,
} from "./architecture-rules.ts";
import { CHECK_PLAN_PATH_RULES } from "./check-plan.ts";
import {
    checkAndroidBoundaries,
    checkWebFeatureBoundaries,
} from "./client-boundaries.ts";
import { checkContractDeriveParity } from "./contract-derive-parity.ts";
import { SKILL_MD, checkPathRuleCoverage } from "./path-rules.ts";
import { reportProblems } from "./report-problems.ts";
import {
    SURFACE_FUNCTION_FILE,
    UNIFFI_SURFACE_FILE,
    checkSurfaceExportParity,
} from "./surface-export-parity.ts";

const tracked = git([
    "ls-files",
    "--cached",
    "--others",
    "--exclude-standard",
    "-z",
])
    .split("\0")
    .filter((file) => file !== "" && fs.existsSync(path.join(ROOT_DIR, file)))
    .toSorted();

function loadEntries(predicate: (file: string) => boolean) {
    return tracked.filter(predicate).flatMap((filePath) => {
        const text = readText(filePath);
        return text === null ? [] : [{ path: filePath, text }];
    });
}

const problems: string[] = [];
checkPathRuleCoverage(
    tracked,
    [
        ...ARCHITECTURE_PATH_RULES,
        ...CHECK_PLAN_PATH_RULES,
        { name: "SKILL_MD", pattern: SKILL_MD },
        ...FEATURE_SOURCE_PATH_RULES,
        ...DOC_PAIRING_PATH_RULES,
    ],
    problems,
);
const workspaceCargo = readText("Cargo.toml");
const crateManifests = loadEntries(
    (file) => file.startsWith("crates/") && file.endsWith("/Cargo.toml"),
);
checkCrateDag(CRATE_DAG, crateManifests, problems);
if (workspaceCargo === null) {
    problems.push("Cargo.toml: missing workspace manifest");
} else {
    checkCrateArchitecture(workspaceCargo, crateManifests, problems);
}

const npmManifests = loadEntries(
    (file) => file === "package.json" || file.endsWith("/package.json"),
);
checkNpmDependencyRanges(npmManifests, problems);

const kotlinSources = loadEntries(
    (file) => file.startsWith("android-native/src/") && file.endsWith(".kt"),
);
checkAndroidBoundaries(kotlinSources, problems);

const webFeatureSources = loadEntries(
    (file) =>
        file.startsWith("web/src/features/") &&
        (file.endsWith(".ts") || file.endsWith(".tsx")),
);
checkWebFeatureBoundaries(webFeatureSources, problems);

const surfaceFunctionText = readText(SURFACE_FUNCTION_FILE);
const uniffiSurfaceText = readText(UNIFFI_SURFACE_FILE);
if (surfaceFunctionText === null) {
    problems.push(`${SURFACE_FUNCTION_FILE}: missing file`);
}
if (uniffiSurfaceText === null) {
    problems.push(`${UNIFFI_SURFACE_FILE}: missing file`);
}
if (surfaceFunctionText !== null && uniffiSurfaceText !== null) {
    checkSurfaceExportParity(surfaceFunctionText, uniffiSurfaceText, problems);
}

const pureCratePrefixes = PURE_CRATES.map((crate) => `crates/${crate}/src/`);
const pureCrateSources = loadEntries(
    (file) =>
        file.endsWith(".rs") &&
        pureCratePrefixes.some(
            (prefix) =>
                file.startsWith(prefix) && !file.startsWith(`${prefix}bin/`),
        ),
);
checkContractDeriveParity(pureCrateSources, problems);

const totalChecked =
    crateManifests.length +
    npmManifests.length +
    kotlinSources.length +
    webFeatureSources.length +
    2 +
    pureCrateSources.length;
reportProblems(problems, `${totalChecked} architecture inputs`);
