import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

import { ROOT_DIR } from "../shared/repository.ts";

const GEN_DIR = path.join(ROOT_DIR, "web/src/gen");

fs.rmSync(GEN_DIR, { recursive: true, force: true });
execFileSync(
    "cargo",
    [
        "run",
        "--package=lemma-core",
        "--features=ts",
        "--bin=export-wire",
        "--",
        path.join(GEN_DIR, "wire"),
    ],
    { cwd: ROOT_DIR, stdio: "inherit" },
);
