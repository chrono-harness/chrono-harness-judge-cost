# chrono-harness-judge-cost 使用说明

[English](USAGE.md) · [产品说明](../README.zh-CN.md) · [工作指南](../CLAUDE.zh-CN.md)

组件的用途、开发仓库和示例见 [Chrono Harness 用户与开发者入口](https://github.com/chrono-harness/chrono-harness-main)。

比较变更前后的声明成本。

开发分支为 `dev`。日常 PR 合入开发分支，正式版从 `main` 发布。

首次检出运行 `mise trust` 和 `mise run harness-setup`。本仓默认安装策略为 `pinned`。固定配方读取 [.config/mise/conf.d/chrono-harness.toml](../.config/mise/conf.d/chrono-harness.toml)。模板答案 `tool_versions` 可以为每个工具选择 stable、preview 或精确标签。临时运行 `CHRONO_TOOL_CHANNEL=preview mise run harness-setup` 会为已选组织工具安装各自最新测试版，也可以把 `preview` 换成 `stable` 或精确的 `v` 标签。再次运行普通安装即可恢复本仓选择。本仓 CI 由 `.chrono-harness/ci/install.sh` 安装登记的检查工具。各分支、标签和 detached HEAD 使用相同规则。

开始任务时运行 `mise run harness-setup` 刷新根指南，成功后重新阅读本仓的 `AGENTS.md` 或 `CLAUDE.md`。完整规则和本仓开发步骤见根 [CLAUDE.md](../CLAUDE.md)。

用 `mise exec -- chrono-pr pr-reminders` 查看本地提醒，再运行 `mise exec -- chrono-pr pr-status --pr NUMBER --head-sha SHA` 查询 GitHub。

## 安装与检查故障

安装失败时先核对平台、下载错误和固定版本校验值。规则刷新失败会保留已有指令，恢复连接后重新运行安装命令。检查失败时核对首个诊断和两端提交，修正登记或输入后从仓库根目录重新检查。GitHub 的 `check` 还要核对同一候选的原始单元结果。

## 本仓验证

产品位于 [`crates/judge-cost`](../crates/judge-cost)。原生测试位于 [`crates/judge-cost-tests`](../crates/judge-cost-tests)。在仓库根目录运行 `mise exec -- ./check.sh` 执行本仓的检查。

无参数时，`check.sh` 先安装登记的检查工具，再沿用调用方的 `PATH` 执行 `chrono-harness check`，检查来源默认为 `local`。带原生检查参数时，入口将参数交给 Host Bootstrap，由它执行 [.chrono-harness/ci/native-check.json](ci/native-check.json) 登记的检查。

工作树和 CI 需要 Git 2.36 引入的 `git worktree list --porcelain -z`。检查入口使用 Bash 数组和内建命令，macOS 的 Bash 3.2 支持这些语法。原生测试锁定的 `sha2 0.11.3` 要求 Rust 1.88 或更新版本。Verus 验证使用登记工具链及其编译产物协议。SDK 和系统库由当前工具链在构建时解析。

## 切换模板语言

要切换项目语言，在干净的工作区运行以下命令选择英文或简体中文。将生成文件和答案一起提交。

```sh
uvx --from copier==9.19.1 copier update --vcs-ref :current: --answers-file .chrono-harness/template-answers.yml --skip-answered --ask language
```
