import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import { WebSearchMode } from "@/gen/lemma/v1/agent_pb";

import { ComposerPlusMenu } from "./ComposerPlusMenu";

it("picks the web search mode, with built-in search only for models that mount it", async () => {
    const user = userEvent.setup();
    const onWebSearchModeChange = vi.fn<(mode: WebSearchMode) => void>();
    const { rerender } = render(
        <ComposerPlusMenu
            webSearchMode={WebSearchMode.TOOL}
            builtinWebSearch={false}
            onWebSearchModeChange={onWebSearchModeChange}
        />,
    );

    await user.click(screen.getByRole("button", { name: "More options" }));
    expect(
        (
            await screen.findByRole("menuitemradio", { name: "Local tools" })
        ).getAttribute("aria-checked"),
    ).toBe("true");
    expect(
        screen
            .getByRole("menuitemradio", { name: "Model built-in" })
            .getAttribute("aria-disabled"),
    ).toBe("true");
    expect(
        screen.getByText("Built-in web search is unavailable for this model."),
    ).toBeDefined();
    expect(screen.queryByRole("menuitemcheckbox")).toBeNull();
    await user.click(screen.getByRole("menuitemradio", { name: "Off" }));
    expect(onWebSearchModeChange).toHaveBeenCalledWith(WebSearchMode.OFF);

    rerender(
        <ComposerPlusMenu
            webSearchMode={WebSearchMode.OFF}
            builtinWebSearch
            onWebSearchModeChange={onWebSearchModeChange}
        />,
    );
    await user.click(screen.getByRole("button", { name: "More options" }));
    const builtin = await screen.findByRole("menuitemradio", {
        name: "Model built-in",
    });
    expect(
        screen.queryByText(
            "Built-in web search is unavailable for this model.",
        ),
    ).toBeNull();
    await user.click(builtin);
    expect(onWebSearchModeChange).toHaveBeenLastCalledWith(
        WebSearchMode.BUILTIN,
    );
});

it("switches the advanced parameter pane when the session has one", async () => {
    const user = userEvent.setup();
    const onToggle = vi.fn<() => void>();
    render(
        <ComposerPlusMenu
            webSearchMode={WebSearchMode.OFF}
            builtinWebSearch={false}
            onWebSearchModeChange={vi.fn<(mode: WebSearchMode) => void>()}
            paramsPane={{ open: true, onToggle }}
        />,
    );

    await user.click(screen.getByRole("button", { name: "More options" }));
    const item = await screen.findByRole("menuitemcheckbox", {
        name: "Advanced parameters",
    });
    expect(item.getAttribute("aria-checked")).toBe("true");
    await user.click(item);
    expect(onToggle).toHaveBeenCalledOnce();
});
