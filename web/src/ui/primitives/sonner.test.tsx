import { act, render, screen } from "@testing-library/react";
import { toast } from "sonner";
import { expect, it } from "vitest";

import { Toaster } from "./sonner";

it("shows toasts sent while it is mounted", async () => {
    render(<Toaster />);

    act(() => {
        toast.error("Could not save");
    });

    expect(await screen.findByText("Could not save")).toBeDefined();
});

it("keeps the line breaks of a title that lists several failures", async () => {
    render(<Toaster />);

    act(() => {
        toast.error(
            "Provider ID is required\nBase URL is not in a valid format",
        );
    });

    const title = await screen.findByText(/Provider ID is required/u);

    expect(title.className).toContain("whitespace-pre-line");
});

it("lets a long message shrink and wrap inside the toast", async () => {
    render(<Toaster />);

    act(() => {
        toast.error("无法保存服务商：接口地址格式无效；请检查后重试");
    });

    const title = await screen.findByText(/无法保存服务商/u);
    const content = title.closest("[data-content]");

    expect(content?.className).toContain("wrap-break-word");
    expect(content?.className).not.toContain("flex-none");
});

it("stands in the bottom right corner", async () => {
    render(<Toaster />);

    act(() => {
        toast.error("Could not rename");
    });

    const title = await screen.findByText("Could not rename");
    const host = title.closest<HTMLElement>("[data-sonner-toaster]");

    expect(host?.dataset).toMatchObject({
        xPosition: "right",
        yPosition: "bottom",
    });
});
