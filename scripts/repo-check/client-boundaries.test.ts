import assert from "node:assert/strict";
import test from "node:test";

import {
    checkAndroidBoundaries,
    checkWebFeatureBoundaries,
} from "./client-boundaries.ts";

void test("checkAndroidBoundaries forbids all sibling ui feature imports while allowing ui/components", () => {
    const problems: string[] = [];
    checkAndroidBoundaries(
        [
            {
                path: "android-native/src/main/kotlin/io/github/mistvesper/lemma/ui/provider/ProviderScreen.kt",
                text: "import io.github.mistvesper.lemma.ui.session.SessionViewModel\n",
            },
            {
                path: "android-native/src/main/kotlin/io/github/mistvesper/lemma/ui/session/SessionListViewModel.kt",
                text: [
                    "import io.github.mistvesper.lemma.ui.agent.AgentViewModel",
                    "import io.github.mistvesper.lemma.ui.components.LemmaButton",
                    "import io.github.mistvesper.lemma.ui.session.SessionRow",
                ].join("\n"),
            },
            {
                path: "android-native/src/main/kotlin/io/github/mistvesper/lemma/ui/components/LemmaButton.kt",
                text: "import io.github.mistvesper.lemma.ui.session.SessionRow\n",
            },
        ],
        problems,
    );
    assert.deepEqual(problems, [
        "android-native/src/main/kotlin/io/github/mistvesper/lemma/ui/provider/ProviderScreen.kt: ui/provider cannot import sibling feature ui/session",
        "android-native/src/main/kotlin/io/github/mistvesper/lemma/ui/session/SessionListViewModel.kt: ui/session cannot import sibling feature ui/agent",
    ]);
});

void test("checkWebFeatureBoundaries forbids alias and relative sibling feature imports while allowing local and shared imports", () => {
    const problems: string[] = [];
    checkWebFeatureBoundaries(
        [
            {
                path: "web/src/features/agent/components/Stage.tsx",
                text: [
                    'import { createSession } from "@/features/session";',
                    'import { useProviders } from "@/features/provider/useProviders";',
                    'import { SessionList } from "../../session";',
                    'import { useWorkspaces } from "../../session/useWorkspaces";',
                    'const lazy = () => import("../../provider/store");',
                    '// import { ignored } from "@/features/session";',
                    '/* export { ignored } from "../../session"; */',
                    'import { useActiveSessionStore } from "../store";',
                    'import { Button } from "@/ui";',
                    'import { isModelFeatureKey } from "@/i18n/model-feature-keys";',
                ].join("\n"),
            },
            {
                path: "web/src/features/agent/store.ts",
                text: 'import { followSession } from "../session";\n',
            },
        ],
        problems,
    );
    assert.deepEqual(problems, [
        "web/src/features/agent/components/Stage.tsx: features/agent cannot import sibling feature features/session",
        "web/src/features/agent/components/Stage.tsx: features/agent cannot import sibling feature features/provider",
        "web/src/features/agent/components/Stage.tsx: features/agent cannot import sibling feature features/session",
        "web/src/features/agent/components/Stage.tsx: features/agent cannot import sibling feature features/session",
        "web/src/features/agent/components/Stage.tsx: features/agent cannot import sibling feature features/provider",
        "web/src/features/agent/store.ts: features/agent cannot import sibling feature features/session",
    ]);
});
