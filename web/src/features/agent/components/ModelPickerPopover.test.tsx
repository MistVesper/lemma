import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import type { ParamState } from "@/gen/wire/ParamState";
import { paramControls } from "@/surface/surface";
import { wireEndpoint, wireModel, wireProvider } from "@/testing/wire";

import { isRequestParam } from "../param-surfaces";
import { ModelPickerPopover } from "./ModelPickerPopover";

type PickerProps = Parameters<typeof ModelPickerPopover>[0];

const pick = async (user: UserEvent, select: string, option: string) => {
    await user.click(screen.getByRole("combobox", { name: select }));
    await user.click(await screen.findByRole("option", { name: option }));
};

it("handles ModelPickerPopover groups, provider settings, and empty states", async () => {
    const user = userEvent.setup();
    const onOpenProviders = vi.fn<() => void>();
    const onSelectModel =
        vi.fn<(selection: { endpointId: string; model: string }) => void>();

    function Harness({
        initialModel,
        providers,
    }: {
        initialModel: { endpointId: string; model: string } | null;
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
            initialModel={{
                endpointId: "p1:openai-chat-completions",
                model: "m1",
            }}
            providers={[
                wireProvider({
                    id: "p1",
                    name: "Acme",
                    models: [
                        wireModel({ id: "m1", name: "Model One" }),
                        wireModel({ id: "m2" }),
                        wireModel({ id: "m-off", enabled: false }),
                    ],
                }),
                wireProvider({
                    id: "p2",
                    name: "DisabledCo",
                    enabled: false,
                    models: [wireModel({ id: "m3" })],
                }),
                wireProvider({ id: "p3", name: "EmptyEnabled" }),
            ]}
        />,
    );

    await user.click(screen.getByRole("button", { name: "Model One" }));
    expect(
        (await screen.findByRole("option", { name: /Model One/u })).textContent,
    ).toBe("Model Onem1");
    const searchWithModels = await screen.findByRole("combobox", {
        name: "Search models…",
    });
    expect(screen.queryByRole("option", { name: "m-off" })).toBeNull();
    await user.type(searchWithModels, "zzz");
    expect(await screen.findByText("No matching models")).toBeDefined();
    await user.clear(searchWithModels);
    await user.click(screen.getByRole("button", { name: "Manage providers" }));
    expect(onOpenProviders).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Model One" }));
    await user.click(await screen.findByRole("option", { name: "m2" }));
    expect(onSelectModel).toHaveBeenCalledWith({
        endpointId: "p1:openai-chat-completions",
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
    expect(await screen.findByText("No providers yet")).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Manage providers" }));
    expect(onOpenProviders).toHaveBeenCalledTimes(2);

    rerender(
        <Harness
            key="disabled"
            initialModel={null}
            providers={[
                wireProvider({
                    id: "p2",
                    name: "DisabledOnly",
                    enabled: false,
                }),
                wireProvider({
                    id: "p3",
                    models: [wireModel({ enabled: false })],
                }),
            ]}
        />,
    );
    await user.click(screen.getByRole("button", { name: "Select model" }));
    const search = await screen.findByRole("combobox", {
        name: "Search models…",
    });
    await user.type(search, "zzz");
    expect(await screen.findByText("No enabled models")).toBeDefined();
    expect(screen.queryByText("DisabledOnly")).toBeNull();
    expect(
        screen.getByRole("button", { name: "Manage providers" }),
    ).toBeDefined();
});

it("switches the selected model's levels above the search and names the first one on the trigger", async () => {
    const user = userEvent.setup();
    const onChangeParam = vi.fn<PickerProps["onChangeParam"]>();
    const model = wireModel({
        id: "m1",
        name: "Model One",
        params: [
            {
                key: "reasoning_effort",
                domain: {
                    kind: "enum",
                    values: ["low", "high"],
                    default_value: "low",
                },
            },
            { key: "enable_thinking", domain: { kind: "bool" } },
            {
                key: "temperature",
                domain: { kind: "float_range", min: 0, max: 2 },
            },
        ],
    });

    function Harness() {
        const [open, setOpen] = useState(false);
        const [stored, setStored] = useState<Record<string, ParamState>>({});
        return (
            <ModelPickerPopover
                open={open}
                onOpenChange={setOpen}
                model={{
                    endpointId: "p1:openai-chat-completions",
                    model: "m1",
                }}
                providers={[wireProvider({ id: "p1", models: [model] })]}
                params={paramControls(
                    "openai-chat-completions",
                    model.params,
                    stored,
                ).filter(isRequestParam)}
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
    expect(onChangeParam).toHaveBeenLastCalledWith("reasoning_effort", {
        kind: "choice",
        on: true,
        value: "high",
    });
    expect(
        screen.getByRole("button", { name: "Model One · high" }),
    ).toBeDefined();

    await pick(user, "Reasoning effort", "Not sent");
    expect(onChangeParam).toHaveBeenLastCalledWith("reasoning_effort", {
        kind: "choice",
        on: false,
        value: "high",
    });
    expect(screen.getByRole("button", { name: "Model One" })).toBeDefined();

    await pick(user, "Thinking switch", "Off false");
    expect(onChangeParam).toHaveBeenLastCalledWith("enable_thinking", {
        kind: "bool",
        on: true,
        value: false,
    });

    await pick(user, "Thinking switch", "Not sent");
    expect(onChangeParam).toHaveBeenLastCalledWith("enable_thinking", {
        kind: "bool",
        on: false,
        value: false,
    });
});

const responses = (enabled: boolean, name = "GPT") =>
    wireEndpoint("relay", {
        apiFormat: "openai-responses",
        enabled,
        models: [wireModel({ id: "m1", name })],
    });

const renderOpenPicker = (
    providers: PickerProps["providers"],
    model: PickerProps["model"] = null,
) => {
    const onSelectModel = vi.fn<PickerProps["onSelectModel"]>();
    render(
        <ModelPickerPopover
            open
            onOpenChange={vi.fn<PickerProps["onOpenChange"]>()}
            model={model}
            providers={providers}
            params={[]}
            onSelectModel={onSelectModel}
            onChangeParam={vi.fn<PickerProps["onChangeParam"]>()}
            onOpenProviders={vi.fn<() => void>()}
        />,
    );
    return onSelectModel;
};

const groupNames = () =>
    screen
        .getAllByRole("group")
        .map(
            (group) => group.querySelector("[role=presentation]")?.textContent,
        );

it("groups the models by enabled endpoint under the provider name and API format", async () => {
    const user = userEvent.setup();
    const onSelectModel = renderOpenPicker(
        [
            wireProvider({
                id: "relay",
                name: "Relay",
                endpoints: [
                    responses(true, "m1"),
                    wireEndpoint("relay", { models: [wireModel()] }),
                    wireEndpoint("relay", {
                        apiFormat: "anthropic-messages",
                        enabled: false,
                        models: [wireModel({ id: "off" })],
                    }),
                ],
            }),
            wireProvider({ id: "idle", name: "Idle", enabled: false }),
            wireProvider({
                id: "acme",
                name: "Acme",
                apiFormat: "google-generative-ai",
                models: [wireModel({ id: "g1" })],
            }),
        ],
        { endpointId: "relay:openai-responses", model: "m1" },
    );

    const search = await screen.findByRole("combobox");
    expect(groupNames()).toEqual([
        "RelayResponses",
        "RelayChat Completions",
        "AcmeGoogle",
    ]);
    expect(screen.queryByText(/ · /u)).toBeNull();
    expect(screen.queryByRole("option", { name: "off" })).toBeNull();
    const options = screen.getAllByRole("option", { name: "m1" });
    expect(
        options.map((option) => option.getAttribute("aria-selected")),
    ).toEqual(["true", "false"]);

    await user.type(search, "chat");
    expect(groupNames()).toEqual(["RelayChat Completions"]);
    await user.clear(search);
    await user.type(search, "acme");
    expect(groupNames()).toEqual(["AcmeGoogle"]);
    await user.clear(search);

    await user.click(
        within(
            screen.getByRole("group", { name: "Relay Chat Completions" }),
        ).getByRole("option"),
    );
    expect(onSelectModel).toHaveBeenCalledExactlyOnceWith({
        endpointId: "relay:openai-chat-completions",
        model: "m1",
    });
});

it.each([
    ["another endpoint offers the same name", responses(true), "GPTResponses"],
    ["only a disabled endpoint does", responses(true, "Other"), "Other"],
])("names the API format on the trigger once %s", (_, endpoint, text) => {
    renderOpenPicker(
        [
            wireProvider({
                id: "relay",
                endpoints: [
                    endpoint,
                    wireEndpoint("relay", {
                        models: [wireModel({ id: "gpt", name: "GPT" })],
                    }),
                    wireEndpoint("relay", {
                        apiFormat: "anthropic-messages",
                        enabled: false,
                        models: [wireModel({ id: "m1", name: "Other" })],
                    }),
                ],
            }),
        ],
        { endpointId: "relay:openai-responses", model: "m1" },
    );

    expect(document.querySelector("[aria-haspopup=dialog]")?.textContent).toBe(
        text,
    );
});
