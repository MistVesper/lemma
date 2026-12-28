interface FeatureGroup {
    id: string;
    title: Record<"en" | "zh", string>;
    /** The `<domain>` parts of the ids that belong to the group. */
    domains: readonly string[];
}

/** The groups of the catalog, in the order `features.yaml` lists them. */
export const FEATURE_GROUPS = [
    { id: "turn", title: { en: "Turns", zh: "轮" }, domains: ["turn"] },
    {
        id: "tree",
        title: { en: "Conversation tree", zh: "会话树" },
        domains: ["tree"],
    },
    {
        id: "session",
        title: { en: "Sessions", zh: "会话" },
        domains: ["session"],
    },
    {
        id: "provider",
        title: { en: "Providers & models", zh: "服务商与模型" },
        domains: ["provider", "model"],
    },
    {
        id: "environment",
        title: {
            en: "Web, environment & appearance",
            zh: "网页搜索与抓取、执行环境与外观",
        },
        domains: ["web", "environment", "app"],
    },
    { id: "tool", title: { en: "Tools", zh: "工具" }, domains: ["tool"] },
] as const satisfies readonly FeatureGroup[];

export type FeatureGroupId = (typeof FEATURE_GROUPS)[number]["id"];

/** The group of `featureId`, or `undefined` for an unknown domain. */
export function groupOf(featureId: string): FeatureGroupId | undefined {
    const domain = featureId.split(".")[0];
    return FEATURE_GROUPS.find(({ domains }) =>
        domains.some((each) => each === domain),
    )?.id;
}
