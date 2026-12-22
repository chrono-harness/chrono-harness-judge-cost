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

Ordinary setup resolves the latest stable release of each selected Chrono command. The [installation request](installer/request.json) follows the [template answers](template-answers.yml). Keep both in sync when setting a per-tool `tool_versions` override. [mise](../.config/mise/conf.d/selected-chrono-harness.toml) reads versions and platform checksums from the resulting receipt.

Use `CHRONO_TOOL_CHANNEL=preview mise run harness-setup` to try a preview. You can also specify `stable` or an exact `v` tag. Rerun ordinary setup to restore the repository choices. [CI](ci/install.sh) uses fixed component actions and its registered recipe. Check the run for the versions used.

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

## Local worktree maintenance

Run `mise run harness-setup` in the primary checkout to install or refresh this clone's two-hour maintenance service using the [pinned worker](maintenance-worker.toml). CI and linked checkouts skip installation. `CHRONO_WORKTREE_TIMER=off mise run harness-setup` skips this installation only. To stop an existing service, run `mise exec -- chrono-worktree host-maintenance-uninstall --host-root . --label-prefix chrono.worktree` in the primary checkout.

After an upgrade, use `mise exec -- chrono-worktree status --host-root .` to review registrations and protection reasons. Existing registrations require explicit migration. Confirm the checkout's owner, pending work and [cleanup policy](cleanup.json) before running `mise exec -- chrono-worktree migrate --host-root . --path "$path" --adopt-cleanup-policy` in the primary checkout for each registered absolute path. If migration fails, preserve the checkout and follow the receipt.

Previously, reuse and deletion depended on creation age (23 and 24 hours respectively). Both now require 24 continuous idle hours since first observation, last managed use and last write. Readers must hold a lease. Active or unknown usage, pending diagnostic handoffs and preservation failures protect the checkout. Maintenance keeps the original branch. Use `original_ref`, `index_ref` and `retained_ref` from the receipt's `source_preservation` to [restore and check the changes](https://github.com/chrono-harness/chrono-harness-example/blob/4f6083cd8f3e1ee8147cf6ff7ed9ef2041fd7d55/README.md#L50) in a new directory.
