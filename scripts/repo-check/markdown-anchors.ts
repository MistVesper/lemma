const FENCE = /^ {0,3}(`{3,}|~{3,})/u;
const HEADING = /^ {0,3}#{1,6}\s+(.+?)(?:\s+#+)?\s*$/u;

export function headingSlug(title: string): string {
    return title
        .trim()
        .toLowerCase()
        .replaceAll(/\[([^\]]+)\]\([^)]+\)/gu, "$1")
        .replaceAll(/[`*~]/gu, "")
        .replaceAll(/[^\p{L}\p{N}\s_-]/gu, "")
        .replaceAll(/\s+/gu, "-");
}

export function extractHeadingAnchors(text: string): Set<string> {
    const anchors = new Set<string>();
    const counts = new Map<string, number>();
    let fence: string | null = null;

    for (const rawLine of text.split(/\r?\n/u)) {
        const fenceMatch = rawLine.match(FENCE);
        if (fence === null) {
            if (fenceMatch?.[1] !== undefined) {
                fence = fenceMatch[1];
                continue;
            }
            const headingMatch = rawLine.match(HEADING);
            const heading = headingMatch?.[1];
            if (heading !== undefined) {
                const base = headingSlug(heading);
                const seen = counts.get(base) ?? 0;
                counts.set(base, seen + 1);
                anchors.add(seen === 0 ? base : `${base}-${seen}`);
            }
        } else if (rawLine.trim().startsWith(fence)) {
            fence = null;
        }
    }

    return anchors;
}

function decodeAnchor(fragment: string): string {
    try {
        return decodeURIComponent(fragment);
    } catch {
        return fragment;
    }
}

export function checkMarkdownAnchor(
    where: string,
    href: string,
    targetFile: string,
    fragment: string,
    anchorsByFile: ReadonlyMap<string, ReadonlySet<string>>,
): string | null {
    if (!targetFile.endsWith(".md")) {
        return null;
    }
    const anchors = anchorsByFile.get(targetFile);
    if (anchors === undefined) {
        return null;
    }
    const decoded = decodeAnchor(fragment);
    if (anchors.has(decoded.toLowerCase()) || anchors.has(decoded)) {
        return null;
    }
    return `${where}: broken Markdown anchor \`${href}\` (no heading \`#${decoded}\` in ${targetFile})`;
}
