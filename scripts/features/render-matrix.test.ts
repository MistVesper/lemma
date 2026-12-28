import assert from "node:assert/strict";
import test from "node:test";

import { readI18nSource } from "../i18n/read-i18n.ts";
import type { Journey } from "./check-journeys.ts";
import { parseCatalog } from "./feature-catalog.ts";
import { renderMatrix } from "./render-matrix.ts";

const TEXT = { en: "Text", zh: "文案" };

function journey(client: Journey["client"], ...featureIds: string[]): Journey {
    return { client, file: "journeys", name: "a journey", featureIds };
}

const SOURCES = {
    features: parseCatalog(`
turn.send: { title: Send | stream, zh: 发送, uses: [surface.Submit, wire.GetDraft], web: yes, android: yes }
turn.params: { title: Set parameters, zh: 设置参数, web: yes, android: { gap: 232 } }
app.engine-failure: { title: Explain a failure, zh: 说明原因, web: { na: Served by the daemon }, desktop: yes, android: yes }
`),
    journeys: [
        journey("web", "turn.send"),
        journey("web", "turn.send", "turn.params"),
        journey("android", "turn.send"),
    ],
    entries: readI18nSource(
        {
            session: {
                params: { ...TEXT, platforms: ["web"], gap: 232 },
                noParams: { ...TEXT, platforms: ["web"], gap: 232 },
                emptyTitle: { ...TEXT, platforms: ["android"], gap: 305 },
                showList: {
                    ...TEXT,
                    platforms: ["android"],
                    surface: "mobile-shell",
                },
            },
        },
        "fixture.yaml",
    ),
};

function sectionsOf(page: string): string {
    return page.slice(page.indexOf("## "));
}

void test("renderMatrix counts statuses, groups gaps by issue, and lists each group", () => {
    assert.equal(
        sectionsOf(renderMatrix(SOURCES, "en")),
        String.raw`## Client overview

| Client | Supported | Open gaps | N/A | Journey-verified |
| --- | --- | --- | --- | --- |
| Web | 2 | 0 | 1 | 2 / 2 |
| Desktop | 3 | 0 | 0 | 0 / 3 |
| Android | 2 | 1 | 0 | 1 / 2 |

## Open cross-client gaps

| Issue | Affected clients | Blocked features | Single-platform strings |
| --- | --- | --- | --- |
| [#232](https://github.com/MistVesper/lemma/issues/232) | Android | ~turn.params~ | 2 |
| [#305](https://github.com/MistVesper/lemma/issues/305) | — | — | 1 |

## Turns

| Feature ID | Capability | Engine / tool contract | Web | Desktop | Android | E2E journeys |
| --- | --- | --- | --- | --- | --- | --- |
| ~turn.send~ | Send \| stream | ~surface.Submit~, ~wire.GetDraft~ | Yes | Yes | Yes | Web 2 · Android 1 |
| ~turn.params~ | Set parameters | — | Yes | Yes | Gap [#232](https://github.com/MistVesper/lemma/issues/232) | Web 1 |

## Web, environment & appearance

| Feature ID | Capability | Engine / tool contract | Web | Desktop | Android | E2E journeys |
| --- | --- | --- | --- | --- | --- | --- |
| ~app.engine-failure~ | Explain a failure | — | N/A | Yes | Yes | — |
`.replaceAll("~", "`"),
    );
});

void test("renderMatrix renders the Chinese page with Chinese titles", () => {
    const page = renderMatrix(SOURCES, "zh");
    assert.ok(page.startsWith("# 能力矩阵\n\n[English](matrix.md) | 中文\n"));
    assert.ok(
        page.includes(
            "| `turn.params` | 设置参数 | — | 支持 | 支持 | 未完成 [#232](https://github.com/MistVesper/lemma/issues/232) | 网页端 1 |",
        ),
    );
    assert.deepEqual(page.match(/^## .+$/gmu), [
        "## 客户端概览",
        "## 未完成的跨客户端差异",
        "## 轮",
        "## 网页搜索与抓取、执行环境与外观",
    ]);
});
