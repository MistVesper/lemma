import { expect, it } from "vitest";

import { escapeHtml, fatalPageDataUrl } from "./fatal-page";

it("escapes HTML metacharacters in error details", () => {
    expect(escapeHtml(`<script>alert("x" & 'y')</script>`)).toBe(
        "&lt;script&gt;alert(&quot;x&quot; &amp; &#39;y&#39;)&lt;/script&gt;",
    );
});

it("encodes a themed fatal data URL with escaped detail text", () => {
    const url = fatalPageDataUrl("<img src=x onerror=alert(1)>", {
        background: "#111111",
        foreground: "#eeeeee",
    });

    expect(url.startsWith("data:text/html;charset=utf-8,")).toBe(true);
    const decoded = decodeURIComponent(
        url.slice("data:text/html;charset=utf-8,".length),
    );
    expect(decoded).toContain("&lt;img src=x onerror=alert(1)&gt;");
    expect(decoded).not.toContain("<img");
    expect(decoded).toContain("background:#111111;color:#eeeeee");
});
