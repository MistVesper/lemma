import { execFileSync } from "node:child_process";
import path from "node:path";

import { ROOT_DIR } from "../shared/repository.ts";

const OUT_DIR = path.join(ROOT_DIR, "web/src/gen/wire");

execFileSync(
    "cargo",
    [
        "run",
        "--package=lemma-core",
        "--features=ts",
        "--bin=export-wire",
        "--",
        OUT_DIR,
    ],
    { cwd: ROOT_DIR, stdio: "inherit" },
);
