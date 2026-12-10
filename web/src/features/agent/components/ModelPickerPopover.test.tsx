import { create } from "@bufbuild/protobuf";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import { requestParams } from "@/features/provider";
import type { ModelFeatures, ParamState } from "@/features/provider";
import {
    OpenaiChatFeaturesSchema,
    OpenaiReasoningEffort,
} from "@/gen/lemma/v1/openai_chat_pb";

import { ModelPickerPopover } from "./ModelPickerPopover";

type PickerProps = Parameters<typeof ModelPickerPopover>[0];

const pick = async (user: UserEvent, select: string, option: string) => {
    await user.click(screen.getByRole("combobox", { name: select }));
    await user.click(await screen.findByRole("option", { name: option }));
};

it("handles ModelPickerPopover groups, disabled providers, and empty states", async () => {
    const user = userEvent.setup();
    const onOpenProviders = vi.fn<() => void>();
    const onSelectModel =
        vi.fn<(selection: { providerId: string; model: string }) => void>();

    function Harness({
        initialModel,
        providers,
    }: {
        initialModel: { providerId: string; model: string } | null;
        providers: PickerProps["providers"];
    }) {
        const [open, setOpen] = useState(false);
        const [model, setModel] = useState(initialModel);
        return (
            <ModelPickerPopover
                open={open}
                onOpenChange={setOpen}
                model={model}
                providers={providers}
                params={[]}
                onSelectModel={(next) => {
                    setModel(next);
                    onSelectModel(next);
                }}
                onChangeParam={vi.fn<PickerProps["onChangeParam"]>()}
                onOpenProviders={onOpenProviders}
            />
        );
    }

    const { rerender } = render(
        <Harness
            initialModel={{ providerId: "p1", model: "m1" }}
            providers={[
                {
                    id: "p1",
                    name: "Acme",
                    enabled: true,
                    models: [
                        { id: "m1", name: "Model One" },
                        { id: "m2", name: "m2" },
                    ],
                },
                {
                    id: "p2",
                    name: "DisabledCo",
                    enabled: false,
                    models: [{ id: "m3", name: "m3" }],
                },
                { id: "p3", name: "EmptyEnabled", enabled: true, models: [] },
            ]}
        />,
    );

    await user.click(screen.getByRole("button", { name: "Model One" }));
    expect(
        (await screen.findByRole("option", { name: /Model One/u })).textContent,
    ).toBe("Model Onem1");
    await user.click(
        screen.getByRole("button", { name: "Disabled · Settings" }),
    );
    expect(onOpenProviders).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Model One" }));
    await user.click(await screen.findByRole("option", { name: "m2" }));
    expect(onSelectModel).toHaveBeenCalledWith({
        providerId: "p1",
        model: "m2",
    });

    rerender(
        <Harness
            key="empty"
            initialModel={null}
            providers={[]}
        />,
    );
    await user.click(screen.getByRole("button", { name: "Select model" }));
    expect(await screen.findByText("No provider")).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Open settings" }));
    expect(onOpenProviders).toHaveBeenCalledTimes(2);

    rerender(
        <Harness
            key="disabled"
            initialModel={null}
            providers={[
                { id: "p2", name: "DisabledOnly", enabled: false, models: [] },
            ]}
        />,
    );
    await user.click(screen.getByRole("button", { name: "Select model" }));
    const search = await screen.findByRole("searchbox", {
        name: "Search models…",
    });
    await user.type(search, "zzz");
    expect(
        await screen.findByText("No models match the current filter."),
    ).toBeDefined();
});

it("switches the selected model's levels above the search and names the first one on the trigger", async () => {
    const user = userEvent.setup();
    const onChangeParam = vi.fn<PickerProps["onChangeParam"]>();
    const features: ModelFeatures = {
        case: "openaiChat",
        value: create(OpenaiChatFeaturesSchema, {
            reasoningEffort: {
                values: [OpenaiReasoningEffort.LOW, OpenaiReasoningEffort.HIGH],
                defaultValue: OpenaiReasoningEffort.LOW,
            },
            enableThinking: {},
            temperature: { min: 0, max: 2 },
        }),
    };

    function Harness() {
        const [open, setOpen] = useState(false);
        const [stored, setStored] = useState<Record<string, ParamState>>({});
        return (
            <ModelPickerPopover
                open={open}
                onOpenChange={setOpen}
                model={{ providerId: "p1", model: "m1" }}
                providers={[
                    {
                        id: "p1",
                        name: "Acme",
                        enabled: true,
                        models: [{ id: "m1", name: "Model One" }],
                    },
                ]}
                params={requestParams(features, stored)}
                onSelectModel={vi.fn<PickerProps["onSelectModel"]>()}
                onChangeParam={(name, state) => {
                    onChangeParam(name, state);
                    setStored((current) => ({ ...current, [name]: state }));
                }}
                onOpenProviders={vi.fn<() => void>()}
            />
        );
    }

    render(<Harness />);
    await user.click(screen.getByRole("button", { name: "Model One · low" }));
    expect(
        await screen.findByRole("combobox", { name: "Thinking switch" }),
    ).toBeDefined();
    expect(screen.queryByRole("combobox", { name: "Temperature" })).toBeNull();

    await pick(user, "Reasoning effort", "high");
    expect(onChangeParam).toHaveBeenLastCalledWith("reasoningEffort", {
        kind: "number",
        on: true,
        value: OpenaiReasoningEffort.HIGH,
    });
    expect(
        screen.getByRole("button", { name: "Model One · high" }),
    ).toBeDefined();

    await pick(user, "Reasoning effort", "Not sent");
    expect(onChangeParam).toHaveBeenLastCalledWith("reasoningEffort", {
        kind: "number",
        on: false,
        value: OpenaiReasoningEffort.HIGH,
    });
    expect(screen.getByRole("button", { name: "Model One" })).toBeDefined();

    await pick(user, "Thinking switch", "false");
    expect(onChangeParam).toHaveBeenLastCalledWith("enableThinking", {
        kind: "bool",
        on: true,
        value: false,
    });

    await pick(user, "Thinking switch", "Not sent");
    expect(onChangeParam).toHaveBeenLastCalledWith("enableThinking", {
        kind: "bool",
        on: false,
        value: false,
    });
});
