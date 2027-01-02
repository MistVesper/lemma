/** Lucide icons generated as Android drawables, in alphabetical order. */
export const ANDROID_ICONS: readonly string[] = [
    "arrow-down",
    "arrow-left",
    "arrow-up",
    "bot",
    "check",
    "chevron-down",
    "chevron-right",
    "circle-question-mark",
    "clapperboard",
    "copy",
    "cpu",
    "ellipsis",
    "ellipsis-vertical",
    "eye",
    "eye-off",
    "file-text",
    "folder",
    "globe",
    "hammer",
    "history",
    "layers",
    "lightbulb",
    "menu",
    "message-circle-plus",
    "mic",
    "moon",
    "palette",
    "pencil",
    "plus",
    "refresh-cw",
    "rotate-ccw",
    "search",
    "settings",
    "sliders-horizontal",
    "sun",
    "sun-moon",
    "terminal",
    "trash-2",
    "x",
];

/** A single-color vendor mark generated as an Android drawable. */
interface AndroidBrand {
    drawable: string;
    /** File name of the LobeHub icon without its extension. */
    source: string;
    /** Indexes of the source paths left out of the drawable. */
    omittedPaths: readonly number[];
}

/** Vendor marks generated as Android drawables. */
export const ANDROID_BRANDS: readonly AndroidBrand[] = [
    { drawable: "brand_claude_mono", source: "claude", omittedPaths: [] },
    { drawable: "brand_deepseek_mono", source: "deepseek", omittedPaths: [] },
    { drawable: "brand_gemini_mono", source: "gemini", omittedPaths: [] },
    { drawable: "brand_kimi", source: "kimi", omittedPaths: [0] },
    { drawable: "brand_openai", source: "openai", omittedPaths: [] },
    { drawable: "brand_qwen_mono", source: "qwen", omittedPaths: [] },
    { drawable: "brand_zai", source: "zai", omittedPaths: [] },
];

/** Drawables maintained by hand, which the generator never writes. */
export const HAND_AUTHORED_DRAWABLES: ReadonlySet<string> = new Set([
    "brand_claude.xml",
    "brand_deepseek.xml",
    "brand_gemini.xml",
    "brand_kimi_accent.xml",
    "brand_qwen.xml",
    "icon_stop.xml",
]);
