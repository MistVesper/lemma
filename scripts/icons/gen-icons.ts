import fs from "node:fs";
import path from "node:path";

import { ROOT_DIR } from "../shared/repository.ts";
import {
    findDrawableProblems,
    renderAndroidDrawables,
} from "./android-drawables.ts";

const DRAWABLE_DIR = path.join(
    ROOT_DIR,
    "android-native/src/main/res/drawable",
);

const drawables = await renderAndroidDrawables();
if (!process.argv.includes("--check")) {
    for (const [file, xml] of drawables) {
        fs.writeFileSync(path.join(DRAWABLE_DIR, file), xml);
    }
    console.log(`Generated ${drawables.size} Android drawables`);
}

const problems = findDrawableProblems(DRAWABLE_DIR, drawables);
if (problems.length > 0) {
    throw new Error(
        `Android drawables do not match the manifest (run 'just icons-gen'):\n  ${problems.join("\n  ")}`,
    );
}
