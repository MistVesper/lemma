import claudeColor from "@lobehub/icons-static-svg/icons/claude-color.svg";
import claude from "@lobehub/icons-static-svg/icons/claude.svg";
import deepseek from "@lobehub/icons-static-svg/icons/deepseek.svg";
import gemini from "@lobehub/icons-static-svg/icons/gemini.svg";
import kimiColor from "@lobehub/icons-static-svg/icons/kimi-color.svg";
import kimiColorSource from "@lobehub/icons-static-svg/icons/kimi-color.svg?raw";
import kimi from "@lobehub/icons-static-svg/icons/kimi.svg";
import openai from "@lobehub/icons-static-svg/icons/openai.svg";
import qwen from "@lobehub/icons-static-svg/icons/qwen.svg";
import zai from "@lobehub/icons-static-svg/icons/zai.svg";
import { render } from "@testing-library/react";
import { expect, it } from "vitest";

import { ModelBrandIcon } from "./ModelBrandIcon";

it("draws color brand marks as images", () => {
    const { container } = render(
        <ModelBrandIcon
            brand="anthropic"
            fallback="Claude Opus 5.5"
        />,
    );

    const mark = container.querySelector("img");
    expect(mark?.getAttribute("src")).toBe(claudeColor);
    expect(mark?.getAttribute("aria-hidden")).toBe("true");
});

it.each([
    ["openai", openai],
    ["kimi", kimi],
    ["glm", zai],
] as const)("masks the %s mark with the text color", (brand, file) => {
    const { container } = render(
        <ModelBrandIcon
            brand={brand}
            fallback="GPT-5.4"
        />,
    );

    const mark = container.querySelector("[data-slot=model-brand-icon]");
    expect(mark?.tagName).toBe("SPAN");
    expect(mark?.classList.contains("bg-current")).toBe(true);
    expect(mark?.getAttribute("style")).toContain(file);
});

it.each([
    ["openai", openai],
    ["anthropic", claude],
    ["gemini", gemini],
    ["deepseek", deepseek],
    ["glm", zai],
    ["kimi", kimi],
    ["qwen", qwen],
] as const)(
    "masks the compact %s mark without color artwork",
    (brand, file) => {
        const { container } = render(
            <ModelBrandIcon
                brand={brand}
                fallback=""
                size="compact"
            />,
        );

        const mark = container.querySelector("[data-slot=model-brand-icon]");
        expect(mark?.classList.contains("bg-current")).toBe(true);
        expect(mark?.getAttribute("style")).toContain(file);
        expect(mark?.className.includes("clip-path")).toBe(brand === "kimi");
        expect(container.querySelector("img")).toBeNull();
    },
);

it("keeps the blue dot of the color artwork on the Kimi mark only", () => {
    const { container } = render(
        <>
            <ModelBrandIcon
                brand="openai"
                fallback="GPT-5.4"
            />
            <ModelBrandIcon
                brand="kimi"
                fallback="Kimi K2.5"
            />
        </>,
    );

    const accents = container.querySelectorAll("img");
    expect(accents).toHaveLength(1);
    expect(accents[0]?.getAttribute("src")).toBe(kimiColor);
    expect(accents[0]?.className).toContain("clip-path");
    expect(kimiColorSource).toContain('fill="#1783FF"');
});

it("shows the first letter for unknown vendors", () => {
    const { container } = render(
        <ModelBrandIcon
            brand={undefined}
            fallback="mistral-large"
        />,
    );

    expect(container.textContent).toBe("m");
    expect(container.querySelector("[data-slot=model-brand-icon]")).toBeNull();
});
