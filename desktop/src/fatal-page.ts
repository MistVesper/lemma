import { APP_ORIGIN } from "./app-origin";

/** Address the restart button of the fatal page navigates to. */
export const RESTART_URL = `${APP_ORIGIN}/restart`;

export interface FatalPageColors {
    readonly background: string;
    readonly foreground: string;
}

/** Texts of the fatal page; the page escapes them. */
export interface FatalPageTexts {
    readonly language: string;
    readonly title: string;
    readonly hint: string;
    /** Diagnostic of the failure. */
    readonly detail: string;
    readonly logLabel: string;
    readonly logDirectory: string;
    readonly restartLabel: string;
}

export function escapeHtml(value: string): string {
    return value
        .replaceAll("&", "&amp;")
        .replaceAll("<", "&lt;")
        .replaceAll(">", "&gt;")
        .replaceAll('"', "&quot;")
        .replaceAll("'", "&#39;");
}

/**
 * The page a window shows when the engine cannot run, as a `data:` URL that
 * holds no script. Its top edge drags the window.
 */
export function fatalPageDataUrl(
    texts: FatalPageTexts,
    { background, foreground }: FatalPageColors,
): string {
    const html = `<!doctype html><html lang="${escapeHtml(texts.language)}"><head><meta charset="utf-8"><title>Lemma</title>
<style>
body{margin:0;font:14px/1.5 system-ui,sans-serif;background:${background};color:${foreground}}
header{position:fixed;inset:0 0 auto;height:40px;-webkit-app-region:drag}
main{box-sizing:border-box;min-height:100vh;padding:56px 24px 24px;display:flex;flex-direction:column;gap:12px;align-items:center;justify-content:center;text-align:center}
h1{font-size:16px;font-weight:600;margin:0}
p{margin:0;max-width:560px;overflow-wrap:anywhere}
.quiet{opacity:0.7}
code{font-family:ui-monospace,Consolas,monospace;font-size:13px}
a{margin-top:4px;padding:6px 14px;border-radius:8px;background:${foreground};color:${background};font-weight:500;text-decoration:none}
a:focus-visible{outline:2px solid ${foreground};outline-offset:2px}
</style></head>
<body><header></header><main>
<h1>${escapeHtml(texts.title)}</h1>
<p>${escapeHtml(texts.hint)}</p>
<p class="quiet"><code>${escapeHtml(texts.detail)}</code></p>
<p class="quiet">${escapeHtml(texts.logLabel)}<br><code>${escapeHtml(texts.logDirectory)}</code></p>
<a href="${RESTART_URL}">${escapeHtml(texts.restartLabel)}</a>
</main></body></html>`;
    return `data:text/html;charset=utf-8,${encodeURIComponent(html)}`;
}
