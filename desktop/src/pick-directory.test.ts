import { BrowserWindow } from "electron";
import type { OpenDialogOptions, OpenDialogReturnValue } from "electron";
import { beforeEach, expect, it, vi } from "vitest";

import { pickDirectory } from "./pick-directory";

const mocks = vi.hoisted(() => ({
    showOpenDialog:
        vi.fn<
            (
                window: BrowserWindow,
                options: OpenDialogOptions,
            ) => Promise<OpenDialogReturnValue>
        >(),
}));

vi.mock("electron", () => ({
    BrowserWindow: class {
        id = 1;
    },
    dialog: { showOpenDialog: mocks.showOpenDialog },
}));

const window = new BrowserWindow();

beforeEach(() => {
    mocks.showOpenDialog.mockReset();
});

it("returns the directory chosen in the window's native picker", async () => {
    mocks.showOpenDialog.mockResolvedValue({
        canceled: false,
        filePaths: ["C:\\work\\project"],
    });

    await expect(pickDirectory(window)).resolves.toBe("C:\\work\\project");
    expect(mocks.showOpenDialog).toHaveBeenCalledWith(window, {
        properties: ["openDirectory"],
    });
});

it("returns null when the picker is canceled", async () => {
    mocks.showOpenDialog.mockResolvedValue({ canceled: true, filePaths: [] });

    await expect(pickDirectory(window)).resolves.toBeNull();
});

it("returns null when the picker has no selection", async () => {
    mocks.showOpenDialog.mockResolvedValue({ canceled: false, filePaths: [] });

    await expect(pickDirectory(window)).resolves.toBeNull();
});
