---
title: Completions and exit codes
description: Print a shell completion script for bash, zsh, fish, elvish, or PowerShell, and what the exit codes of kiseri mean.
---

# Completions and exit codes

:::warning Unreleased
The commands on this page work in the repository on SQLite and Postgres. Nothing is released yet, and names and flags can change before v0.1.0. [The `kiseri` command](/guide/cli) says how to build the binary from a checkout.
:::

## completions

`kiseri completions <shell>` prints a completion script to stdout. The shell is `bash`, `elvish`, `fish`, `powershell`, or `zsh`. For zsh:

```sh
kiseri completions zsh > ~/.zfunc/_kiseri
```

## Exit codes and errors

| Code | Meaning |
| --- | --- |
| 0 | The command succeeded |
| 1 | The command failed: a bad config, a database error, a migration error, a refused confirmation |
| 2 | A usage error, such as an unknown command or two flags that conflict. clap prints it |

Progress and results go to stdout. A failure goes to stderr as `error: <message>`, followed by one `caused by:` line for each cause the message does not already hold. A failing migration prints the lines of the migrations that finished before it. A command handed to a [runner](/guide/cli/migrations#rust-migrations) exits with the runner's code.
