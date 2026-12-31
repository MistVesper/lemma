import fs from "node:fs";
import path from "node:path";

import { readCatalog } from "../features/feature-catalog.ts";
import { ROOT_DIR } from "../shared/repository.ts";
import { checkGaps } from "./check-gaps.ts";
import { MESSAGE_DIR, readI18nSources } from "./read-i18n.ts";
import { renderAndroidModelFeatures } from "./render-android-model-features.ts";
import { renderAndroid } from "./render-android.ts";
import { renderWeb } from "./render-web.ts";

const SOURCE_DIR = path.join(ROOT_DIR, MESSAGE_DIR);
const LOCALE_DIR = path.join(ROOT_DIR, "web/src/i18n/locales");
const ANDROID_RESOURCE_DIR = path.join(ROOT_DIR, "android-native/src/main/res");
const ANDROID_MODEL_FEATURES_KT = path.join(
    ROOT_DIR,
    "android-native/build/generated/source/i18n/io/github/mistvesper/lemma/i18n/ModelFeatureResources.kt",
);
const ANDROID_VALUE_DIRS = { en: "values", zh: "values-zh" } as const;

function main(): void {
    const entries = readI18nSources(SOURCE_DIR);
    const problems = checkGaps(entries, readCatalog());
    if (problems.length > 0) {
        throw new Error(`Untracked gaps:\n  ${problems.join("\n  ")}`);
    }
    const locales = renderWeb(entries);
    const android = renderAndroid(entries);
    for (const language of ["en", "zh"] as const) {
        write(
            path.join(LOCALE_DIR, `${language}.json`),
            `${JSON.stringify(locales[language], null, 4)}\n`,
        );
        write(
            path.join(
                ANDROID_RESOURCE_DIR,
                ANDROID_VALUE_DIRS[language],
                "strings.xml",
            ),
            android[language],
        );
    }
    write(ANDROID_MODEL_FEATURES_KT, renderAndroidModelFeatures(entries));
}

function write(file: string, content: string): void {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, content, "utf8");
    console.log(`Generated ${path.relative(ROOT_DIR, file)}`);
}

main();
