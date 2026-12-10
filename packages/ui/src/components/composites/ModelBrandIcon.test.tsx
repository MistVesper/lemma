import claude from "@lobehub/icons-static-svg/icons/claude-color.svg";
import openai from "@lobehub/icons-static-svg/icons/openai.svg";
import { render } from "@testing-library/react";
import { expect, it } from "vitest";

import { ModelBrandIcon } from "./ModelBrandIcon";

it("draws color brand marks as images", () => {
    const { container } = render(
        <ModelBrandIcon
            brand="claude"
            fallback="Claude Opus 5.5"
        />,
    );

    const mark = container.querySelector("img");
    expect(mark?.getAttribute("src")).toBe(claude);
    expect(mark?.getAttribute("aria-hidden")).toBe("true");
});

it("masks single-color brand marks with the text color", () => {
    const { container } = render(
        <ModelBrandIcon
            brand="openai"
            fallback="GPT-5.4"
        />,
    );

    const mark = container.querySelector("[data-slot=model-brand-icon]");
    expect(mark?.tagName).toBe("SPAN");
    expect(mark?.getAttribute("style")).toContain(openai);
    expect(container.querySelector("img")).toBeNull();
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
