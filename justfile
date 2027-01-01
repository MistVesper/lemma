md_files := "for f in $(git ls-files '*.md'); do [ -e \"$f\" ] && echo \"$f\"; done"

# List all recipes
default:
    @just --list

# Run clippy with warnings denied
[group('rust')]
rust-lint-check:
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy --package lemma-surface --target wasm32-unknown-unknown -- -D warnings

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

# Download the models.dev registry into the snapshot lemma-provider bundles, leaving it as is when the registry is unchanged
[group('rust')]
models-snapshot:
    cargo run --package lemma-provider --example models_snapshot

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

# Run oxlint
[group('e2e')]
[working-directory('e2e')]
e2e-lint-check:
    npm run lint

# Apply oxlint fixes
[group('e2e')]
[working-directory('e2e')]
e2e-lint:
    npm run lint -- --fix

# Check formatting
[group('e2e')]
[working-directory('e2e')]
e2e-fmt-check:
    npm run format:check

# Format code
[group('e2e')]
[working-directory('e2e')]
e2e-fmt:
    npm run format

# Type-check the journeys and their harness
[group('e2e')]
[working-directory('e2e')]
e2e-type-check:
    npm run typecheck

# Run the web and desktop journeys on the builds docs/testing.md lists; args go to Playwright
[group('e2e')]
[working-directory('e2e')]
e2e-test *args:
    npm test -- {{ args }}

# Run and step through the journeys in the Playwright UI; args go to Playwright
[group('e2e')]
[working-directory('e2e')]
e2e-ui *args:
    npx --no-install playwright test --ui {{ args }}

# Run Android Lint, then Detekt on the main and test sources
[group('android')]
android-lint-check:
    ./gradlew :android-native:lint :android-native:detektMain :android-native:detektTest

# Apply Android Lint fixes
[group('android')]
android-lint:
    ./gradlew :android-native:lintFix

# Check Kotlin formatting
[group('android')]
android-fmt-check:
    ./gradlew spotlessCheck

# Format Kotlin code
[group('android')]
android-fmt:
    ./gradlew spotlessApply

# Assemble debug APK
[group('android')]
android-build *args:
    ./gradlew :android-native:assembleDebug {{ args }}

# Run unit tests on the JVM
[group('android')]
android-test *args:
    ./gradlew :android-native:testDebugUnitTest {{ args }}

# Kover HTML and XML coverage reports without threshold enforcement
[group('android')]
android-cov:
    ./gradlew :android-native:koverHtmlReport :android-native:koverXmlReport

# Strict Kover coverage check, failing on any uncovered line, uncalled method, or missed branch outside Composable functions
[group('android')]
android-cov-strict:
    ./gradlew :android-native:koverHtmlReport :android-native:verifyCoverage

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

# Generate the Android interface icons from Lucide
[group('design')]
icons-gen:
    node scripts/icons/gen-icons.ts

# Check that the committed Android interface icons match Lucide and the icon manifest
[group('design')]
icons-check:
    node scripts/icons/gen-icons.ts --check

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

# Generate the bilingual capability matrices from docs/features/features.yaml, journey tags, and client strings
[group('docs')]
features-gen:
    node scripts/features/gen-features.ts

# Check feature statuses against the wire, tools, client calls, and journey tags, and the generated capability matrices
[group('docs')]
features-check:
    node scripts/features/verify-features.ts
    node scripts/features/gen-features.ts --check

# Write the recorded client journeys to tmp/reports/journeys-atlas.html and print their summary as Markdown
[group('docs')]
journeys-atlas:
    node scripts/features/gen-journeys-atlas.ts

# Run the journeys of all three clients, then write the atlas
[group('docs')]
journeys-verify:
    just e2e-test
    ./gradlew :android-native:testDebugUnitTest --tests "*.AndroidJourneysTest" --rerun
    just journeys-atlas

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

# Check GitHub Actions workflows for syntax, shell script, and security issues
[group('source')]
actions-lint-check:
    arbitre --strict-exit
