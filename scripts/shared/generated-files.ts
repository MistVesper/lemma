import fs from "node:fs";
import path from "node:path";

export interface GeneratedFile {
    path: string;
    content: Buffer | string;
}

export interface SyncGeneratedFilesOptions {
    checkOnly: boolean;
    label: string;
    recipe: string;
    rootDir: string;
}

/**
 * Writes generated files (creating missing parent directories) or verifies
 * byte-for-byte parity when `checkOnly` is true.
 */
export function syncGeneratedFiles(
    files: readonly GeneratedFile[],
    options: SyncGeneratedFilesOptions,
): void {
    const stale: string[] = [];
    for (const file of files) {
        const expected = Buffer.isBuffer(file.content)
            ? file.content
            : Buffer.from(file.content, "utf8");
        const abs = path.join(options.rootDir, file.path);
        if (options.checkOnly) {
            const current = fs.existsSync(abs) ? fs.readFileSync(abs) : null;
            if (current === null || !current.equals(expected)) {
                stale.push(file.path);
            }
        } else {
            fs.mkdirSync(path.dirname(abs), { recursive: true });
            fs.writeFileSync(abs, expected);
            console.log(`Generated ${file.path}`);
        }
    }

    if (options.checkOnly && stale.length > 0) {
        throw new Error(
            `Out-of-date ${options.label} (run 'just ${options.recipe}'):\n  ${stale.join("\n  ")}`,
        );
    }
}
