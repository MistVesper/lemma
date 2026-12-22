import fs from "node:fs";
import path from "node:path";

import { ROOT_DIR, git, readText } from "../shared/repository.ts";
import { crateDependents } from "./architecture-rules.ts";
import { selectChecks } from "./check-plan.ts";

const args = process.argv.slice(2);
const baseRef = args[0] ?? "origin/main...HEAD";
const changed = git(["diff", "--name-only", baseRef])
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);
const crateManifests = git([
    "ls-files",
    "--cached",
    "--others",
    "--exclude-standard",
    "-z",
    "--",
    "crates",
])
    .split("\0")
    .filter(
        (file) =>
            file.endsWith("/Cargo.toml") &&
            fs.existsSync(path.join(ROOT_DIR, file)),
    )
    .flatMap((file) => {
        const text = readText(file);
        return text === null ? [] : [{ path: file, text }];
    });

const { commands, consentRequired } = selectChecks(
    changed,
    crateDependents(crateManifests),
);
if (commands.length === 0) {
    console.log("No checks selected.");
} else {
    for (const command of commands) {
        const tag = consentRequired.includes(command)
            ? " [requires compile consent]"
            : "";
        console.log(`${command}${tag}`);
    }
}
