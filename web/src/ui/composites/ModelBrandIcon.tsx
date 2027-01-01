import claude from "@lobehub/icons-static-svg/icons/claude-color.svg";
import deepseek from "@lobehub/icons-static-svg/icons/deepseek-color.svg";
import gemini from "@lobehub/icons-static-svg/icons/gemini-color.svg";
import kimiColor from "@lobehub/icons-static-svg/icons/kimi-color.svg";
import kimi from "@lobehub/icons-static-svg/icons/kimi.svg";
import openai from "@lobehub/icons-static-svg/icons/openai.svg";
import qwen from "@lobehub/icons-static-svg/icons/qwen-color.svg";
import zhipu from "@lobehub/icons-static-svg/icons/zhipu-color.svg";

import { cn } from "@/ui/lib/cn";

/** Model vendors with a LobeHub brand mark. */
export type ModelBrand =
    | "openai"
    | "claude"
    | "gemini"
    | "deepseek"
    | "zhipu"
    | "kimi"
    | "qwen";

/** Marks that follow the text color, which an image file cannot inherit. */
const TEXT_MARKS = { openai, kimi };

const COLOR_MARKS = { claude, gemini, deepseek, zhipu, qwen };

interface ModelBrandIconProps {
    brand: ModelBrand | undefined;
    fallback: string;
    /** `compact` fits the mark into a tag. */
    size?: "default" | "compact" | undefined;
}

/**
 * LobeHub brand mark of a model vendor, 20px or a `compact` 14px. The OpenAI
 * mark and the letter of the Kimi mark follow the text color, while the dot in
 * the corner of the Kimi mark keeps its blue; unknown vendors show the first
 * letter of `fallback`.
 */
export function ModelBrandIcon({
    brand,
    fallback,
    size = "default",
}: ModelBrandIconProps) {
    const sizeClass = size === "compact" ? "size-3.5" : "size-5";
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
    if (brand === "openai" || brand === "kimi") {
        return (
            <span
                aria-hidden="true"
                data-slot="model-brand-icon"
                className={cn(
                    "shrink-0 bg-current mask-(--model-brand-mark) mask-contain mask-center mask-no-repeat",
                    sizeClass,
                )}
                style={{ "--model-brand-mark": `url("${TEXT_MARKS[brand]}")` }}
            >
                {brand === "kimi" && (
                    <img
                        alt=""
                        src={kimiColor}
                        className="size-full [clip-path:inset(0_0_82%_82%)]"
                    />
                )}
            </span>
        );
    }
    return (
        <img
            alt=""
            aria-hidden="true"
            data-slot="model-brand-icon"
            src={COLOR_MARKS[brand]}
            className={cn("shrink-0", sizeClass)}
        />
    );
}
