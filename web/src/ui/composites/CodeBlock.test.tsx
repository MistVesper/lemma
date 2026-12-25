import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";

import { CodeBlock } from "./CodeBlock";

const renderBlock = (code: string, language: string) =>
    render(
        <CodeBlock
            code={code}
            language={language}
            actions={<button type="button">Copy code</button>}
            wrapLabel="Wrap lines"
        />,
    ).container;

const body = (container: HTMLElement): HTMLElement => {
    const element = container.querySelector(
        '[data-slot="code-block"] [data-streamdown="code-block-body"]',
    );
    if (!(element instanceof HTMLElement)) {
        throw new TypeError("Missing code block body");
    }
    return element;
};

it("colors the tokens of a known language", async () => {
    const container = renderBlock("const a = 1;", "ts");

    await waitFor(
        () => {
            const tokens =
                body(container).querySelectorAll<HTMLElement>(
                    "code > span > span",
                );
            const colors = Array.from(tokens, ({ style }) =>
                style.getPropertyValue("--sdm-c"),
            );
            expect(colors).not.toContain("inherit");
            expect(new Set(colors).size).toBeGreaterThan(1);
        },
        { timeout: 10_000 },
    );
    expect(screen.getByRole("button", { name: "Copy code" })).toBeDefined();
}, 15_000);

it("shows code with fences of its own at full height", () => {
    const code = "````md\n```ts\nx\n```\n````";
    const container = renderBlock(code, "");

    expect(container.querySelectorAll("code > span")).toHaveLength(5);
    expect(body(container).textContent).toContain("````md");
    expect(body(container).style.maxHeight).toBe("");
});

it("toggles line wrapping", async () => {
    const user = userEvent.setup();
    const container = renderBlock("a".repeat(500), "");
    const block = container.querySelector<HTMLElement>(
        '[data-slot="code-block"]',
    );
    const toggle = screen.getByRole("button", { name: "Wrap lines" });
    expect(block?.dataset.wrapped).toBeUndefined();

    await user.click(toggle);
    expect(block?.dataset.wrapped).toBe("");
    expect(toggle.getAttribute("aria-pressed")).toBe("true");

    await user.click(toggle);
    expect(block?.dataset.wrapped).toBeUndefined();
});
