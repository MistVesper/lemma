# 测试

[English](testing.md) | 中文

Lemma 如何在仓库各部分组织、运行与度量测试。

## 测试分层

| 区域    | 命令                                                | 放置位置与运行环境                                                                                                                                                                                                                                                                                   |
| ------- | --------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rust    | `just rust-test`（`cargo nextest run --workspace`） | 单元测试放在对应源文件末尾的 `#[cfg(test)] mod tests`；公共 API 集成测试放在 `<crate>/tests/`。`nextest` 为每个测试启独立进程且不跑 doctest；`NEXTEST_PROFILE=ci` 按 [.config/nextest.toml](../.config/nextest.toml) 输出 JUnit XML。编译 `lemma-daemon` 前需先构建 `web/dist`（`just web-build`）。 |
| 网页端  | `just web-test`（`vitest run`）                     | 与模块同目录的 `src/**/*.test.{ts,tsx}`，在 `happy-dom` 下配合 Testing Library 与英文文案运行。                                                                                                                                                                                                      |
| 桌面端  | `just desktop-test`（`vitest run`）                 | 与模块同目录的 `src/**/*.test.ts`，仅 mock `electron`。                                                                                                                                                                                                                                              |
| 共享包  | `just packages-test`（`vitest run`）                | 与模块同目录的 `src/**/*.test.{ts,tsx}`，在 `happy-dom` 下运行。                                                                                                                                                                                                                                     |
| Android | `just mobile-android-test`                          | `:mobile:androidApp` 的 Robolectric 单元测试与 `:mobile:shared` 的 JVM 宿主机测试（`commonTest` + `androidHostTest`），无需真机或模拟器。                                                                                                                                                            |

进行快速 Rust 调试闭环时，用 `cargo nextest run -p <crate> <filter> --no-capture`（配合 `RUST_BACKTRACE=1` 查看 panic 堆栈）定位单个 crate 与测试用例，避免每次运行整个 workspace。

## 覆盖率

五个区域均强制执行覆盖率门槛（`just rust-cov`、`just web-cov`、`just desktop-cov`、`just packages-cov`、`just mobile-android-cov`）：

- **网页端、桌面端、共享包**：语句、分支、函数、行覆盖率低于 100% 即失败（排除项见各自的 `vitest.config.*`）。
- **Rust**：通过 `cargo llvm-cov nextest` 检查，任意未覆盖行或函数即失败（排除项见 [.cargo/config.toml](../.cargo/config.toml)）。
- **Android**：通过 Kover 与 `verifyCoverage` 检查，任意未覆盖行、未调用方法或 Composable 函数外未命中分支即失败（排除项见 `mobile/androidApp/build.gradle.kts`）。

[codecov.yml](../codecov.yml) 在总覆盖率相对基准下降超过 1% 时使项目状态失败，并关闭 patch 覆盖率门禁。

## 优先真实实现，少用 mock

优先运行真实代码，只在模型网络边界做假：

- Rust 存储与工具使用内存 SQLite（`lemma_db::in_memory`）或临时目录，向真实适配器与 `InProcessEngine` 喂入脚本化的厂商 SSE 或本机回环 HTTP 响应。
- Android 在 `MapSettings` 上运行 `SettingsRepository`，并让 `ConnectLemmaClient` 对接宿主机编译的 `lemma-uniffi` 引擎与回环 mock 模型服务。
- 依赖时间的网页端逻辑使用 vitest 假时钟。

## 测试编写原则

- **围绕公共接口验证结果**：通过模块对外公开的 API 检查返回值或用户可见效果，使测试与私有实现、内部调用细节及底层存储解耦，重构内部代码时测试依然稳定通过。
- **独立定义预期输出**：用明确的字面量或独立准备的 fixture 写出预期结果，使其与被测实现相互独立，避免用同一套逻辑自证正确。
- **按单个行为小步推进**：先写测试再写实现时，每次只为一个明确行为补充失败测试，写出能使其通过的最小实现后再进入下一个。
