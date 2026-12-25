import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, Link, RouterProvider } from "react-router";
import { beforeEach, expect, it, vi } from "vitest";

import type { Environment } from "@/gen/wire/Environment";
import type { UpdateEnvironmentRequest } from "@/gen/wire/UpdateEnvironmentRequest";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { rpcFailure } from "@/testing/engine";
import { toast, Toaster, TooltipProvider } from "@/ui";

import { useEnvironmentStore } from "../store";
import { EnvironmentPanel } from "./EnvironmentPanel";

const rpc = vi.hoisted(() => ({
    getEnvironment: vi.fn<() => Promise<Environment>>(),
    updateEnvironment:
        vi.fn<(req: UpdateEnvironmentRequest) => Promise<Environment>>(),
}));

vi.mock("@/rpc/clients", () => ({ environmentClient: rpc }));

const SHELLS = [
    { id: "pwsh", label: "PowerShell 7 (pwsh)" },
    { id: "git-bash", label: "Git Bash" },
];
const STORED: Environment = {
    resolvedShell: "pwsh",
    availableShells: SHELLS,
    extraPath: ["/opt/tools", "/opt/node/bin"],
    variables: [
        { key: "HTTP_PROXY", value: "http://proxy:8080" },
        { key: "TOKEN", value: "secret" },
    ],
};
const EMPTY: Environment = {
    resolvedShell: "pwsh",
    availableShells: SHELLS,
    extraPath: [],
    variables: [],
};

const renderPanel = () => {
    render(
        <TooltipProvider>
            <Toaster />
            <EnvironmentPanel />
        </TooltipProvider>,
    );
    return userEvent.setup();
};

const button = (name: string) => screen.findByRole("button", { name });
const inputs = (name: string) =>
    screen.queryAllByRole<HTMLInputElement>("textbox", { name });
const values = (name: string) => inputs(name).map(({ value }) => value);
const paths = () => values("Absolute directory path");
const pathInput = (index: number) => inputs("Absolute directory path")[index]!;
const keyInput = (index: number) => inputs("Name")[index]!;
const valueInput = (index: number) => inputs("Value")[index]!;
const errorBeside = (input: HTMLInputElement) => {
    const row = input.closest<HTMLElement>("[class~='py-2']");
    return within(row!)
        .queryAllByRole("alert")
        .map(({ textContent }) => textContent);
};
const shell = () => screen.getByRole("combobox", { name: "Shell" });
const unsaved = () => screen.queryByText("You have unsaved changes.");

beforeEach(() => {
    vi.resetAllMocks();
    toast.dismiss();
    useEnvironmentStore.setState(useEnvironmentStore.getInitialState());
    rpc.getEnvironment.mockResolvedValue(STORED);
});

it("loads the stored directories and variables", async () => {
    renderPanel();

    expect(screen.getByRole("status", { name: "Loading…" })).toBeDefined();
    expect(
        screen.getByRole("heading", { level: 1, name: "Environment" }),
    ).toBeDefined();
    await button("Add directory");
    expect(paths()).toEqual(STORED.extraPath);
    expect(values("Name")).toEqual(["HTTP_PROXY", "TOKEN"]);
    expect(values("Value")).toEqual(["http://proxy:8080", "secret"]);
    expect(valueInput(1).type).not.toBe("password");
    expect(unsaved()).toBeNull();
});

it("loads again after a failure and notes empty lists", async () => {
    rpc.getEnvironment
        .mockRejectedValueOnce(new RpcError(ENGINE_DISCONNECTED))
        .mockResolvedValueOnce(EMPTY);
    const user = renderPanel();

    expect(
        await screen.findByText("Connection failed, try again"),
    ).toBeDefined();
    await user.click(await button("Retry"));

    expect(await screen.findByText("No directories added.")).toBeDefined();
    expect(screen.getByText("No variables added.")).toBeDefined();
});

it("saves added, edited, and removed rows and shows them as stored", async () => {
    const normalized: Environment = {
        ...EMPTY,
        extraPath: ["/opt/node/current", "/opt/go/bin"],
        variables: [
            { key: "TOKEN", value: " new " },
            { key: "LANG", value: "C" },
        ],
    };
    const answer = Promise.withResolvers<Environment>();
    rpc.updateEnvironment.mockReturnValue(answer.promise);
    const user = renderPanel();

    await user.click(await button("Remove /opt/tools"));
    await user.clear(pathInput(0));
    await user.type(pathInput(0), "/opt/node/current");
    await user.click(await button("Add directory"));
    await user.type(pathInput(1), " /opt/go/bin ");
    await user.click(await button("Remove HTTP_PROXY"));
    await user.clear(valueInput(0));
    await user.type(valueInput(0), " new ");
    await user.click(await button("Add variable"));
    await user.type(keyInput(1), " LANG ");
    await user.type(valueInput(1), "C");
    await user.click(await button("Save"));

    expect(rpc.updateEnvironment).toHaveBeenCalledExactlyOnceWith({
        extraPath: ["/opt/node/current", " /opt/go/bin "],
        variables: [
            { key: "TOKEN", value: " new " },
            { key: " LANG ", value: "C" },
        ],
    });
    expect(pathInput(0).disabled).toBe(true);
    expect(valueInput(0).disabled).toBe(true);
    answer.resolve(normalized);

    expect(await screen.findByText("Environment saved")).toBeDefined();
    expect(paths()).toEqual(normalized.extraPath);
    expect(values("Name")).toEqual(["TOKEN", "LANG"]);
    expect(values("Value")).toEqual([" new ", "C"]);
    expect(pathInput(0).disabled).toBe(false);
    expect(unsaved()).toBeNull();
});

it("focuses the row that was added", async () => {
    const user = renderPanel();
    await user.click(await button("Add directory"));
    expect(document.activeElement).toBe(pathInput(2));
    await user.keyboard("/opt/go/bin");
    expect(paths()).toEqual([...STORED.extraPath, "/opt/go/bin"]);

    await user.click(await button("Add variable"));
    expect(document.activeElement).toBe(keyInput(2));
});

it("offers to save only while the draft differs, and cancels it", async () => {
    const user = renderPanel();
    await button("Add directory");

    await user.type(valueInput(1), "s");
    expect(unsaved()).not.toBeNull();
    await user.type(valueInput(1), "{Backspace}");
    expect(unsaved()).toBeNull();

    await user.type(keyInput(0), "S");
    await user.type(pathInput(0), "/bin");
    await user.click(await button("Cancel"));

    expect(paths()).toEqual(STORED.extraPath);
    expect(values("Name")).toEqual(["HTTP_PROXY", "TOKEN"]);
    expect(unsaved()).toBeNull();
    expect(rpc.updateEnvironment).not.toHaveBeenCalled();
});

it("marks the refused rows until they are edited, also after another row is removed", async () => {
    rpc.updateEnvironment
        .mockRejectedValueOnce(
            rpcFailure({
                invalid_fields: [
                    {
                        field: { environment_path: { index: 2 } },
                        rule: "required",
                    },
                    {
                        field: { environment_variable_key: { index: 1 } },
                        rule: "taken",
                    },
                    {
                        field: { environment_variable_value: { index: 0 } },
                        rule: "malformed",
                    },
                    { field: "model", rule: "required" },
                ],
            }),
        )
        .mockResolvedValueOnce(EMPTY);
    const user = renderPanel();
    await user.click(await button("Add directory"));
    await user.clear(keyInput(1));
    await user.type(keyInput(1), "HTTP_PROXY");
    await user.click(await button("Save"));

    expect(await screen.findByText("Model is required")).toBeDefined();
    expect(paths()).toEqual([...STORED.extraPath, ""]);
    expect(errorBeside(pathInput(0))).toEqual([]);
    expect(errorBeside(pathInput(2))).toEqual(["PATH directory is required"]);
    expect(pathInput(2).getAttribute("aria-invalid")).toBe("true");
    expect(errorBeside(keyInput(1))).toEqual([
        "Variable name is already taken",
    ]);
    expect(errorBeside(valueInput(0))).toEqual([
        "Variable value is not in a valid format",
    ]);

    await user.click(await button("Remove /opt/tools"));
    expect(errorBeside(pathInput(0))).toEqual([]);
    expect(errorBeside(pathInput(1))).toEqual(["PATH directory is required"]);

    await user.type(pathInput(1), "/");
    expect(errorBeside(pathInput(1))).toEqual([]);
    expect(pathInput(1).getAttribute("aria-invalid")).toBe("false");
    await user.type(valueInput(0), "/");
    expect(errorBeside(valueInput(0))).toEqual([]);
    expect(errorBeside(keyInput(1))).toEqual([
        "Variable name is already taken",
    ]);

    await user.click(await button("Save"));
    await waitFor(() => {
        expect(screen.queryAllByRole("alert")).toEqual([]);
    });
    expect(screen.getByText("No directories added.")).toBeDefined();
});

it("keeps the draft and names the failure when saving fails", async () => {
    rpc.updateEnvironment.mockRejectedValueOnce(
        new RpcError(ENGINE_DISCONNECTED),
    );
    const user = renderPanel();
    await user.click(await button("Remove TOKEN"));
    await user.click(await button("Save"));

    expect((await screen.findByRole("alert")).textContent).toBe(
        "Connection failed, try again",
    );
    expect(values("Name")).toEqual(["HTTP_PROXY"]);

    await user.click(await button("Cancel"));
    expect(screen.queryByRole("alert")).toBeNull();
    expect(values("Name")).toEqual(["HTTP_PROXY", "TOKEN"]);
});

it("offers the installed shells and saves the chosen one", async () => {
    rpc.updateEnvironment
        .mockResolvedValueOnce({
            ...STORED,
            shell: "git-bash",
            resolvedShell: "git-bash",
        })
        .mockResolvedValueOnce(STORED);
    const user = renderPanel();
    await button("Add directory");
    expect(shell().textContent).toBe("Auto (PowerShell 7 (pwsh))");

    await user.click(shell());
    await user.click(await screen.findByRole("option", { name: "Git Bash" }));
    await user.click(await button("Save"));

    const settings = {
        extraPath: STORED.extraPath,
        variables: STORED.variables,
    };
    expect(rpc.updateEnvironment).toHaveBeenLastCalledWith({
        shell: "git-bash",
        ...settings,
    });
    await waitFor(() => {
        expect(unsaved()).toBeNull();
    });
    expect(shell().textContent).toBe("Git Bash");

    await user.click(shell());
    await user.click(
        await screen.findByRole("option", {
            name: "Auto (PowerShell 7 (pwsh))",
        }),
    );
    await user.click(await button("Save"));
    expect(rpc.updateEnvironment.mock.lastCall).toStrictEqual([settings]);
});

it("fixes the shell of a host that has only one", async () => {
    rpc.getEnvironment.mockResolvedValue({
        ...EMPTY,
        resolvedShell: "sh",
        availableShells: [{ id: "sh", label: "POSIX sh" }],
    });
    renderPanel();
    await button("Add directory");

    expect(shell().textContent).toBe("Auto (POSIX sh)");
    expect(shell().hasAttribute("disabled")).toBe(true);
});

it("marks a refused shell until another one is chosen", async () => {
    rpc.updateEnvironment.mockRejectedValueOnce(
        rpcFailure({
            invalid_fields: [{ field: "environment_shell", rule: "malformed" }],
        }),
    );
    const user = renderPanel();
    await button("Add directory");
    await user.click(shell());
    await user.click(await screen.findByRole("option", { name: "Git Bash" }));
    await user.click(await button("Save"));

    expect(
        await screen.findAllByText("Shell is not in a valid format"),
    ).toHaveLength(1);
    expect(shell().getAttribute("aria-invalid")).toBe("true");

    await user.click(shell());
    await user.click(await screen.findByRole("option", { name: /^Auto/u }));
    expect(screen.queryByText("Shell is not in a valid format")).toBeNull();
});

it("asks before leaving with unsaved changes until they are saved", async () => {
    const router = createMemoryRouter([
        {
            path: "/",
            element: (
                <TooltipProvider>
                    <Toaster />
                    <Link to="/other">Leave</Link>
                    <EnvironmentPanel />
                </TooltipProvider>
            ),
        },
        { path: "/other", element: <p>Another page</p> },
    ]);
    render(<RouterProvider router={router} />);
    const user = userEvent.setup();
    await user.click(await button("Remove /opt/tools"));

    await user.click(screen.getByRole("link", { name: "Leave" }));
    expect(
        await screen.findByText(
            "The environment changes on this page will be lost.",
        ),
    ).toBeDefined();
    await user.click(await button("Keep editing"));
    await waitFor(() => {
        expect(screen.queryByRole("alertdialog")).toBeNull();
    });
    expect(paths()).toEqual(["/opt/node/bin"]);

    const saving = Promise.withResolvers<Environment>();
    rpc.updateEnvironment.mockReturnValueOnce(saving.promise);
    await user.click(await button("Save"));
    await user.click(screen.getByRole("link", { name: "Leave" }));
    await user.click(await button("Keep editing"));
    saving.reject(new RpcError(ENGINE_DISCONNECTED));
    await waitFor(async () => {
        expect(await button("Save")).toHaveProperty("disabled", false);
    });
    expect(paths()).toEqual(["/opt/node/bin"]);

    rpc.updateEnvironment.mockResolvedValue({
        ...STORED,
        extraPath: ["/opt/node/bin"],
    });
    await user.click(await button("Save"));
    await screen.findByText("Environment saved");
    await user.click(screen.getByRole("link", { name: "Leave" }));
    expect(await screen.findByText("Another page")).toBeDefined();
});
