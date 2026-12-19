<a id="chrono-harness-judge-cost-使用说明"></a>
# Working with chrono-harness-judge-cost

[简体中文](USAGE.zh-CN.md) · [Product guide](../README.md) · [Project instructions](../CLAUDE.md) · [Chrono Harness](https://github.com/chrono-harness/chrono-harness-main)

Cost compares declared costs at the base and candidate revisions and measures serial attempts. Use `dev` for everyday development and PRs. Stable releases come from `main`.

## Set up a checkout

Run these commands from the repository root on first checkout.

```sh
mise trust
mise run harness-setup
```

At the start of a task run `mise run harness-setup` to install selected tools and refresh the root guide. After success reread [AGENTS.md](../AGENTS.md), the alias for CLAUDE.md. If installation fails, check platform support, the download diagnostic and the pinned checksum. A failed rule download preserves the existing instructions. Restore connectivity and repeat setup.

The default `pinned` policy uses the [mise recipe](../.config/mise/conf.d/chrono-harness.toml). In [template answers](template-answers.yml), `tool_versions` selects stable, preview or an exact tag per tool. To temporarily install each selected organization tool's latest preview, run `CHRONO_TOOL_CHANNEL=preview mise run harness-setup`. Substitute `stable` or an exact `v` tag as needed. Run ordinary setup to restore repository choices. [CI installation](ci/install.sh) uses registered check tools. Branches, tags and detached HEAD follow the same rules.

<a id="本仓验证"></a>
## Verify a change

From the repository root run `mise exec -- ./check.sh`. The Git change set selects cost report consumers and proofs for the product and independent expectations. See the [product](../crates/judge-cost) and [native tests](../crates/judge-cost-tests).

Without arguments the script installs registered tools and runs `chrono-harness check` with the caller's PATH. The check source defaults to `local`. With arguments it passes them to the registered Host Bootstrap seed for the [native check](ci/native-check.json).

Worktrees and CI use Git 2.36 or later for `git worktree list --porcelain -z`. The script uses arrays and builtins available in macOS Bash 3.2. The native tests pin `sha2 0.11.3`, which needs Rust 1.88 or later. Verus uses the registered toolchain and compiler artifact protocol. The build toolchain resolves SDK and system libraries.

On failure read the first diagnostic and check the base and candidate commits. Repair the registration or input and repeat the check. GitHub's `check` verifies unit results for the same fixed candidate. Use `mise exec -- chrono-pr pr-reminders` for local reminders. Query GitHub with `mise exec -- chrono-pr pr-status --pr NUMBER --head-sha SHA`, replacing NUMBER and SHA with the PR number and full head commit.

## Change the template language

In a clean worktree select English or Simplified Chinese with the command below. Commit generated files with the answers.

```sh
uvx --from copier==9.19.1 copier update --vcs-ref :current: --answers-file .chrono-harness/template-answers.yml --skip-answered --ask language
```
