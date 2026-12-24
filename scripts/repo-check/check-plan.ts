export interface CheckSelection {
    commands: string[];
    consentRequired: string[];
}

const CONSENT_COMMANDS = new Set([
    "just rust-lint-check",
    "just rust-test",
    "just mobile-android-lint-check",
    "just mobile-android-build",
    "just mobile-android-test",
]);
const RUST_WORKSPACE_FILES =
    /^(?:Cargo\.toml$|Cargo\.lock$|rustfmt\.toml$|clippy\.toml$)/u;
const RUST_CRATE = /^crates\/(lemma-[^/]+)\//u;
const CORE_COPY_FILE = /^i18n\/messages\/(?:failure|modelFeature)\.yaml$/u;
const DOC_FILE = /(?:\.md$|\.pairing\.yaml$)/u;

export function selectChecks(
    changedFiles: readonly string[],
    crateDependents: Readonly<Record<string, readonly string[]>>,
): CheckSelection {
    const ordered: string[] = [];
    const add = (...commands: string[]) => {
        for (const command of commands) {
            if (!ordered.includes(command)) {
                ordered.push(command);
            }
        }
    };
    const addRecipes = (...recipes: string[]) => {
        for (const recipe of recipes) {
            add(`just ${recipe}`);
        }
    };

    const touches = (pattern: RegExp) =>
        changedFiles.some((f) => pattern.test(f));
    const nonDocFiles = changedFiles.filter((file) => !DOC_FILE.test(file));
    const touchesCode = (pattern: RegExp) =>
        nonDocFiles.some((f) => pattern.test(f));

    const design = touchesCode(/^(?:design|scripts\/design-token)\//u);
    const tsShared = touches(
        /^(?:\.oxlintrc\.json|\.oxfmtrc\.json|tsconfig\.base\.json)$/u,
    );
    const touchedRustCrates = [
        ...new Set(
            nonDocFiles
                .map((file) => RUST_CRATE.exec(file)?.[1])
                .filter((name): name is string => name !== undefined),
        ),
    ];
    const rustCrates = [
        ...new Set([
            ...touchedRustCrates.flatMap((crate) => [
                crate,
                ...(crateDependents[crate] ?? []),
            ]),
            ...(touchesCode(CORE_COPY_FILE) ? ["lemma-core"] : []),
        ]),
    ].toSorted();
    const touchesCrates = touchesCode(/^crates\//u);
    const rustWorkspace =
        touches(RUST_WORKSPACE_FILES) ||
        (touchesCrates && touchedRustCrates.length === 0);
    const rust = rustWorkspace || rustCrates.length > 0;
    const wire = touchesCode(/^crates\/lemma-(?:core|surface)\/src\//u);
    const web =
        wire ||
        design ||
        tsShared ||
        touchesCode(/^(?:web|i18n|scripts\/wire)\//u);
    const desktopHost =
        touches(/^desktop\//u) || touchesCode(/^crates\/lemma-napi\//u);
    const desktop = design || tsShared || web || desktopHost;
    const mobile =
        wire ||
        design ||
        touchesCode(/^(?:mobile|i18n|crates\/lemma-uniffi)\//u);
    const docs = touches(
        /(?:\.md$|\.pairing\.yaml$|^docs\/glossary\/glossary\.yaml$|^i18n\/|^scripts\/|^justfile$)/u,
    );
    const scripts = touches(
        /^(?:scripts\/|\.oxlintrc\.json$|\.oxfmtrc\.json$|tsconfig\.base\.json$)/u,
    );
    const source = touchesCode(
        /^(?:crates\/|web\/src\/|desktop\/src\/|mobile\/|scripts\/)/u,
    );
    const deadcode = touchesCode(
        /^(?:web\/|desktop\/|scripts\/|knip\.json$|package\.json$)/u,
    );
    const glossary = docs || source;

    if (design) {
        addRecipes("design-gen");
    }
    if (web) {
        addRecipes("web-fmt-check", "web-lint-check", "web-build", "web-test");
    }
    if (desktop) {
        if (desktopHost || design || tsShared) {
            addRecipes(
                "desktop-fmt-check",
                "desktop-lint-check",
                "desktop-build",
                "desktop-test",
            );
        } else {
            addRecipes("desktop-build");
        }
    }
    if (rust) {
        addRecipes("rust-fmt-check");
        if (rustWorkspace) {
            addRecipes("rust-lint-check", "rust-test");
        } else {
            const packages = rustCrates.map((crate) => `-p ${crate}`).join(" ");
            add(
                `cargo clippy ${packages} --all-targets -- -D warnings`,
                `cargo nextest run ${packages}`,
            );
            if (rustCrates.includes("lemma-surface")) {
                add(
                    "cargo clippy -p lemma-surface --target wasm32-unknown-unknown -- -D warnings",
                );
            }
        }
    }
    if (mobile) {
        addRecipes(
            "mobile-fmt-check",
            "mobile-android-lint-check",
            "mobile-android-build",
            "mobile-android-test",
        );
    }
    if (glossary) {
        addRecipes("glossary-check");
    }
    if (docs) {
        addRecipes("docs-pairing-check", "docs-lint-check", "docs-refs-check");
    }
    if (scripts) {
        addRecipes(
            "scripts-fmt-check",
            "scripts-type-check",
            "scripts-lint-check",
        );
        if (touches(/^scripts\//u)) {
            addRecipes("scripts-test");
        }
    }
    if (source) {
        addRecipes("source-check");
    }
    if (deadcode) {
        addRecipes("deadcode-check");
    }

    return {
        commands: ordered,
        consentRequired: ordered.filter((cmd) => CONSENT_COMMANDS.has(cmd)),
    };
}
