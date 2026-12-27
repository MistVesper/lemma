import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import { Badge } from "./badge";

it("marks an identifier up as code and other text as plain text", () => {
    render(
        <>
            <Badge mono>top_p</Badge>
            <Badge tone="warning">Legacy</Badge>
        </>,
    );

    expect(screen.getByText("top_p").tagName).toBe("CODE");
    expect(screen.getByText("Legacy").tagName).toBe("SPAN");
    expect(screen.queryByRole("button")).toBeNull();
});

it("offers a named button that removes the tag", async () => {
    const user = userEvent.setup();
    const onRemove = vi.fn<() => void>();
    render(
        <Badge
            mono
            onRemove={onRemove}
            removeLabel="Remove END"
        >
            END
        </Badge>,
    );

    await user.click(screen.getByRole("button", { name: "Remove END" }));
    expect(onRemove).toHaveBeenCalledOnce();
});
