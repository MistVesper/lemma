import { dialog } from "electron";
import type { BrowserWindow } from "electron";

export const pickDirectory = async (
    window: BrowserWindow,
): Promise<string | null> => {
    const { filePaths } = await dialog.showOpenDialog(window, {
        properties: ["openDirectory"],
    });
    return filePaths[0] ?? null;
};
