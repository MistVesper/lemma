import { expect, it } from "vitest";

import { formatExactTokenCount, formatTokenCount } from "./format-token-count";

it.each([
    [0, "0"],
    [999, "999"],
    [1000, "1k"],
    [1240, "1.2k"],
    [12_345, "12.3k"],
    [128_000, "128k"],
    [999_999, "1M"],
    [1_048_576, "1M"],
    [2_560_000, "2.6M"],
])("formats %d tokens as %s", (tokens, text) => {
    expect(formatTokenCount(tokens)).toBe(text);
});

it("groups the digits of an exact count", () => {
    expect(formatExactTokenCount(1_234_567)).toBe("1,234,567");
});
