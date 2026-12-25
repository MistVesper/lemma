import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import { i18n } from "@/i18n";

import { Markdown } from "./Markdown";

afterEach(async () => {
    await i18n.changeLanguage("en");
});

it("renders emphasis, inline code, and plain code blocks", async () => {
    const { container } = render(
        <Markdown>
            {"Use **bold** and `inline`.\n\n```ts\nconst a = 1;\n```"}
        </Markdown>,
    );

    expect((await screen.findByText("bold")).dataset.streamdown).toBe("strong");
    expect(screen.getByText("inline").dataset.streamdown).toBe("inline-code");
    expect(
        container.querySelector('[data-streamdown="code-block"]'),
    ).not.toBeNull();
});

it("fades streaming text in behind a caret", () => {
    const { container } = render(
        <Markdown streaming>{"Partial answer"}</Markdown>,
    );

    expect(container.querySelector("p")?.textContent).toBe("Partial answer");
    expect(container.querySelectorAll("[data-sd-animate]").length).toBe(2);
});

it("follows the last paragraph with the end mark", () => {
    render(
        <Markdown endMark={<span data-testid="end-mark" />}>
            {"First.\n\nLast."}
        </Markdown>,
    );

    const mark = screen.getByTestId("end-mark");
    expect(mark.parentElement?.previousElementSibling?.textContent).toBe(
        "First.Last.",
    );
});

it("adds code actions beside the copy button of fenced code blocks", async () => {
    const onOpen = vi.fn<(code: string, language: string) => void>();

    render(
        <Markdown
            renderCodeActions={(block) => (
                <button
                    type="button"
                    onClick={() => onOpen(block.code, block.language)}
                >
                    Open
                </button>
            )}
        >
            {[
                "```ts startLine=5",
                "const a = 1;",
                "```",
                "",
                "```py noLineNumbers",
                "print(1)",
                "```",
                "",
                "```",
                "plain",
                "```",
                "",
                "```txt",
                "```",
                "",
                "```mermaid",
                "graph TD; A-->B;",
                "```",
            ].join("\n")}
        </Markdown>,
    );

    const opens = await screen.findAllByRole("button", { name: "Open" });
    for (const open of opens) {
        expect(open.parentElement?.querySelectorAll("button")).toHaveLength(2);
        fireEvent.click(open);
    }
    expect(onOpen.mock.calls).toEqual([
        ["const a = 1;\n", "ts"],
        ["print(1)\n", "py"],
        ["plain\n", ""],
        ["", "txt"],
    ]);
});

it("starts all new words of a fast stream at once and briefly", () => {
    const row = `| ${"cell ".repeat(40)}| ${"值".repeat(40)} |\n`;
    const { container } = render(
        <Markdown streaming>
            {`| a | b |\n| --- | --- |\n${row.repeat(10)}`}
        </Markdown>,
    );

    const words = [
        ...container.querySelectorAll<HTMLElement>("td [data-sd-animate]"),
    ];
    expect(words.length).toBeGreaterThan(500);
    for (const word of words) {
        expect(word.style.getPropertyValue("--sd-delay")).toBe("");
        expect(word.style.getPropertyValue("--sd-duration")).toBe("120ms");
    }
});

it("shows long code blocks without a height cap", async () => {
    const { container } = render(
        <Markdown>{`\`\`\`ts\n${"x;\n".repeat(200)}\`\`\``}</Markdown>,
    );
    await screen.findByRole("button", { name: "Copy code" });

    const body = container.querySelector<HTMLElement>(
        '[data-streamdown="code-block-body"]',
    );
    expect(body?.style.maxHeight).toBe("");
    expect(body?.className).not.toContain("overflow-y-auto");
});

it("names the copy button and the external link prompt in the active language", async () => {
    await i18n.changeLanguage("zh");
    render(
        <Markdown>
            {"[docs](https://example.com)\n\n```ts\nconst a = 1;\n```"}
        </Markdown>,
    );

    expect(
        await screen.findByRole("button", { name: "复制代码" }),
    ).toBeDefined();
    fireEvent.click(screen.getByText("docs"));
    expect(await screen.findByText("打开外部链接？")).toBeDefined();
    expect(screen.getByText("即将访问外部网站。")).toBeDefined();
    expect(screen.getByText("打开链接")).toBeDefined();
    expect(screen.getByText("复制链接")).toBeDefined();
});
