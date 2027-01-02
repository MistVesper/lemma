import claudeColor from "@lobehub/icons-static-svg/icons/claude-color.svg";
import claude from "@lobehub/icons-static-svg/icons/claude.svg";
import deepseekColor from "@lobehub/icons-static-svg/icons/deepseek-color.svg";
import deepseek from "@lobehub/icons-static-svg/icons/deepseek.svg";
import geminiColor from "@lobehub/icons-static-svg/icons/gemini-color.svg";
import gemini from "@lobehub/icons-static-svg/icons/gemini.svg";
import kimiColor from "@lobehub/icons-static-svg/icons/kimi-color.svg";
import kimi from "@lobehub/icons-static-svg/icons/kimi.svg";
import openai from "@lobehub/icons-static-svg/icons/openai.svg";
import qwenColor from "@lobehub/icons-static-svg/icons/qwen-color.svg";
import qwen from "@lobehub/icons-static-svg/icons/qwen.svg";
import glm from "@lobehub/icons-static-svg/icons/zai.svg";

import { cn } from "@/ui/lib/cn";

/** Model vendors with a LobeHub brand mark. */
type ModelBrand =
    | "openai"
    | "anthropic"
    | "gemini"
    | "deepseek"
    | "glm"
    | "kimi"
    | "qwen";

/** Marks drawn in the text color, which an image file cannot inherit. */
const MONO_MARKS: Record<ModelBrand, string> = {
    openai,
    anthropic: claude,
    gemini,
    deepseek,
    glm,
    kimi,
    qwen,
};

/** Artwork of the brands that have colors of their own. */
const COLOR_MARKS: Partial<Record<ModelBrand, string>> = {
    anthropic: claudeColor,
    gemini: geminiColor,
    deepseek: deepseekColor,
    qwen: qwenColor,
};

const SIZE_CLASSES = {
    compact: "size-3.25",
    default: "size-5",
    header: "size-6",
};

interface ModelBrandIconProps {
    brand: ModelBrand | undefined;
    fallback: string;
    /** `compact` fits the mark into a tag, and `header` leads a dialog title. */
    size?: keyof typeof SIZE_CLASSES | undefined;
}

/**
 * LobeHub brand mark of a model vendor: 20px, a 24px `header`, or a `compact`
 * 13px, which takes the text color and leaves out the dot of the Kimi mark.
 * Larger marks keep their brand colors, except that OpenAI, GLM, and the letter
 * of Kimi follow the text color. Unknown vendors show the first letter of
 * `fallback`.
 */
export function ModelBrandIcon({
    brand,
    fallback,
    size = "default",
}: ModelBrandIconProps) {
    const sizeClass = SIZE_CLASSES[size];
    if (brand === undefined) {
        return (
            <span
                aria-hidden="true"
                className={cn(
                    "flex shrink-0 items-center justify-center rounded-sm bg-fill text-caption font-medium text-text-secondary uppercase",
                    sizeClass,
                )}
            >
                {fallback.slice(0, 1)}
            </span>
        );
    }
    const compact = size === "compact";
    const colorMark = compact ? undefined : COLOR_MARKS[brand];
    if (colorMark !== undefined) {
        return (
            <img
                alt=""
                aria-hidden="true"
                data-slot="model-brand-icon"
                src={colorMark}
                className={cn("shrink-0", sizeClass)}
            />
        );
    }
    return (
        <span
            aria-hidden="true"
            data-slot="model-brand-icon"
            className={cn(
                "shrink-0 bg-current mask-(--model-brand-mark) mask-contain mask-center mask-no-repeat",
                sizeClass,
                brand === "kimi" &&
                    compact &&
                    "[clip-path:polygon(0_0,82%_0,82%_18%,100%_18%,100%_100%,0_100%)]",
            )}
            style={{ "--model-brand-mark": `url("${MONO_MARKS[brand]}")` }}
        >
            {brand === "kimi" && !compact && (
                <img
                    alt=""
                    src={kimiColor}
                    className="size-full [clip-path:inset(0_0_82%_82%)]"
                />
            )}
        </span>
    );
}
