import assert from "node:assert/strict";
import test from "node:test";

import { readI18nSource } from "./read-i18n.ts";
import { renderAndroidModelFeatures } from "./render-android-model-features.ts";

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
