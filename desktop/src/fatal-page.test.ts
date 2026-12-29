import { expect, it } from "vitest";

import { fatalPageDataUrl, RESTART_URL } from "./fatal-page";

const PREFIX = "data:text/html;charset=utf-8,";

it("escapes HTML metacharacters in error details", () => {
    const url = fatalPageDataUrl(
        {
            language: "en",
            title: "Failed",
            hint: "Restart.",
            detail: `<script>alert("x" & 'y')</script>`,
            logLabel: "Logs",
            logDirectory: "/logs",
            restartLabel: "Restart",
        },
        { canvas: "#111111", text: "#eeeeee" },
    );
    const decoded = decodeURIComponent(url.slice(PREFIX.length));
    expect(decoded).toContain(
        "&lt;script&gt;alert(&quot;x&quot; &amp; &#39;y&#39;)&lt;/script&gt;",
    );
    expect(decoded).not.toContain("<script>");
});

it("encodes a themed fatal data URL with escaped texts and a restart link", () => {
    const url = fatalPageDataUrl(
        {
            language: "zh-CN",
            title: "无法启动引擎",
            hint: "请重新启动 Lemma。",
            detail: "<img src=x onerror=alert(1)>",
            logLabel: "日志目录",
            logDirectory: String.raw`C:\Users\a & b\logs`,
            restartLabel: "重新启动",
        },
        { canvas: "#111111", text: "#eeeeee" },
    );

    expect(url.startsWith(PREFIX)).toBe(true);
    const decoded = decodeURIComponent(url.slice(PREFIX.length));
    expect(decoded).toContain('<html lang="zh-CN">');
    expect(decoded).toContain("无法启动引擎");
    expect(decoded).toContain("&lt;img src=x onerror=alert(1)&gt;");
    expect(decoded).not.toContain("<img");
    expect(decoded).not.toContain("<script");
    expect(decoded).toContain(String.raw`C:\Users\a &amp; b\logs`);
    expect(decoded).toContain(`<a href="${RESTART_URL}">重新启动</a>`);
    expect(decoded).toContain("background:#111111;color:#eeeeee");
});
