import type { PathRule } from "./path-rules.ts";

interface CheckSelection {
    commands: string[];
    consentRequired: string[];
}

const CONSENT_COMMANDS = new Set([
    "just rust-lint-check",
    "just rust-test",
    "just android-lint-check",
    "just android-build",
    "just android-test",
]);

const RULES = {
    CARGO_TOML: /^Cargo\.toml$/u,
    CARGO_LOCK: /^Cargo\.lock$/u,
    RUSTFMT_TOML: /^rustfmt\.toml$/u,
    CLIPPY_TOML: /^clippy\.toml$/u,
    RUST_CRATE: /^crates\/(lemma-[^/]+)\//u,
    CORE_FAILURE_COPY: /^i18n\/messages\/failure\.yaml$/u,
    CORE_MODEL_FEATURE_COPY: /^i18n\/messages\/modelFeature\.yaml$/u,
    MARKDOWN_FILE: /\.md$/u,
    PAIRING_FILE: /\.pairing\.yaml$/u,
    DESIGN_DIR: /^design\//u,
    DESIGN_TOKENS: /^design\/tokens\.json$/u,
    DESIGN_TOKEN_SCRIPTS: /^scripts\/design-token\//u,
    BRAND_SCRIPTS: /^scripts\/brand\//u,
    ICON_SCRIPTS: /^scripts\/icons\//u,
    ANDROID_ICON_DRAWABLE:
        /^android-native\/src\/main\/res\/drawable\/icon_[^/]+\.xml$/u,
    OXLINT_CONFIG: /^\.oxlintrc\.json$/u,
    OXFMT_CONFIG: /^\.oxfmtrc\.json$/u,
    TSCONFIG_BASE: /^tsconfig\.base\.json$/u,
    CRATES_DIR: /^crates\//u,
    LEMMA_CORE_SRC: /^crates\/lemma-core\/src\//u,
    LEMMA_SURFACE_SRC: /^crates\/lemma-surface\/src\//u,
    LEMMA_TOOL_SRC: /^crates\/lemma-tool\/src\//u,
    LEMMA_NAPI_DIR: /^crates\/lemma-napi\//u,
    LEMMA_UNIFFI_DIR: /^crates\/lemma-uniffi\//u,
    LEMMA_UNIFFI_BINDGEN_DIR: /^crates\/lemma-uniffi-bindgen\//u,
    LEMMA_CORE_WIRE_DIR: /^crates\/lemma-core\/src\/wire\//u,
    WEB_DIR: /^web\//u,
    WEB_SRC_DIR: /^web\/src\//u,
    I18N_DIR: /^i18n\//u,
    I18N_MESSAGES_DIR: /^i18n\/messages\//u,
    WIRE_SCRIPTS: /^scripts\/wire\//u,
    DESKTOP_DIR: /^desktop\//u,
    DESKTOP_SRC_DIR: /^desktop\/src\//u,
    ANDROID_DIR: /^android-native\//u,
    ANDROID_SRC_DIR: /^android-native\/src\//u,
    E2E_DIR: /^e2e\//u,
    E2E_JOURNEYS_DIR: /^e2e\/journeys\//u,
    GLOSSARY_YAML: /^docs\/glossary\/glossary\.yaml$/u,
    FEATURES_YAML: /^docs\/features\/features\.yaml$/u,
    DOCS_FEATURES_DIR: /^docs\/features\//u,
    FEATURES_SCRIPTS: /^scripts\/features\//u,
    SCRIPTS_DIR: /^scripts\//u,
    JUSTFILE: /^justfile$/u,
    GITHUB_DIR: /^\.github\//u,
    MISE_TOML: /^mise\.toml$/u,
    KNIP_JSON: /^knip\.json$/u,
    PACKAGE_JSON: /^package\.json$/u,
} as const satisfies Record<string, RegExp>;

export const CHECK_PLAN_PATH_RULES: readonly PathRule[] = Object.entries(
    RULES,
).map(([name, pattern]) => ({ name: `CHECK_PLAN_${name}`, pattern }));

const DOC_FILES = [RULES.MARKDOWN_FILE, RULES.PAIRING_FILE];
const RUST_WORKSPACE_FILES = [
    RULES.CARGO_TOML,
    RULES.CARGO_LOCK,
    RULES.RUSTFMT_TOML,
    RULES.CLIPPY_TOML,
];
const CORE_COPY_FILES = [
    RULES.CORE_FAILURE_COPY,
    RULES.CORE_MODEL_FEATURE_COPY,
];
const DESIGN_FILES = [RULES.DESIGN_DIR, RULES.DESIGN_TOKEN_SCRIPTS];
const BRAND_FILES = [RULES.BRAND_SCRIPTS, RULES.DESIGN_TOKENS];
const ICON_FILES = [RULES.ICON_SCRIPTS, RULES.ANDROID_ICON_DRAWABLE];
const TS_SHARED_FILES = [
    RULES.OXLINT_CONFIG,
    RULES.OXFMT_CONFIG,
    RULES.TSCONFIG_BASE,
];
const WIRE_FILES = [RULES.LEMMA_CORE_SRC, RULES.LEMMA_SURFACE_SRC];
const WEB_FILES = [RULES.WEB_DIR, RULES.I18N_DIR, RULES.WIRE_SCRIPTS];
const ANDROID_FILES = [
    RULES.ANDROID_DIR,
    RULES.I18N_DIR,
    RULES.LEMMA_UNIFFI_DIR,
    RULES.LEMMA_UNIFFI_BINDGEN_DIR,
];
const DOCS_CHECK_FILES = [
    RULES.MARKDOWN_FILE,
    RULES.PAIRING_FILE,
    RULES.GLOSSARY_YAML,
    RULES.FEATURES_YAML,
    RULES.I18N_DIR,
    RULES.SCRIPTS_DIR,
    RULES.JUSTFILE,
];
const SOURCE_FILES = [
    RULES.CRATES_DIR,
    RULES.WEB_SRC_DIR,
    RULES.DESKTOP_SRC_DIR,
    RULES.ANDROID_DIR,
    RULES.SCRIPTS_DIR,
    RULES.E2E_DIR,
];
const ACTIONS_LINT_FILES = [RULES.GITHUB_DIR, RULES.MISE_TOML];
const DEADCODE_FILES = [
    RULES.WEB_DIR,
    RULES.DESKTOP_DIR,
    RULES.SCRIPTS_DIR,
    RULES.E2E_DIR,
    RULES.KNIP_JSON,
    RULES.PACKAGE_JSON,
];
const FEATURES_FILES = [
    RULES.DOCS_FEATURES_DIR,
    RULES.FEATURES_SCRIPTS,
    RULES.I18N_MESSAGES_DIR,
    RULES.LEMMA_CORE_WIRE_DIR,
    RULES.LEMMA_SURFACE_SRC,
    RULES.LEMMA_TOOL_SRC,
    RULES.WEB_SRC_DIR,
    RULES.ANDROID_SRC_DIR,
    RULES.E2E_JOURNEYS_DIR,
];

function matchesAny(patterns: readonly RegExp[], file: string): boolean {
    return patterns.some((pattern) => pattern.test(file));
}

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

    const touches = (patterns: readonly RegExp[]) =>
        changedFiles.some((file) => matchesAny(patterns, file));
    const nonDocFiles = changedFiles.filter(
        (file) => !matchesAny(DOC_FILES, file),
    );
    const touchesCode = (patterns: readonly RegExp[]) =>
        nonDocFiles.some((file) => matchesAny(patterns, file));

    const design = touchesCode(DESIGN_FILES);
    const brand = touchesCode(BRAND_FILES);
    const icons = touchesCode(ICON_FILES);
    const tsShared = touches(TS_SHARED_FILES);
    const touchedRustCrates = [
        ...new Set(
            nonDocFiles
                .map((file) => RULES.RUST_CRATE.exec(file)?.[1])
                .filter((name): name is string => name !== undefined),
        ),
    ];
    const rustCrates = [
        ...new Set([
            ...touchedRustCrates.flatMap((crate) => [
                crate,
                ...(crateDependents[crate] ?? []),
            ]),
            ...(touchesCode(CORE_COPY_FILES) ? ["lemma-core"] : []),
        ]),
    ].toSorted();
    const touchesCrates = touchesCode([RULES.CRATES_DIR]);
    const rustWorkspace =
        touches(RUST_WORKSPACE_FILES) ||
        (touchesCrates && touchedRustCrates.length === 0);
    const rust = rustWorkspace || rustCrates.length > 0;
    const wire = touchesCode(WIRE_FILES);
    const web = wire || design || tsShared || touchesCode(WEB_FILES);
    const desktopHost =
        touches([RULES.DESKTOP_DIR]) || touchesCode([RULES.LEMMA_NAPI_DIR]);
    const desktop = design || tsShared || web || desktopHost;
    const android = wire || design || icons || touchesCode(ANDROID_FILES);
    const e2eTest = touchesCode([RULES.E2E_DIR]);
    const e2e = tsShared || touches([RULES.E2E_DIR]);
    const docs = touches(DOCS_CHECK_FILES);
    const scripts = tsShared || touches([RULES.SCRIPTS_DIR]);
    const source = touchesCode(SOURCE_FILES);
    const actionsLint = touches(ACTIONS_LINT_FILES);
    const deadcode = touchesCode(DEADCODE_FILES);
    const glossary = docs || source;
    const features = touches(FEATURES_FILES);

    if (design) {
        addRecipes("design-gen");
    }
    if (brand) {
        addRecipes("brand-check");
    }
    if (icons) {
        addRecipes("icons-check");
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
    if (e2e) {
        addRecipes("e2e-fmt-check", "e2e-lint-check", "e2e-type-check");
    }
    if (e2eTest) {
        addRecipes("e2e-test");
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
    if (android) {
        addRecipes(
            "android-fmt-check",
            "android-lint-check",
            "android-build",
            "android-test",
        );
    }
    if (glossary) {
        addRecipes("glossary-check");
    }
    if (features) {
        addRecipes("features-check");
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
        if (touches([RULES.SCRIPTS_DIR])) {
            addRecipes("scripts-test");
        }
    }
    if (source) {
        addRecipes("source-check");
    }
    if (actionsLint) {
        addRecipes("actions-lint-check");
    }
    if (deadcode) {
        addRecipes("deadcode-check");
    }

    return {
        commands: ordered,
        consentRequired: ordered.filter((cmd) => CONSENT_COMMANDS.has(cmd)),
    };
}
