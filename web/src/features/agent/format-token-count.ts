const COMPACT = new Intl.NumberFormat("en", {
    notation: "compact",
    maximumFractionDigits: 1,
});
const EXACT = new Intl.NumberFormat("en");

/** Formats a token count compactly as `999`, `1.2k`, `128k`, or `1M`. */
export function formatTokenCount(tokens: number): string {
    return COMPACT.format(tokens).replace("K", "k");
}

/** Formats a token count in full as `1,240`. */
export function formatExactTokenCount(tokens: number): string {
    return EXACT.format(tokens);
}
