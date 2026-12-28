import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, Link, RouterProvider } from "react-router";
import { beforeEach, expect, it, vi } from "vitest";

import type { Environment } from "@/gen/wire/Environment";
import type { UpdateEnvironmentRequest } from "@/gen/wire/UpdateEnvironmentRequest";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { rpcFailure } from "@/testing/engine";
import { TooltipProvider } from "@/ui";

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
const failedSave = () => screen.findByRole("button", { name: "Save failed" });
const saved = () =>
    waitFor(() => {
        expect(
            screen
                .getAllByRole("status")
                .some(({ textContent }) => textContent === "Saved"),
        ).toBe(true);
    });

/** Moves the focus out of every row, which saves what was typed. */
const leaveRow = () => {
    const user = userEvent.setup();
    return user.click(screen.getByRole("heading", { level: 1 }));
};

/** Stores what is sent, trimming paths and names as the engine does. */
const storeSent = ({
    shell: chosen,
    extraPath,
    variables,
}: UpdateEnvironmentRequest): Promise<Environment> =>
    Promise.resolve({
        ...EMPTY,
        ...(chosen !== undefined && { shell: chosen, resolvedShell: chosen }),
        extraPath: extraPath.map((path) => path.trim()),
        variables: variables.map(({ key, value }) => ({
            key: key.trim(),
            value,
        })),
    });

beforeEach(() => {
    vi.resetAllMocks();
    useEnvironmentStore.setState(useEnvironmentStore.getInitialState());
    rpc.getEnvironment.mockResolvedValue(STORED);
    rpc.updateEnvironment.mockImplementation(storeSent);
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

it("saves a removed row at once and an edited row once it is left", async () => {
    const user = renderPanel();

    await user.click(await button("Remove /opt/tools"));
    expect(rpc.updateEnvironment).toHaveBeenCalledExactlyOnceWith({
        extraPath: ["/opt/node/bin"],
        variables: STORED.variables,
    });

    await user.click(await button("Add variable"));
    await user.type(keyInput(2), " LANG ");
    await user.click(valueInput(2));
    await user.type(valueInput(2), "C");
    expect(rpc.updateEnvironment).toHaveBeenCalledOnce();
    await leaveRow();
    expect(rpc.updateEnvironment).toHaveBeenLastCalledWith({
        extraPath: ["/opt/node/bin"],
        variables: [...STORED.variables, { key: " LANG ", value: "C" }],
    });

    await user.type(pathInput(0), "/ {Enter}");
    expect(rpc.updateEnvironment).toHaveBeenLastCalledWith(
        expect.objectContaining({ extraPath: ["/opt/node/bin/ "] }),
    );
    await saved();
    expect(paths()).toEqual(["/opt/node/bin/"]);
    expect(values("Name")).toEqual(["HTTP_PROXY", "TOKEN", "LANG"]);
});

it("keeps the focus and the typed text while a save runs", async () => {
    const answer = Promise.withResolvers<Environment>();
    rpc.updateEnvironment.mockReturnValueOnce(answer.promise);
    const user = renderPanel();
    await button("Add directory");

    await user.type(pathInput(0), "/a{Enter}");
    const field = pathInput(0);
    expect(field.disabled).toBe(false);
    await user.keyboard("/b");
    answer.resolve({ ...STORED, extraPath: ["/opt/tools/a", "/opt/node/bin"] });
    await saved();

    expect(pathInput(0)).toBe(field);
    expect(document.activeElement).toBe(field);
    expect(field.value).toBe("/opt/tools/a/b");
    await leaveRow();
    expect(rpc.updateEnvironment.mock.lastCall?.[0].extraPath).toEqual([
        "/opt/tools/a/b",
        "/opt/node/bin",
    ]);
});

it("leaves out added rows that are still blank and sends emptied ones", async () => {
    rpc.updateEnvironment.mockRejectedValueOnce(
        rpcFailure({
            invalid_fields: [
                { field: { environment_path: { index: 1 } }, rule: "required" },
            ],
        }),
    );
    const user = renderPanel();
    await user.click(await button("Add directory"));
    await user.click(await button("Add directory"));
    await user.click(await button("Add variable"));
    await leaveRow();
    expect(rpc.updateEnvironment).not.toHaveBeenCalled();

    await user.type(pathInput(3), "/new");
    await user.clear(pathInput(1));
    await leaveRow();

    expect(rpc.updateEnvironment.mock.calls.at(-1)?.[0]).toEqual({
        extraPath: ["/opt/tools", "", "/new"],
        variables: STORED.variables,
    });
});

it("marks the row the engine names behind a blank one", async () => {
    const user = renderPanel();
    await user.click(await button("Add directory"));
    await user.click(await button("Add directory"));
    rpc.updateEnvironment.mockRejectedValueOnce(
        rpcFailure({
            invalid_fields: [
                { field: { environment_path: { index: 2 } }, rule: "taken" },
            ],
        }),
    );

    await user.type(pathInput(3), "/opt/tools{Enter}");

    await failedSave();
    expect(errorBeside(pathInput(2))).toEqual([]);
    expect(errorBeside(pathInput(3))).toEqual([
        "PATH directory is already taken",
    ]);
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

it("sends nothing for an edit that was taken back", async () => {
    const user = renderPanel();
    await button("Add directory");

    await user.type(valueInput(1), "s{Backspace}");
    await leaveRow();

    expect(rpc.updateEnvironment).not.toHaveBeenCalled();
});

it("marks the refused rows until they are edited, also after another row is removed", async () => {
    const refused = rpcFailure({
        invalid_fields: [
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
    });
    rpc.updateEnvironment.mockRejectedValueOnce(refused);
    const user = renderPanel();
    await button("Add directory");
    await user.clear(keyInput(1));
    await user.type(keyInput(1), "HTTP_PROXY");
    await leaveRow();

    expect(await screen.findByText("Model is required")).toBeDefined();
    expect(errorBeside(keyInput(1))).toEqual([
        "Variable name is already taken",
    ]);
    expect(errorBeside(valueInput(0))).toEqual([
        "Variable value is not in a valid format",
    ]);

    const answer = Promise.withResolvers<Environment>();
    rpc.updateEnvironment.mockReturnValueOnce(answer.promise);
    await user.click(await button("Remove /opt/tools"));
    expect(errorBeside(keyInput(1))).toEqual([
        "Variable name is already taken",
    ]);
    await user.type(valueInput(0), "/");
    expect(errorBeside(valueInput(0))).toEqual([]);
    expect(errorBeside(keyInput(1))).toEqual([
        "Variable name is already taken",
    ]);

    answer.resolve({ ...STORED, extraPath: ["/opt/node/bin"] });
    await waitFor(() => {
        expect(screen.queryAllByRole("alert")).toEqual([]);
    });
});

it("keeps the draft and names the failure until it is reverted", async () => {
    rpc.updateEnvironment.mockRejectedValueOnce(
        new RpcError(ENGINE_DISCONNECTED),
    );
    const user = renderPanel();
    await user.click(await button("Remove TOKEN"));

    await user.click(await failedSave());
    expect(
        await screen.findByText("Connection failed, try again"),
    ).toBeDefined();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(values("Name")).toEqual(["HTTP_PROXY"]);

    await user.click(await button("Revert changes"));
    expect(values("Name")).toEqual(["HTTP_PROXY", "TOKEN"]);
    expect(screen.queryByRole("button", { name: "Save failed" })).toBeNull();
});

it("offers the installed shells and saves the chosen one", async () => {
    const user = renderPanel();
    await button("Add directory");
    expect(shell().textContent).toBe("Auto (PowerShell 7 (pwsh))");

    await user.click(shell());
    await user.click(await screen.findByRole("option", { name: "Git Bash" }));

    const settings = {
        extraPath: STORED.extraPath,
        variables: STORED.variables,
    };
    expect(rpc.updateEnvironment).toHaveBeenLastCalledWith({
        shell: "git-bash",
        ...settings,
    });
    await saved();
    expect(shell().textContent).toBe("Git Bash");

    await user.click(shell());
    await user.click(
        await screen.findByRole("option", {
            name: "Auto (PowerShell 7 (pwsh))",
        }),
    );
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

    expect(
        await screen.findAllByText("Shell is not in a valid format"),
    ).toHaveLength(1);
    expect(shell().getAttribute("aria-invalid")).toBe("true");

    await user.click(shell());
    await user.click(await screen.findByRole("option", { name: /^Auto/u }));
    expect(screen.queryByText("Shell is not in a valid format")).toBeNull();
});

it("saves on the way out and asks only when the save is refused", async () => {
    const router = createMemoryRouter([
        {
            path: "/",
            element: (
                <TooltipProvider>
                    <Link to="/other">Leave</Link>
                    <EnvironmentPanel />
                </TooltipProvider>
            ),
        },
        { path: "/other", element: <p>Another page</p> },
    ]);
    render(<RouterProvider router={router} />);
    const user = userEvent.setup();
    rpc.updateEnvironment
        .mockRejectedValueOnce(new RpcError(ENGINE_DISCONNECTED))
        .mockRejectedValueOnce(new RpcError(ENGINE_DISCONNECTED));
    await button("Add directory");
    await user.type(pathInput(0), "/a");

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
    expect(paths()).toEqual(["/opt/tools/a", "/opt/node/bin"]);

    await user.click(screen.getByRole("link", { name: "Leave" }));
    expect(await screen.findByText("Another page")).toBeDefined();
    expect(rpc.updateEnvironment).toHaveBeenCalledTimes(3);
});
