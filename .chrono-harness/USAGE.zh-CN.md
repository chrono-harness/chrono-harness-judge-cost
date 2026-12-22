# chrono-harness-judge-cost 使用说明

[English](USAGE.md) · [产品说明](../README.zh-CN.md) · [工作指南](../CLAUDE.zh-CN.md)

组件的用途、开发仓库和示例见 [Chrono Harness 用户与开发者入口](https://github.com/chrono-harness/chrono-harness-main)。

比较变更前后的声明成本。

开发分支为 `dev`。日常 PR 合入开发分支，正式版从 `main` 发布。

首次检出运行 `mise trust` 和 `mise run harness-setup`。普通安装为每个选定的 Chrono 命令解析最新正式版。[安装请求](installer/request.json) 采用[模板答案](template-answers.yml)中的 `stable`。使用 `tool_versions` 单独指定版本时同步更新两处。[mise 选版配置](../.config/mise/conf.d/selected-chrono-harness.toml) 读取本次安装收据中的版本和平台摘要。

临时运行 `CHRONO_TOOL_CHANNEL=preview mise run harness-setup` 试用预览版，也可以指定 `stable` 或精确的 `v` 标签。再次运行普通安装即可恢复本仓选择。[CI](ci/install.sh) 使用固定组件 Action 和登记配方，实际版本见该次检查记录。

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

## 本地工作树维护

在主检出运行 `mise run harness-setup` 会按[发行固定值](maintenance-worker.toml)安装或刷新本克隆每两小时一次的维护。CI 和关联检出跳过安装。`CHRONO_WORKTREE_TIMER=off mise run harness-setup` 只跳过本次安装。要停用已有服务，在主检出运行 `mise exec -- chrono-worktree host-maintenance-uninstall --host-root . --label-prefix chrono.worktree`。

升级后用 `mise exec -- chrono-worktree status --host-root .` 查看登记与保护原因。旧登记不会自动改写。核对目标检出的归属、尚未交接的工作和[清理策略](cleanup.json)后，在主检出逐项运行 `mise exec -- chrono-worktree migrate --host-root . --path "$path" --adopt-cleanup-policy`，其中 `path` 是已登记检出的绝对路径。若迁移被拒绝，保留现场并按回执处理。

原策略以创建后 23 小时和 24 小时分别判定复用与删除。现在两者都要求连续空闲 24 小时，首次观察、受管使用和最近写入均须满足窗口。只读访问需使用租约。仍在使用、身份未知、诊断未交接或保全失败的工作继续保留。维护不删除原分支。按回执 `source_preservation` 中的 `original_ref`、`index_ref` 和 `retained_ref` 在新目录[恢复并核对差异](https://github.com/chrono-harness/chrono-harness-example/blob/4f6083cd8f3e1ee8147cf6ff7ed9ef2041fd7d55/README.md#L50)。
