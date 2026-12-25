import { createCodePlugin } from "@streamdown/code";

/**
 * The Shiki plugin of every code block; its themes keep token colors, comments
 * included, at 4.5:1 or more on `surface`.
 */
export const codeHighlighter = createCodePlugin({
    themes: ["github-light-default", "github-dark-default"],
});
