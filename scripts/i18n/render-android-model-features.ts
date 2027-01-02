import type { MessageEntry } from "./message-entry.ts";
import { androidName } from "./render-android.ts";

const NOTICE =
    "Generated from i18n/messages by scripts/i18n/gen-i18n.ts. Direct changes are overwritten by the generator.";

/**
 * Renders `ModelFeatureResources.kt` mapping engine `modelFeature` keys to
 * Android string resource IDs for labels, descriptions, and option labels.
 */
export function renderAndroidModelFeatures(
    entries: readonly MessageEntry[],
): string {
    const labels = new Map<string, string>();
    const descriptions = new Map<string, string>();
    const options = new Map<string, string>();
    const optionOverrides = new Map<string, string>();

    for (const entry of entries) {
        if (!entry.platforms.includes("android")) {
            continue;
        }
        const [namespace, key, field, option] = entry.keyPath;
        if (
            namespace !== "modelFeature" ||
            key === undefined ||
            field === undefined
        ) {
            continue;
        }
        const resource = `R.string.${androidName(entry.keyPath)}`;
        if (key === "option") {
            options.set(field, resource);
        } else if (field === "option" && option !== undefined) {
            optionOverrides.set(`${key}.${option}`, resource);
        } else if (field === "label") {
            labels.set(key, resource);
        } else if (field === "desc") {
            descriptions.set(key, resource);
        }
    }

    return [
        `// ${NOTICE}`,
        "",
        "package io.github.mistvesper.lemma.i18n",
        "",
        "import androidx.annotation.StringRes",
        "import io.github.mistvesper.lemma.R",
        "",
        renderLookup("modelFeatureLabel", labels),
        "",
        renderLookup("modelFeatureDescription", descriptions),
        "",
        "@StringRes",
        "fun modelFeatureOptionLabel(paramKey: String, wireValue: String): Int? {",
        "    val option = wireValue.lowercase()",
        '    return optionOverride("$paramKey.$option") ?: sharedOption(option)',
        "}",
        "",
        renderLookup("optionOverride", optionOverrides, "private "),
        "",
        renderLookup("sharedOption", options, "private "),
        "",
    ].join("\n");
}

function renderLookup(
    name: string,
    mapping: ReadonlyMap<string, string>,
    visibility = "",
): string {
    const branches = [...mapping.entries()]
        .toSorted(([a], [b]) => a.localeCompare(b))
        .map(([key, resource]) => `        "${key}" -> ${resource}`);
    return [
        "@StringRes",
        `${visibility}fun ${name}(key: String): Int? =`,
        "    when (key) {",
        ...branches,
        "        else -> null",
        "    }",
    ].join("\n");
}
