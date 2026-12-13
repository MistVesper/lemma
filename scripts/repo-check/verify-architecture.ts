import fs from "node:fs";
import path from "node:path";

import { ROOT_DIR, git, readText } from "../shared/repository.ts";
import {
    ARCHITECTURE_PATH_RULES,
    checkCrateArchitecture,
    checkMobileBoundaries,
    checkNpmDependencyRanges,
    checkPathRuleCoverage,
    checkProtoBuildList,
    checkSqlOwnership,
} from "./architecture-rules.ts";
import { reportProblems } from "./report-problems.ts";

const tracked = git([
    "ls-files",
    "--cached",
    "--others",
    "--exclude-standard",
    "-z",
])
    .split("\0")
    .filter(
        (file) =>
            file !== "" && fs.existsSync(path.join(ROOT_DIR, file)),
    )
    .toSorted();

function loadEntries(predicate: (file: string) => boolean) {
    return tracked.filter(predicate).flatMap((path) => {
        const text = readText(path);
        return text === null ? [] : [{ path, text }];
    });
}

const problems: string[] = [];
checkPathRuleCoverage(tracked, ARCHITECTURE_PATH_RULES, problems);
const workspaceCargo = readText("Cargo.toml") ?? "";
const crateManifests = loadEntries(
    (file) => file.startsWith("crates/") && file.endsWith("/Cargo.toml"),
);
checkCrateArchitecture(workspaceCargo, crateManifests, problems);

const rustSources = loadEntries(
    (file) =>
        file.startsWith("crates/") &&
        file.includes("/src/") &&
        file.endsWith(".rs"),
);
checkSqlOwnership(rustSources, problems);

const protoFiles = tracked.filter(
    (file) => file.startsWith("proto/lemma/v1/") && file.endsWith(".proto"),
);
const buildRsPath = "crates/lemma-proto/build.rs";
checkProtoBuildList(
    protoFiles,
    buildRsPath,
    readText(buildRsPath) ?? "",
    problems,
);

const npmManifests = loadEntries(
    (file) => file === "package.json" || file.endsWith("/package.json"),
);
checkNpmDependencyRanges(npmManifests, problems);

const kotlinSources = loadEntries(
    (file) => file.startsWith("mobile/shared/src/") && file.endsWith(".kt"),
);
checkMobileBoundaries(kotlinSources, problems);

const totalChecked =
    crateManifests.length +
    rustSources.length +
    protoFiles.length +
    npmManifests.length +
    kotlinSources.length;
reportProblems(problems, `${totalChecked} architecture inputs`);
