import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import { LoadFailure } from "./LoadFailure";

it.each(["page", "inline"] as const)(
    "names the failure and retries in the %s layout",
    async (layout) => {
        const user = userEvent.setup();
        const onRetry = vi.fn<() => void>();
        render(
            <LoadFailure
                layout={layout}
                onRetry={onRetry}
            >
                Internal error
            </LoadFailure>,
        );

        expect(screen.getByText("Internal error")).toBeDefined();
        await user.click(screen.getByRole("button", { name: "Retry" }));
        expect(onRetry).toHaveBeenCalledOnce();
    },
);
