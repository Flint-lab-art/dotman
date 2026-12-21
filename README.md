# dotman

`dotman` is a small Rust CLI for storing, comparing, editing, and applying configuration files from a central directory.

Help, CLI prompts, and TUI labels use Simplified Chinese when the system locale starts with `zh`; otherwise they use English. Locale precedence is `LC_ALL`, `LC_MESSAGES`, then `LANG`. See [简体中文文档](README.zh-CN.md).

## Install

Download the archive for your operating system from [GitHub Releases](https://github.com/Flint-lab-art/dotman/releases), extract it, and put the `dotman` executable on your `PATH`.

To install from source, install Rust and `make`, then run:

```sh
make install
```

The binary is installed to `~/.local/bin/dotman`. Override the install prefix with `make install PREFIX=/some/path` or set `BINDIR` directly.

Generate zsh completion with `dotman completions zsh`, or install it with `make completions-zsh`. The default completion directory is `~/.zfunc`; add this to `~/.zshrc`:

```sh
fpath=(~/.zfunc $fpath)
autoload -Uz compinit && compinit
```

Restart zsh or run `exec zsh` to load it. To use another directory, set `ZSH_COMPLETION_DIR` when running the Make target.

## Quick start

```sh
dotman init
dotman add ~/.zshrc
dotman list
dotman diff zshrc
dotman edit zshrc
dotman apply zshrc
```

`add` copies a file into dotman's managed storage and adds an entry to the manifest. The name is inferred from the filename (`.zshrc` becomes `zshrc`); use `--name` to choose another name. `--target` overrides the original path used by `apply`.

## Commands

- `dotman init` interactively configures the data directory, Git tracking and optional remote, apply backups, and the default interface. Choose `cli` or `tui`; running bare `dotman` opens that interface. Explicit subcommands always run directly. Use `--path <dir>` to select a data directory, `--no-git` to skip Git, or `--git` to enable it without prompting. Non-interactive runs default to CLI.
- `dotman add <path> [--name <name>] [--target <path>]` adds a file or an entire directory tree. Directory structure is preserved; symbolic links are rejected.
- `dotman list [--plain]` lists entries as a table or tab-separated rows for scripts.
- `dotman status [--plain]` reports `source-missing`, `target-missing`, `synced`, or `different` in a table or tab-separated rows.
- `dotman remove <name>` removes an entry and its stored copy. It does not modify the target file.
- `dotman diff <name>` compares the stored file with its target; for directory entries it reports changed and new files.
- `dotman edit <name>` opens the stored file in `$VISUAL`, `$EDITOR`, or `vi`.
- `dotman apply <name>...` copies selected files or mirrors selected directory trees to their targets, backing up existing targets. Directory apply removes target files absent from the managed tree. `--all` applies every entry; batch applies show a preview and ask for confirmation in a terminal. Use `--yes` for automation.
- `dotman git <git arguments...>` runs Git in the dotman data directory.
- `dotman version` prints the installed version (`--version` is also supported).
- `dotman tui` opens a split-pane list with details and diff. Use `A` to open the import dialog, `n` to open the new-file dialog, `/` to search, `f` to filter, arrows or `j`/`k` to select, `gg` to jump to the first entry, `G` to jump to the last entry, PageUp/PageDown or `J`/`K` to scroll details, `a` to apply, `s` to sync Git, `e` to edit, `d` to remove after confirmation, and `q` to quit. Dialogs use Tab to move between fields, Enter to advance/confirm import, Ctrl-Enter to create, and Esc to cancel.

## Data location and settings

By default, dotman stores its manifest, managed files, backups, and `config.toml` under the platform configuration directory in `dotman/`. `dotman init --path <dir>` selects a custom data directory and persists that selection in `dotman-location.toml` under the platform configuration directory. `DOTMAN_HOME` overrides the selected directory for the current process; `DOTMAN_CONFIG_DIR` changes where dotman reads and writes the location pointer.

`config.toml` supports:

```toml
backup = true
default_ui = "cli" # or "tui"
```

When enabled (the default), applying over an existing target copies the old file into `backups/` with a unique nanosecond timestamp suffix. When disabled, apply replaces the target without a backup. `remove` deletes the managed copy and manifest entry but leaves the target untouched. See [manifest.example.toml](manifest.example.toml) for the manifest format.

When Git is enabled during `init`, dotman initializes a repository and may add the provided remote as `origin`. It does not create an initial commit or push automatically; use `dotman git status`, then regular Git commands when ready.

## Development

```sh
make              # show available targets
make dev          # debug build
make release      # optimized build
make test         # unit and integration tests
make check        # format, tests, and Clippy
make package-dev  # development archive in dist/
make package     # formal archive in dist/
make install-dev # install debug binary
make clean
```

GitHub Actions creates release archives only when a version tag matching `v*` is pushed.
