# 开发指南

[English](development.md) | 中文

如何在本机配置 Lemma 开发环境并运行各端客户端。完整命令列表以 [justfile](../justfile)（`just --list`）为准。

## 环境搭建

### 前置依赖

- [mise](https://mise.jdx.dev/) 安装 [mise.toml](../mise.toml) 中固定的工具，依据 [mise.lock](../mise.lock) 校验，并通过 [mbx](https://mr-boxington.jdx.dev/) 包装 `cargo`。
- [rustup](https://rustup.rs/) 安装 [rust-toolchain.toml](../rust-toolchain.toml) 中固定的工具链、组件与 `wasm32-unknown-unknown` target；Android 所需的 Rust target 由 Android Gradle 构建按所选 ABI 自动安装。
- 仅 Android 需要：Android SDK（通过 `ANDROID_HOME` 或 `local.properties` 中的 `sdk.dir` 指定），并在 `<sdk>/ndk/` 下装有 [gradle/libs.versions.toml](../gradle/libs.versions.toml) 中 `android-ndk` 固定的 NDK 版本。

Gradle 通过 [gradle/gradle-daemon-jvm.properties](../gradle/gradle-daemon-jvm.properties) 统一 CLI、Android Studio 与 CI 使用 `mise` 管理的 Adoptium JDK，且 [gradle.properties](../gradle.properties) 已禁用 Gradle 自动下载 JDK。由于 Android Studio 等 GUI 进程启动时不经过 shell hook，需向其暴露 `mise` 安装的 JDK 以与 CLI 共用同一个 Gradle Daemon：在 Windows 上，将用户环境变量 `JAVA_HOME` 指向 `%LOCALAPPDATA%\mise\installs\java\temurin-25` 联接目录；在 macOS 与 Linux 上，设置全局 `JAVA_HOME` 或在 `~/.gradle/gradle.properties` 中配置 `org.gradle.java.installations.paths`。

### Windows

原生 Windows 是主要开发环境。`just` 通过 `sh` 执行 recipe，因此 `PATH` 上需要有 POSIX `sh`（例如 Git for Windows 的 `bin` 目录）。

`mbx` 会把 `target/` 链接到 `%LOCALAPPDATA%\mbx`，这需要开启 Windows 的开发者模式（否则 Cargo 退回普通 `target/` 目录，见 [mbx on Windows](https://mr-boxington.jdx.dev/installation#windows)）。编辑器、Android Studio 与编程智能体只有在用户 `Path` 中 `%LOCALAPPDATA%\mise\command-wrappers\bin` 排在 `%USERPROFILE%\.cargo\bin` 之前时才会用到 mise 的 `cargo` wrapper；修改 `Path` 后需重启这些程序。

为加快 Windows 上的 Rust 编译、链接与 `nextest` 进程启动，可将仓库目录（至少 `target/`）、`%LOCALAPPDATA%\mbx`、`%USERPROFILE%\.cargo` 与 `%USERPROFILE%\.rustup` 加入 Windows Defender 实时扫描排除项，或将仓库与 `mbx` 缓存放到 Windows 11 Dev Drive（ReFS）上。

### 首次安装

在仓库根目录执行：

```sh
mise install
rustup toolchain install
npm ci
```

### 运行各客户端

- **守护进程与网页端**：先执行 `just web-build`，再执行 `just rust-dev`（`lemma-daemon` 在编译期嵌入 `web/dist`，监听 `http://127.0.0.1:1025`）。网页端热重载开发可配合已启动的守护进程运行 `just web-dev`。网页端的构建、开发、lint 与测试脚本会先运行 `npm run gen:wire`，通过 Cargo 生成 `web/src/gen/wire/` 与 `web/src/gen/surface/` 中的 TypeScript 类型，并编译 `web/src/gen/surface.wasm`（[architecture.zh.md](architecture.zh.md#crate-分层)），因此仅开发网页端也需要 Rust 工具链及其 `wasm32-unknown-unknown` target。
- **桌面端**：`just desktop-dev` 构建 `lemma-napi` 与网页端渲染层并启动 Electron（[desktop/AGENTS.md](../desktop/AGENTS.md)）。`just desktop-package` 打包 release 构建的应用，`just desktop-make` 还会为当前平台生成安装包。
- **Android**：`just android-build` 默认仅针对 `arm64-v8a` 打包 debug APK（在 Android Studio 中则自动匹配当前连接设备的首选 ABI；可通过 `-Plemma.android.abis=all` 或逗号分隔子集如 `-Plemma.android.abis=x86_64` 覆盖，加 `-Plemma.rust.profile=release` 则默认构建全部 4 个 ABI 的 release JNI 库，见 [android-native/AGENTS.md](../android-native/AGENTS.md)）。

## 参考

### 环境变量

| 变量 | 读取方 | 含义 |
| --- | --- | --- |
| `LEMMA_DATA_DIR` | `lemma-daemon` | `lemma.lock`、`sessions/`、`providers.json`、`auth.db`、`environment.json`、`drafts.json`、`cache/`、`workspaces/`、`scratch/` 与 `logs/` 所在的数据目录（默认 `./data`） |
| `LEMMA_PORT` | `lemma-daemon` | `lemma-daemon` 在 `127.0.0.1` 上监听的 TCP 端口（默认 `1025`） |
| `RUST_LOG` | `lemma-daemon`、`lemma-napi`、`lemma-uniffi` | 终端与 `logs/` 日志输出的 `tracing` 过滤指令（默认 `info`） |
| `LEMMA_ENGINE_PROFILE` | `desktop/` | 未打包桌面端加载 `lemma-napi` 所用的 Cargo profile（默认 `debug`） |
| `ANDROID_HOME` | `android-native` Gradle 构建 | Android SDK 路径（也可写在 `local.properties`） |

`lemma-daemon` 会从工作目录或最近的父目录加载 `.env`；进程中已设置的环境变量优先级更高。

### Worktree

进行大型任务或并行开发时，在主目录旁新建独立 worktree（[AGENTS.md](../AGENTS.md#git-and-documentation)）：

```sh
git worktree add ../lemma-<topic> -b <type>/<topic>
cd ../lemma-<topic>
npm ci --prefer-offline
```

- 每个 worktree 都要单独运行 `npm ci`：Windows 上 `node_modules/@lemma/*` 使用绝对路径 junction，直接复用主目录的 `node_modules/` 会指向错误源码。
- 如需 `.env` 或 `local.properties`，手动从主目录复制；编译 `lemma-daemon` 前先执行 `just web-build`。
- 执行 `git worktree remove ../lemma-<topic>` 后，Windows 会残留 `node_modules/@lemma` junction 及外层目录，需手动删除残留目录。

### 构建缓存

Cargo 通过 `mbx`（由 `mise.toml` 的 `[wrappers.cargo]` 接管）在多 worktree 与 CI 间复用编译产物（`cargo check` 与 `cargo clippy` 构建于 `target/check/`）。可用 `mbx doctor` 检查配置，`mbx explain --last` 查看缓存命中，`MBX_DISABLE=1` 单次跳过缓存。

[Cargo.toml](../Cargo.toml) 通过 `default-members` 让默认 Cargo 调用跳过两个 `cdylib` 宿主（`lemma-napi`、`lemma-uniffi`）与 `lemma-uniffi-bindgen`；需要构建它们时显式传入 `-p <crate>` 或 `--workspace`。排查编译耗时或意外重编时，可运行 `cargo test -p <crate> --no-run --timings`（查看 `target/cargo-timings/cargo-timing.html`）或 `CARGO_LOG=cargo::core::compiler::fingerprint=info cargo check -p <crate>`。

### CI 工作流

[.github/workflows/](../.github/workflows/) 下的检查与覆盖率工作流调用与本地相同的 `just` recipe。各工作流的触发条件、路径过滤、系统矩阵与缓存配置以工作流文件本身为准。

pull request 与 `main` push 运行时每个 job 只使用一个 Ubuntu runner；各领域 `ubuntu-latest` 测试 job 同时采集覆盖率并上传至 Codecov（[testing.zh.md](testing.zh.md#覆盖率)）。[Nightly 工作流](../.github/workflows/nightly.yml)以 `full: true` 调用同一组工作流，额外运行 Windows、macOS 与 Linux arm64 测试、全部 Android ABI 构建与桌面端打包，并对全部语言执行 CodeQL 分析；CodeQL 只在 Nightly 或手动触发时运行。合并前需要验证平台相关代码时，在分支上手动触发相应工作流并勾选 `full`。

每个 job 只安装其 `install_args` 列出的 mise 工具：所有工作流都设置 `MISE_AUTO_INSTALL: false`，任何命令都不会按需安装 `mise.toml` 中的其余工具；需要其他工具的 job 须将其加入 `install_args`。

[Models snapshot 工作流](../.github/workflows/models-snapshot.yml)每周运行 `just models-snapshot`，快照有变化时以 `chore/models-snapshot` 分支创建或更新同一个 pull request，并在该分支上触发 Repo CI 与 Rust CI。

[Repo CI](../.github/workflows/repo-ci.yml) 在合并前执行 `just actions-lint-check`，对 `.github/` 运行按 [.github/arbitre.yaml](../.github/arbitre.yaml) 配置的 `arbitre --strict-exit`（配合 `shellcheck` 检查 `run:` 脚本）；当 `.github/` 或 `mise.toml` 变更时，`just check-plan` 会选中该 recipe。

### GitHub 项目看板

任务条目统一在 `MistVesper` 组织下当前未关闭的非模板 `Lemma Product <YYYY>` 看板上追踪。脚本与命令行操作通过 `gh project list`、`gh project field-list` 与 `gh project item-list` 动态解析活跃看板、`Status` 字段及选项标识，避免写死年度编号或内部 ID，确保年度切换看板后流程持续有效。

- **`Backlog`：** 新建 Issue（由看板规则自动加入）、未排期事项以及常驻路线图（`#142`）。
- **`Todo`：** 已排入当前批次、准备依次开展的 Issue，以及尚未关联 Issue 的打开中 pull request。
- **`In Progress`：** 正在实施中的 Issue。创建正文含 `Closes #<n>` 的 pull request 时，看板会自动将该 Issue 移入此列；在本地分支或 worktree 开发并直接合并到 `main` 时，开工时在看板界面拖动或通过 `gh project item-edit` 移入 `In Progress`，若中途暂停或放弃则移回 `Todo` 或 `Backlog`。
- **`Done`：** 已关闭 Issue 与已合并 pull request。合入 `main` 的 pull request 正文或提交 trailer 包含 `Closes #<n>` 或 `Fixes #<n>` 时，推送后由 GitHub 自动关单并移入此列（满 2 周自动归档）。部分完成时使用 `Refs: #<n>`，按后续安排保留开启于对应状态列，或关单并新建独立后续 Issue。

排期日期以活跃看板的 `Target date` 字段（`YYYY-MM-DD`）作为主截止日期，`Start date`（`YYYY-MM-DD`）为可选字段，用于在看板的 Roadmap 视图中展示起止跨度。当打开中的 Issue 或 pull request 未填写 `Target date` 且关联了带 `dueOn` 的仓库 Milestone 时，外部日历与脚本回落读取该 Milestone 的 `dueOn` 前 10 位（UTC 日期 `YYYY-MM-DD`）；`createdAt`、`updatedAt` 与 `closedAt` 属于操作时间戳，禁止充当截止日期。`Backlog` 与 `Todo` 中的条目默认留空 `Target date`（已有明确截止日的 `Todo` 条目可提前填写），进入 `In Progress` 动工且已有明确目标日时再填写 `Target date`（以及可选的 `Start date`）；已关闭条目、`Done` 列条目、常驻追踪项（`#142`、`#260`）、外部阻塞项与未排期项不设置截止日期。`DraftIssue` 卡片仅用于临时草稿，进入 `Todo` 或 `In Progress` 前须转为仓库 Issue，以便跨年度看板保持稳定的全局节点 ID。

年度切换看板（从 `Lemma Product <YYYY>` 迁至 `Lemma Product <YYYY+1>`）时，从 `[TEMPLATE] Lemma Product`（已内置 `Target date` 与 `Start date` 字段）创建新看板，绑定仓库 [MistVesper/lemma](https://github.com/MistVesper/lemma)，开启 `Sync with issue status` 与 `Auto-add to project`，并在通过 `gh project item-add` 迁移未关闭条目时同步搬运每条的 `Status`、`Target date` 与 `Start date` 字段值。核对新看板的未关闭条数及全部已迁移日期与旧看板一致后，再关闭旧看板的 `Auto-add to project` 或将其关闭归档。

### 数据文件格式

由生成器或构建读取的仓库自有数据按内容选用 YAML 或 JSON；第三方工具配置使用该工具读取的格式。

- **YAML：** 需要注释或双语文字的手写文本，如 [i18n/](../i18n/README.zh.md) 中的界面文案、[glossary.yaml](glossary/glossary.yaml) 与[翻译配对记录](pairing/README.zh.md)（`foo.pairing.yaml`）。
- **JSON：** 遵循基于 JSON 的标准或由 Rust 构建解析的结构化数据，如 [design/tokens.json](../design/tokens.json)（W3C Design Tokens 格式）与 [crates/lemma-provider/presets/](../crates/lemma-provider/presets/) 中的预置服务商预设（由 `crates/lemma-provider/build.rs` 通过 `serde_json` 固化）。`just models-snapshot` 将 models.dev 注册表下载到 `crates/lemma-provider/models-dev/snapshot.json`，由同一构建脚本压缩后写入二进制文件；提升 `CatalogFile` 的 schema 版本后须运行该命令。构建脚本在 `just models-snapshot` 编译期间读取该文件，因此文件缺失或含有合并冲突标记时，须先运行 `git checkout origin/main -- crates/lemma-provider/models-dev/snapshot.json` 恢复该文件。
