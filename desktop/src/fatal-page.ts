export interface FatalPageColors {
    readonly background: string;
    readonly foreground: string;
}

export function escapeHtml(value: string): string {
    return value
        .replaceAll("&", "&amp;")
        .replaceAll("<", "&lt;")
        .replaceAll(">", "&gt;")
        .replaceAll('"', "&quot;")
        .replaceAll("'", "&#39;");
}

export function fatalPageDataUrl(
    detail: string,
    colors: FatalPageColors,
): string {
    const html = `<!doctype html><html><head><meta charset="utf-8"><title>Lemma</title></head>
<body style="margin:0;font-family:system-ui,sans-serif;background:${colors.background};color:${colors.foreground}">
<main style="display:flex;flex-direction:column;gap:12px;align-items:center;justify-content:center;height:100vh">
<h1 style="font-size:16px;font-weight:600;margin:0">Cannot start the engine</h1>
<p style="opacity:0.7;font-size:14px;margin:0">${escapeHtml(detail)}</p>
</main></body></html>`;
    return `data:text/html;charset=utf-8,${encodeURIComponent(html)}`;
}
