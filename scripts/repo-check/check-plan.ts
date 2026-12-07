export interface CheckSelection {
    recipes: string[];
    consentRequired: string[];
}

const CONSENT_RECIPES = new Set([
    "rust-lint-check",
    "rust-test",
    "mobile-android-lint-check",
    "mobile-android-build",
    "mobile-android-test",
]);

export function selectChecks(changedFiles: readonly string[]): CheckSelection {
    const ordered: string[] = [];
    const add = (...names: string[]) => {
        for (const name of names) {
            if (!ordered.includes(name)) {
                ordered.push(name);
            }
        }
    };

    const touches = (pattern: RegExp) =>
        changedFiles.some((f) => pattern.test(f));

    const proto = touches(/^proto\//u);
    const design = touches(/^(?:design|scripts\/design-token)\//u);
    const packages = touches(/^packages\//u);
    const tsShared = touches(
        /^(?:\.oxlintrc\.json|\.oxfmtrc\.json|tsconfig\.base\.json)$/u,
    );
    const rust =
        proto ||
        touches(/^(?:crates\/|Cargo\.toml$|Cargo\.lock$|rustfmt\.toml$)/u);
    const web =
        proto || design || packages || tsShared || touches(/^(?:web|i18n)\//u);
    const desktop =
        design || packages || tsShared || web || touches(/^desktop\//u);
    const mobile = proto || design || touches(/^(?:mobile|i18n)\//u);
    const docs = touches(
        /(?:\.md$|\.i18n\.yaml$|^docs\/glossary\/glossary\.yaml$|^i18n\/|^scripts\/|^justfile$)/u,
    );
    const scripts = touches(
        /^(?:scripts\/|\.oxlintrc\.json$|\.oxfmtrc\.json$|tsconfig\.base\.json$)/u,
    );
    const source = touches(
        /^(?:crates\/|web\/src\/|desktop\/src\/|packages\/ui\/src\/|mobile\/|scripts\/|\.jscpd\.json$)/u,
    );
    const deadcode = touches(
        /^(?:web\/|desktop\/|packages\/|scripts\/|knip\.json$|package\.json$)/u,
    );
    const glossary = docs || source || proto;

    if (proto) {
        add("proto-lint-check", "proto-fmt-check", "proto-build");
    }
    if (design) {
        add("design-gen");
    }
    if (packages || tsShared) {
        add(
            "packages-fmt-check",
            "packages-lint-check",
            "packages-type-check",
            "packages-test",
        );
    }
    if (web) {
        add("web-fmt-check", "web-lint-check", "web-build", "web-test");
    }
    if (desktop) {
        if (touches(/^desktop\//u) || design || packages || tsShared) {
            add(
                "desktop-fmt-check",
                "desktop-lint-check",
                "desktop-build",
                "desktop-test",
            );
        } else {
            add("desktop-build");
        }
    }
    if (rust) {
        add("rust-fmt-check", "rust-lint-check", "rust-test");
    }
    if (mobile) {
        add(
            "mobile-fmt-check",
            "mobile-android-lint-check",
            "mobile-android-build",
            "mobile-android-test",
        );
    }
    if (glossary) {
        add("glossary-check");
    }
    if (docs) {
        add("docs-pairing-check", "docs-lint-check", "docs-refs-check");
    }
    if (scripts) {
        add("scripts-fmt-check", "scripts-type-check", "scripts-lint-check");
        if (touches(/^scripts\//u)) {
            add("scripts-test");
        }
    }
    if (source) {
        add("source-check", "dup-check");
    }
    if (deadcode) {
        add("deadcode-check");
    }

    return {
        recipes: ordered,
        consentRequired: ordered.filter((name) => CONSENT_RECIPES.has(name)),
    };
}
