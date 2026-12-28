import type { Client } from "./feature-catalog.ts";

export type MatrixLanguage = "en" | "zh";

export interface MatrixText {
    intro: readonly string[];
    clients: Record<Client, string>;
    overview: string;
    overviewHeader: readonly string[];
    gaps: string;
    gapHeader: readonly string[];
    featureHeader: readonly string[];
    yes: string;
    gap: string;
    na: string;
    /** Joins the items of a list inside a cell. */
    separator: string;
}

/** Fixed text of the capability matrix pages. */
export const MATRIX_TEXT: Record<MatrixLanguage, MatrixText> = {
    en: {
        intro: [
            "# Capability matrix",
            "",
            "English | [中文](matrix.zh.md)",
            "",
            "Generated from [features.yaml](features.yaml), the client journey tags, and `i18n/messages/*.yaml` by `just features-gen`. The [feature catalog](README.md) defines the statuses and tags.",
        ],
        clients: { web: "Web", desktop: "Desktop", android: "Android" },
        overview: "Client overview",
        overviewHeader: [
            "Client",
            "Supported",
            "Open gaps",
            "N/A",
            "Journey-verified",
        ],
        gaps: "Open cross-client gaps",
        gapHeader: [
            "Issue",
            "Affected clients",
            "Blocked features",
            "Single-platform strings",
        ],
        featureHeader: [
            "Feature ID",
            "Capability",
            "Engine / tool contract",
            "Web",
            "Desktop",
            "Android",
            "E2E journeys",
        ],
        yes: "Yes",
        gap: "Gap",
        na: "N/A",
        separator: ", ",
    },
    zh: {
        intro: [
            "# 能力矩阵",
            "",
            "[English](matrix.md) | 中文",
            "",
            "由 `just features-gen` 根据 [features.yaml](features.yaml)、客户端旅程标签与 `i18n/messages/*.yaml` 生成。状态与标签的定义见[功能目录](README.zh.md)。",
        ],
        clients: { web: "网页端", desktop: "桌面端", android: "Android" },
        overview: "客户端概览",
        overviewHeader: ["客户端", "已支持", "未完成", "不适用", "旅程已验证"],
        gaps: "未完成的跨客户端差异",
        gapHeader: ["Issue", "受影响的客户端", "受阻的功能", "单平台文案数"],
        featureHeader: [
            "功能 ID",
            "能力",
            "引擎与工具契约",
            "网页端",
            "桌面端",
            "Android",
            "端到端旅程",
        ],
        yes: "支持",
        gap: "未完成",
        na: "不适用",
        separator: "、",
    },
};
