import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";

import { Wordmark } from "./Wordmark";

it("renders vector wordmark scales with accessible label and lambda mark", () => {
    const { rerender } = render(<Wordmark label="Lemma" />);

    const wordmark = screen.getByRole("img", { name: "Lemma" });
    expect(wordmark.dataset.slot).toBe("wordmark");
    expect(wordmark.dataset.size).toBe("default");
    expect(wordmark.querySelector("mask")).not.toBeNull();
    expect(wordmark.querySelectorAll("path")).toHaveLength(6);

    rerender(
        <Wordmark
            label="Lemma"
            size="splash"
        />,
    );
    expect(screen.getByRole("img", { name: "Lemma" }).dataset.size).toBe(
        "splash",
    );

    rerender(
        <Wordmark
            label="Lemma"
            size="hero"
        />,
    );
    expect(screen.getByRole("img", { name: "Lemma" }).dataset.size).toBe(
        "hero",
    );
});
