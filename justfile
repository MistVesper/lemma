md_files := "for f in $(git ls-files '*.md'); do [ -e \"$f\" ] && echo \"$f\"; done"

# List all recipes
default:
    @just --list

# Lint contracts
[group('proto')]
[working-directory('proto')]
proto-lint-check:
    buf lint

# Check contract formatting
[group('proto')]
[working-directory('proto')]
proto-fmt-check:
    buf format --diff --exit-code

# Format contracts
[group('proto')]
[working-directory('proto')]
proto-fmt:
    buf format --write

# Build contracts
[group('proto')]
[working-directory('proto')]
proto-build:
    buf build

# Run clippy with warnings denied
[group('rust')]
rust-lint-check:
    cargo clippy --workspace --all-targets -- -D warnings

# Apply clippy fixes
[group('rust')]
rust-lint:
    cargo clippy --workspace --all-targets --fix --allow-dirty --allow-staged

# Check formatting
[group('rust')]
rust-fmt-check:
    cargo fmt --all --check

# Format code
[group('rust')]
rust-fmt:
    cargo fmt --all

# Build the workspace
[group('rust')]
rust-build:
    cargo build --workspace

# Run the daemon
[group('rust')]
rust-dev:
    cargo run --package lemma-daemon

# Run tests with nextest
[group('rust')]
rust-test:
    cargo nextest run --workspace

# Coverage report under nextest without threshold enforcement; args replace the terminal summary
[group('rust')]
rust-cov *args="--summary-only":
    cargo cov {{ args }}

# Strict coverage under nextest, failing on any uncovered line or function; args replace the terminal summary
[group('rust')]
rust-cov-strict *args="--summary-only":
    cargo cov --fail-uncovered-lines 0 --fail-uncovered-functions 0 {{ args }}

# Single-crate coverage report under nextest; args replace the terminal summary
[group('rust')]
rust-cov-pkg crate *args="--summary-only":
    cargo cov-pkg {{ crate }} {{ args }}

# Run oxlint
[group('web')]
[working-directory('web')]
web-lint-check:
    npm run lint

# Apply oxlint fixes
[group('web')]
[working-directory('web')]
web-lint:
    npm run lint -- --fix

# Check formatting
[group('web')]
[working-directory('web')]
web-fmt-check:
    npm run format:check

# Format code
[group('web')]
[working-directory('web')]
web-fmt:
    npm run format

# Build for production
[group('web')]
[working-directory('web')]
web-build:
    npm run build

# Run the dev server
[group('web')]
[working-directory('web')]
web-dev:
    npm run dev

# Run tests
[group('web')]
[working-directory('web')]
web-test:
    npm test

# Coverage report without threshold enforcement; args go to vitest
[group('web')]
[working-directory('web')]
web-cov *args:
    npm run test:cov -- {{ args }}

# Strict coverage report failing below 100% statement, branch, function, and line coverage; args go to vitest
[group('web')]
[working-directory('web')]
web-cov-strict *args:
    npm run test:cov -- --coverage.thresholds.100 {{ args }}

# Run oxlint
[group('desktop')]
[working-directory('desktop')]
desktop-lint-check:
    npm run lint

# Apply oxlint fixes
[group('desktop')]
[working-directory('desktop')]
desktop-lint:
    npm run lint -- --fix

# Check formatting
[group('desktop')]
[working-directory('desktop')]
desktop-fmt-check:
    npm run format:check

# Format code
[group('desktop')]
[working-directory('desktop')]
desktop-fmt:
    npm run format

# Build desktop web assets
[group('desktop')]
[working-directory('desktop')]
desktop-build:
    npm run build

# Build the engine addon, then run the dev shell
[group('desktop')]
desktop-dev:
    cargo build -p lemma-napi
    npm --workspace=@lemma/desktop run start

# Run tests
[group('desktop')]
[working-directory('desktop')]
desktop-test:
    npm test

# Coverage report without threshold enforcement; args go to vitest
[group('desktop')]
[working-directory('desktop')]
desktop-cov *args:
    npm run test:cov -- {{ args }}

# Strict coverage report failing below 100% statement, branch, function, and line coverage; args go to vitest
[group('desktop')]
[working-directory('desktop')]
desktop-cov-strict *args:
    npm run test:cov -- --coverage.thresholds.100 {{ args }}

# Build the release engine addon and the renderer, then package the app
[group('desktop')]
[working-directory('desktop')]
desktop-package:
    cargo build --release -p lemma-napi
    just desktop-build
    npm run package

# Build the release engine addon and the renderer, then package the app and make its installers for the host platform
[group('desktop')]
[working-directory('desktop')]
desktop-make:
    cargo build --release -p lemma-napi
    just desktop-build
    npm run make

# Run Android Lint on androidApp with its shared dependency, then Detekt on both modules
[group('mobile')]
mobile-android-lint-check:
    ./gradlew :mobile:androidApp:lint :mobile:androidApp:detektMain :mobile:androidApp:detektTest :mobile:shared:detektMainAndroid :mobile:shared:detektHostTestAndroid

# Apply Android Lint fixes
[group('mobile')]
mobile-android-lint:
    ./gradlew :mobile:androidApp:lintFix

# Check Kotlin formatting
[group('mobile')]
mobile-fmt-check:
    ./gradlew spotlessCheck

# Format Kotlin code
[group('mobile')]
mobile-fmt:
    ./gradlew spotlessApply

# Assemble debug APK
[group('mobile')]
mobile-android-build *args:
    ./gradlew :mobile:androidApp:assembleDebug {{ args }}

# Run androidApp unit tests and shared host tests (androidHostTest on the JVM)
[group('mobile')]
mobile-android-test *args:
    ./gradlew :mobile:androidApp:testDebugUnitTest :mobile:shared:testAndroidHostTest {{ args }}

# Kover HTML and XML coverage reports for androidApp and shared without threshold enforcement
[group('mobile')]
mobile-android-cov:
    ./gradlew :mobile:androidApp:koverHtmlReport :mobile:androidApp:koverXmlReport

# Strict Kover coverage check for androidApp and shared, failing on any uncovered line, uncalled method, or missed branch outside Composable functions
[group('mobile')]
mobile-android-cov-strict:
    ./gradlew :mobile:androidApp:koverHtmlReport :mobile:androidApp:verifyCoverage

# Generate the web theme, desktop window colors, and Android palette from design tokens
[group('design')]
design-gen:
    node scripts/design-token/gen-tokens.ts

# Generate the brand vector masters and platform icons from design tokens
[group('design')]
brand-gen:
    node scripts/brand/gen-brand.ts

# Check that committed brand masters and platform icons match design tokens
[group('design')]
brand-check:
    node scripts/brand/gen-brand.ts --check

# Generate client strings from the platform-neutral sources
[group('i18n')]
i18n-gen:
    node scripts/i18n/gen-i18n.ts

# Generate glossary Markdown pages from docs/glossary/glossary.yaml
[group('docs')]
glossary-gen:
    node scripts/glossary/gen-glossary.ts

# Check glossary anchors and generated Markdown pages against docs/glossary/glossary.yaml
[group('docs')]
glossary-check:
    node scripts/glossary/gen-glossary.ts --check

# Lint Markdown (markdownlint + autocorrect)
[group('docs')]
docs-lint-check:
    npx --no-install markdownlint-cli2 $({{ md_files }})
    npx --no-install autocorrect --lint $({{ md_files }})

# Fix Markdown (autocorrect, then markdownlint)
[group('docs')]
docs-lint:
    npx --no-install autocorrect --fix $({{ md_files }})
    npx --no-install markdownlint-cli2 --fix $({{ md_files }})

# Check bilingual pairs against their records
[group('docs')]
docs-pairing-check *files:
    node scripts/doc-pairing/verify-translation-pairing.ts {{ files }}

# Record bilingual pairs; takes files or --all
[group('docs')]
docs-pairing *files:
    node scripts/doc-pairing/verify-translation-pairing.ts --write {{ files }}

# Print translation briefs for out-of-sync pairs
[group('docs')]
docs-brief *files:
    node scripts/doc-pairing/gen-translation-brief.ts {{ files }}

# Check recipe names and repository paths cited in Markdown
[group('docs')]
docs-refs-check:
    node scripts/repo-check/verify-repo-references.ts

# Check formatting of the repository scripts
[group('scripts')]
scripts-fmt-check:
    npx --no-install oxfmt --check scripts

# Format the repository scripts
[group('scripts')]
scripts-fmt:
    npx --no-install oxfmt scripts

# Type-check the repository scripts
[group('scripts')]
scripts-type-check:
    npx --no-install tsc -p .

# Lint the repository scripts
[group('scripts')]
scripts-lint-check:
    npx --no-install oxlint scripts

# Apply oxlint fixes to the repository scripts
[group('scripts')]
scripts-lint:
    npx --no-install oxlint --fix scripts

# Test the repository scripts
[group('scripts')]
scripts-test:
    node --test "scripts/**/*.test.ts"

# Report copy-pasted code (non-failing periodic audit; outside Repo CI)
[group('dup')]
dup-check:
    npx --no-install jscpd

# Fail on unused TypeScript files, exports, and dependencies (knip, knip.json)
[group('deadcode')]
deadcode-check:
    npm --workspace=@lemma/web run gen
    npx --no-install knip

# Check source file length (warn >300, fail >500), names, re-export modules, test placement, and architecture boundaries
[group('source')]
source-check:
    node scripts/repo-check/verify-source-files.ts
    node scripts/repo-check/verify-architecture.ts

# Strict source file check failing at the 300-line production file target
[group('source')]
source-check-strict:
    node scripts/repo-check/verify-source-files.ts --strict
    node scripts/repo-check/verify-architecture.ts

# Print pre-push check commands for the outgoing diff (or a custom git diff range)
[group('source')]
check-plan *range="origin/main...HEAD":
    node scripts/repo-check/gen-check-plan.ts {{ range }}
