import claude from "@lobehub/icons-static-svg/icons/claude-color.svg";
import deepseek from "@lobehub/icons-static-svg/icons/deepseek-color.svg";
import gemini from "@lobehub/icons-static-svg/icons/gemini-color.svg";
import kimi from "@lobehub/icons-static-svg/icons/kimi-color.svg";
import openai from "@lobehub/icons-static-svg/icons/openai.svg";
import qwen from "@lobehub/icons-static-svg/icons/qwen-color.svg";
import zhipu from "@lobehub/icons-static-svg/icons/zhipu-color.svg";

/** Model vendors with a LobeHub brand mark. */
export type ModelBrand =
    | "openai"
    | "claude"
    | "gemini"
    | "deepseek"
    | "zhipu"
    | "kimi"
    | "qwen";

const COLOR_MARKS: Record<Exclude<ModelBrand, "openai">, string> = {
    claude,
    gemini,
    deepseek,
    zhipu,
    kimi,
    qwen,
};

interface ModelBrandIconProps {
    brand: ModelBrand | undefined;
    fallback: string;
}

/**
 * 20px LobeHub brand mark of a model vendor; single-color marks follow the text
 * color, and unknown vendors show the first letter of `fallback`.
 */
export function ModelBrandIcon({ brand, fallback }: ModelBrandIconProps) {
    if (brand === undefined) {
        return (
            <span
                aria-hidden="true"
                className="flex size-5 shrink-0 items-center justify-center rounded-sm bg-muted text-caption font-medium text-muted-foreground uppercase"
            >
                {fallback.slice(0, 1)}
            </span>
        );
    }
    if (brand === "openai") {
        return (
            <span
                aria-hidden="true"
                data-slot="model-brand-icon"
                className="size-5 shrink-0 bg-current mask-(--model-brand-mark) mask-contain mask-center mask-no-repeat"
                style={{ "--model-brand-mark": `url("${openai}")` }}
            />
        );
    }
    return (
        <img
            alt=""
            aria-hidden="true"
            data-slot="model-brand-icon"
            src={COLOR_MARKS[brand]}
            className="size-5 shrink-0"
        />
    );
}
