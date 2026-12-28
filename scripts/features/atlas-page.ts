import type { Theme, ThemeName } from "../design-token/read-theme.ts";

/** Color roles of `design/tokens.json` the atlas uses. */
const ROLES = [
    "canvas",
    "surface-low",
    "surface",
    "fill",
    "hover",
    "text",
    "text-secondary",
    "text-tertiary",
    "border",
    "outline",
    "scrim",
] as const;

const STYLE = `
* { box-sizing: border-box; }
body { margin: 0; background: var(--canvas); color: var(--text); font: 14px/20px system-ui, "Segoe UI", "Microsoft YaHei", sans-serif; }
main { max-width: 1440px; margin: 0 auto; padding: 32px 24px 64px; }
h1 { margin: 0 0 4px; font-size: 20px; line-height: 28px; }
h2 { margin: 48px 0 16px; font-size: 20px; line-height: 28px; }
h3 { margin: 0; font-size: 16px; line-height: 24px; }
h4 { margin: 24px 0 8px; font-size: 14px; }
code { font: 12px/16px ui-monospace, Consolas, monospace; }
table { width: 100%; border-collapse: collapse; }
th, td { padding: 8px 12px; border-bottom: 1px solid var(--border); text-align: left; vertical-align: top; }
th { color: var(--text-secondary); font-weight: 500; }
.muted { color: var(--text-secondary); }
.badges { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; }
.badge { padding: 2px 8px; border-radius: 6px; background: var(--fill); color: var(--text-secondary); font-size: 12px; line-height: 16px; }
.badge.yes { color: var(--text); }
.badge.gap { background: none; box-shadow: inset 0 0 0 1px var(--outline); }
.feature { margin: 0 0 32px; padding: 20px; border: 1px solid var(--border); border-radius: 12px; background: var(--surface); }
.strip { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; margin-top: 16px; }
.column { color: var(--text-secondary); font-weight: 500; }
.key { grid-column: 1 / -1; margin-top: 8px; padding-top: 12px; border-top: 1px solid var(--border); }
.cell { display: grid; gap: 12px; align-content: start; min-width: 0; }
.card { padding: 12px; border-radius: 12px; background: var(--surface-low); }
.empty { padding: 24px 12px; border: 1px dashed var(--outline); border-radius: 12px; color: var(--text-tertiary); text-align: center; }
.frame { display: block; width: 100%; padding: 0; border: 0; border-radius: 8px; background: var(--fill); cursor: zoom-in; }
.frame:hover { background: var(--hover); }
.frame:focus-visible { outline: 2px solid var(--text); outline-offset: 2px; }
.frame img { display: block; width: 100%; height: 320px; object-fit: contain; }
.label { margin: 8px 0 0; }
details { margin-top: 8px; font-size: 12px; line-height: 16px; }
summary { cursor: pointer; }
dl { display: grid; grid-template-columns: auto 1fr; gap: 4px 12px; margin: 8px 0 0; }
dt { color: var(--text-secondary); }
dd { margin: 0; overflow-wrap: anywhere; white-space: pre-wrap; }
dialog { max-width: 96vw; max-height: 96vh; padding: 0; border: 0; border-radius: 12px; background: var(--surface); }
dialog::backdrop { background: var(--scrim); }
dialog img { display: block; cursor: zoom-out; }
`;

/** Shows the frame a reader clicks at full size until the next click. */
const SCRIPT = `
const dialog = document.querySelector("dialog");
const preview = dialog.querySelector("img");
document.addEventListener("click", ({ target }) => {
    const frame = target.closest(".frame");
    if (frame) {
        const { src, alt } = frame.querySelector("img");
        Object.assign(preview, { src, alt });
        dialog.showModal();
    } else if (target.closest("dialog")) {
        dialog.close();
    }
});
`;

/** A complete HTML page around `body` that loads nothing else. */
export function atlasPage(
    themes: Record<ThemeName, Theme>,
    body: string,
): string {
    return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<meta name="color-scheme" content="light dark">
<title>Lemma journey atlas</title>
<link rel="icon" href="data:,">
<style>
:root { ${declarations(themes.light)} }
@media (prefers-color-scheme: dark) { :root { ${declarations(themes.dark)} } }
${STYLE}</style>
</head>
<body>
<main>
${body}
</main>
<dialog aria-label="Full-size frame"><img alt=""></dialog>
<script>${SCRIPT}</script>
</body>
</html>
`;
}

function declarations(theme: Theme): string {
    return ROLES.map((role) => {
        const color = theme.get(role);
        if (color === undefined) {
            throw new Error(`design/tokens.json has no ${role} color`);
        }
        return `--${role}: ${color};`;
    }).join(" ");
}
