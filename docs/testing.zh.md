# 测试

[English](testing.md) | 中文

Lemma 如何在仓库各部分组织、运行与度量测试。

## 测试分层

| 区域    | 命令                                                | 放置位置与运行环境                                                                                                                                                                                                                                                                                   |
| ------- | --------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rust    | `just rust-test`（`cargo nextest run --workspace`） | 单元测试放在对应源文件末尾的 `#[cfg(test)] mod tests`；公共 API 集成测试放在 `<crate>/tests/`。`nextest` 为每个测试启独立进程且不跑 doctest；`NEXTEST_PROFILE=ci` 按 [.config/nextest.toml](../.config/nextest.toml) 输出 JUnit XML。编译 `lemma-daemon` 前需先构建 `web/dist`（`just web-build`）。 |
| 网页端  | `just web-test`（`vitest run`）                     | 与模块同目录的 `src/**/*.test.{ts,tsx}`，在 `happy-dom` 下配合 Testing Library 与英文文案运行。                                                                                                                                                                                                      |
| 桌面端  | `just desktop-test`（`vitest run`）                 | 与模块同目录的 `src/**/*.test.ts`，仅 mock `electron`。                                                                                                                                                                                                                                              |
| Android | `just android-test`                                 | `:android-native` 的 JVM 与 Robolectric 单元测试（`src/test`），无需真机或模拟器。                                                                                                                                                                                                                   |
| E2E     | `just e2e-test`（`playwright test`）                | `e2e/journeys/*.spec.ts` 中的用户旅程，经由 `lemma-daemon` 托管的网页端与未打包的 Electron 运行（[端到端旅程](#端到端旅程)）。                                                                                                                                                                       |

进行快速 Rust 调试闭环时，用 `cargo nextest run -p <crate> <filter> --no-capture`（配合 `RUST_BACKTRACE=1` 查看 panic 堆栈）定位单个 crate 与测试用例，避免每次运行整个 workspace。

### 端到端旅程

每条旅程通过界面操作一个客户端，使用真实引擎与独立的数据目录，由本机回环厂商服务按 [e2e/replies/](../e2e/replies/) 中的回复脚本流式返回内容。`just e2e-test` 运行网页端与桌面端旅程，`just android-test` 以相同脚本运行 `AndroidJourneysTest` 中的 Android 旅程。网页端或桌面端旅程的客户端访问回环地址与 `models.dev` 以外的主机时，该旅程失败；发往 `models.dev` 的请求由本地 proxy 拒绝。

`just e2e-test` 使用现有构建产物，因此须先重新构建改动过的部分。全新检出的仓库需要全部构建：

```sh
npx --no-install playwright install chromium
npx --no-install install-electron
just web-build
cargo build -p lemma-daemon -p lemma-napi
just desktop-build
just e2e-test
```

参数会传给 Playwright，例如 `just e2e-test -g turn.stop`。在没有显示器的 Linux 上，通过 `xvfb-run --auto-servernum` 运行该 recipe。失败的旅程会在 `e2e/test-results/` 中保留 Playwright trace、引擎日志、会话日志与捕获的厂商请求。`just e2e-ui` 在 Playwright UI 中打开旅程，可逐步查看每条旅程及其 DOM 快照。

#### 旅程图集

通过的旅程将每个步骤的画面与厂商请求记录在 `tmp/reports/journeys/` 下。`just journeys-atlas` 将现有记录渲染为 `tmp/reports/journeys-atlas.html`，该页面自包含，并排展示每项功能在网页端、桌面端与 Android 上的画面。`just journeys-verify` 依次运行以下命令：

```sh
just e2e-test
./gradlew :android-native:testDebugUnitTest --tests "*.AndroidJourneysTest" --rerun
just journeys-atlas
```

同一步骤在各客户端使用相同的 key，由 `recorder.step` 传入；图集按该 key 对齐画面。E2E CI 每次运行都在 `e2e-journeys` 产物中上传网页端与桌面端的图集。

## 覆盖率

四个区域都将非阻塞的覆盖率报告（`just rust-cov`、`just web-cov`、`just desktop-cov`、`just android-cov`）与阶段性 100% 严格审计（`just rust-cov-strict`、`just web-cov-strict`、`just desktop-cov-strict`、`just android-cov-strict`）分离：

- **Pull request 与 `main` CI**：运行报告 recipe 采集 LCOV 或 Kover XML 并上传至 Codecov，不因未覆盖行阻塞失败。
- **网页端与桌面端严格审计**：通过 `--coverage.thresholds.100` 要求语句、分支、函数与行覆盖率全部达到 100%（排除项见 [web/vite.config.ts](../web/vite.config.ts) 与 [desktop/vitest.config.mts](../desktop/vitest.config.mts)）。
- **Rust 严格审计**：通过 `cargo llvm-cov nextest` 检查整个 workspace，任意未覆盖行或函数即失败（排除项见 [.cargo/config.toml](../.cargo/config.toml)）。运行 `just rust-cov-pkg <crate>` 可查看单个 crate 自身测试的覆盖率（`lemma-core` 等共享 crate 的完整覆盖由下游 crate 测试在 `just rust-cov-strict` 下共同计入）。
- **Android 严格审计**：通过 Kover 与 `verifyCoverage` 检查，任意未覆盖行、未调用方法或 Composable 函数外未命中分支即失败（排除项见 [android-native/build.gradle.kts](../android-native/build.gradle.kts)）。

[codecov.yml](../codecov.yml) 将项目状态设为 `informational: true` 并关闭 patch 覆盖率状态，使 pull request 展示覆盖率变化而不阻塞功能迭代。各领域只在其按路径过滤的 CI 工作流运行时上传覆盖率，因此每个 flag 沿用（carryforward）最近一次报告。

## 静态检查与阶段性审计

| 命令 | 覆盖范围 | 执行时机 | 行为 |
| ---- | -------- | -------- | ---- |
| `just source-check` | 已跟踪源文件与 crate / 客户端边界 | Pull request（`Repo CI`）与推送前 | 生产代码超过 300 行时输出警告；超过 500 行或违反命名、标记与边界规则时失败 |
| `just source-check-strict` | 已跟踪源文件与 crate / 客户端边界 | 阶段性收敛 | 生产代码超过 300 行目标或违反命名、标记与边界规则时失败 |
| `just deadcode-check` | 通过 `knip` 检查 TypeScript（`web/`、`desktop/`、`e2e/`、`scripts/`） | Pull request（`Repo CI`）与推送前 | 存在未使用的文件、导出或依赖时失败（[knip.json](../knip.json)） |
| `just rust-lint-check` | Rust workspace，以及以 `wasm32-unknown-unknown` 为 target 的 `lemma-surface` | Pull request（`Rust CI`）；推送前由 `just check-plan` 选择该命令或其单 crate 形式 | 出现任何 Clippy 警告即失败；第二次运行检查仅由该 target 编译的 `wasm.rs` |
| `just dup-check` | 通过 `jscpd` 扫描源文件 | 阶段性收敛（[lemma-refactor](../.agents/skills/lemma-refactor/SKILL.md)） | 输出重复片段统计并以退出码 0 结束（[.jscpd.json](../.jscpd.json) 未设失败阈值） |
| `just rust-cov-strict`、`just web-cov-strict`、`just desktop-cov-strict`、`just android-cov-strict` | Rust、网页端、桌面端、Android | 阶段性收敛 | 强制校验各区域达到 100% 覆盖率 |

## 优先真实实现，少用 mock

优先运行真实代码，只在模型网络边界做假：

- Rust 存储与工具使用临时目录，存储故障直接在文件系统中制造（例如用目录占用临时文件的路径），并向真实适配器、`Engine` 与 `ClientConnection` 喂入脚本化的厂商 SSE 或本机回环 HTTP 响应。
- 三端共用的会话视图状态归约统一在 `crates/lemma-surface` 中测试，各客户端无需重复。这些测试具有确定性：测试向 `SessionSurface` 传入当前时间，自行应答其返回的每个副作用，无需 I/O、定时器或引擎。
- Android 在 `inMemoryPreferences()` 提供的内存版 `SharedPreferences` 上运行 `SettingsRepository`，并让 `UniffiLemmaApi` 在测试进程内调用宿主机编译的 `lemma-uniffi`，配合回环 mock 模型服务。
- 网页端测试运行真实的 `surface.wasm`：[web/vite.config.ts](../web/vite.config.ts) 中的 `virtualServers` 使 `happy-dom` 无需开发服务器即可从 `web/src/gen/` 获取该模块。
- 依赖时间的网页端逻辑使用 vitest 假时钟。

## 测试编写原则

- **围绕公共接口验证结果**：通过模块对外公开的 API 检查返回值或用户可见效果，使测试与私有实现、内部调用细节及底层存储解耦，重构内部代码时测试依然稳定通过。
- **独立定义预期输出**：用明确的字面量或独立准备的 fixture 写出预期结果，使其与被测实现相互独立，避免用同一套逻辑自证正确。
- **按单个行为小步推进**：先写测试再写实现时，每次只为一个明确行为补充失败测试，写出能使其通过的最小实现后再进入下一个。
