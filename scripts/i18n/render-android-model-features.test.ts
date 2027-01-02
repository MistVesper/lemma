import assert from "node:assert/strict";
import test from "node:test";

import { readI18nSource } from "./read-i18n.ts";
import { renderAndroidModelFeatures } from "./render-android-model-features.ts";

const text = (en: string, zh: string) => ({
    platforms: ["web", "android"],
    en,
    zh,
});

void test("renders sorted label and description lookups for Android modelFeature entries", () => {
    const entries = readI18nSource(
        {
            modelFeature: {
                tools: {
                    label: {
                        platforms: ["web", "android"],
                        en: "Tools",
                        zh: "工具",
                    },
                    desc: {
                        platforms: ["web", "android"],
                        en: "Calls tools.",
                        zh: "调用工具。",
                    },
                },
                audio_input: {
                    label: {
                        platforms: ["web", "android"],
                        en: "Audio input",
                        zh: "音频输入",
                    },
                    desc: {
                        platforms: ["web"],
                        gap: 232,
                        en: "Web only.",
                        zh: "仅网页。",
                    },
                },
            },
            provider: {
                editModel: {
                    platforms: ["web", "android"],
                    en: "Edit model",
                    zh: "编辑模型",
                },
            },
        },
        "fixture.yaml",
    );

    const rendered = renderAndroidModelFeatures(entries);
    assert.match(rendered, /package io\.github\.mistvesper\.lemma\.i18n/u);
    assert.match(
        rendered,
        /fun modelFeatureLabel\(key: String\): Int\? =\n    when \(key\) \{\n        "audio_input" -> R\.string\.model_feature_audio_input_label\n        "tools" -> R\.string\.model_feature_tools_label\n        else -> null\n    \}/u,
    );
    assert.match(
        rendered,
        /fun modelFeatureDescription\(key: String\): Int\? =\n    when \(key\) \{\n        "tools" -> R\.string\.model_feature_tools_desc\n        else -> null\n    \}/u,
    );
    assert.doesNotMatch(rendered, /edit_model/u);
});

void test("renders option labels with the overrides of a parameter first", () => {
    const entries = readI18nSource(
        {
            modelFeature: {
                option: {
                    none: text("None", "无"),
                    "24h": text("24 hours", "24 小时"),
                },
                tool_choice: {
                    label: text("Tool choice", "工具选择策略"),
                    option: { none: text("Disabled", "禁用") },
                },
            },
        },
        "fixture.yaml",
    );

    const rendered = renderAndroidModelFeatures(entries);
    assert.match(
        rendered,
        /fun modelFeatureOptionLabel\(paramKey: String, wireValue: String\): Int\? \{\n    val option = wireValue\.lowercase\(\)\n    return optionOverride\("\$paramKey\.\$option"\) \?: sharedOption\(option\)\n\}/u,
    );
    assert.match(
        rendered,
        /private fun optionOverride\(key: String\): Int\? =\n    when \(key\) \{\n        "tool_choice\.none" -> R\.string\.model_feature_tool_choice_option_none\n        else -> null/u,
    );
    assert.match(
        rendered,
        /private fun sharedOption\(key: String\): Int\? =\n    when \(key\) \{\n        "24h" -> R\.string\.model_feature_option_24h\n        "none" -> R\.string\.model_feature_option_none\n        else -> null/u,
    );
    assert.doesNotMatch(rendered, /"option" ->/u);
});
