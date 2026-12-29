import { describe, expect, it } from "vitest";

import { cn } from "./cn";

describe("cn", () => {
    it("preserves text color utilities alongside every typography role", () => {
        for (const role of [
            "caption",
            "small",
            "body",
            "reading",
            "title",
            "display",
        ]) {
            expect(cn("text-text", `text-${role}`)).toBe(
                `text-text text-${role}`,
            );
            expect(cn(`text-${role}`, "text-text-secondary")).toBe(
                `text-${role} text-text-secondary`,
            );
        }
    });

    it("merges competing typography roles in favor of the last one", () => {
        expect(cn("text-body", "text-title")).toBe("text-title");
    });
});
