import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { DeleteWorkspaceRequest } from "@/gen/wire/DeleteWorkspaceRequest";
import type { Workspace } from "@/gen/wire/Workspace";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { rpcFailure } from "@/testing/engine";

import { useWorkspaceStore } from "./store";
import { useNewSessionDirectories } from "./useSessionDirectories";
import { deleteWorkspace, useShownPath } from "./useWorkspaces";

const rpc = vi.hoisted(() => ({
    listWorkspaces: vi.fn<() => Promise<Workspace[]>>(),
    deleteWorkspace: vi.fn<(req: DeleteWorkspaceRequest) => Promise<void>>(),
}));

vi.mock("@/rpc/clients", () => ({ sessionClient: rpc }));

const HOST = "/work/alpha";
const NOTES = { name: "notes", path: "/data/workspaces/notes" };

const status = () => useWorkspaceStore.getState().loadState.status;

beforeEach(() => {
    vi.resetAllMocks();
    localStorage.clear();
    useWorkspaceStore.setState(useWorkspaceStore.getInitialState());
    rpc.listWorkspaces.mockResolvedValue([NOTES]);
    rpc.deleteWorkspace.mockResolvedValue();
});

afterEach(() => {
    const { result } = renderHook(() => useNewSessionDirectories());
    act(() => {
        result.current.selectDirectories([]);
    });
    localStorage.clear();
});

it("shows the paths of host directories only, once the workspaces are listed", async () => {
    const { result } = renderHook(() => useShownPath());
    expect(result.current(HOST)).toBeUndefined();

    await waitFor(() => {
        expect(result.current(HOST)).toBe(HOST);
    });
    expect(result.current(NOTES.path)).toBeUndefined();
});

it("shows no path while the workspaces cannot be listed", async () => {
    rpc.listWorkspaces.mockRejectedValue(new RpcError(ENGINE_DISCONNECTED));
    const { result } = renderHook(() => useShownPath());

    await waitFor(() => {
        expect(status()).toBe("error");
    });

    expect(result.current(HOST)).toBeUndefined();
    expect(result.current(NOTES.path)).toBeUndefined();
});

it("forgets a deleted workspace and keeps one the engine refuses to delete", async () => {
    const { result } = renderHook(() => useNewSessionDirectories());
    act(() => {
        result.current.selectDirectories([NOTES.path, HOST]);
    });

    rpc.deleteWorkspace.mockRejectedValueOnce(rpcFailure("workspace_in_use"));
    await expect(deleteWorkspace(NOTES)).rejects.toThrow(RpcError);
    expect(result.current.directories).toEqual([NOTES.path, HOST]);
    expect(result.current.recentDirectories).toEqual([NOTES.path, HOST]);

    await act(() => deleteWorkspace(NOTES));
    expect(result.current.directories).toEqual([HOST]);
    expect(result.current.recentDirectories).toEqual([HOST]);
});
