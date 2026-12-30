/** Returns the platform-specific file name of the desktop engine addon. */
export function addonFile(): string {
    if (process.platform === "win32") {
        return "lemma_napi.dll";
    }
    if (process.platform === "darwin") {
        return "liblemma_napi.dylib";
    }
    return "liblemma_napi.so";
}
