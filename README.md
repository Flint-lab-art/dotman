# dotman

`dotman` is a small Rust CLI for storing, comparing, editing, and applying configuration files from a central directory.

## Install

Download the archive for your operating system from [GitHub Releases](https://github.com/Flint-lab-art/dotman/releases), extract it, and put the `dotman` executable on your `PATH`.

To install from source, install Rust and `make`, then run:

```sh
make install
```

The binary is installed to `~/.local/bin/dotman`. Override the install prefix with `make install PREFIX=/some/path` or set `BINDIR` directly.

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

- `dotman init` interactively configures the data directory, Git tracking and optional remote, and apply backups. Use `--path <dir>` to select a data directory, `--no-git` to skip Git, or `--git` to enable it without prompting. Non-interactive runs initialize defaults.
- `dotman add <path> [--name <name>] [--target <path>]` adds a file.
- `dotman list` lists managed entries.
- `dotman status` reports `source-missing`, `target-missing`, `synced`, or `different` for each entry.
- `dotman remove <name>` removes an entry and its stored copy. It does not modify the target file.
- `dotman diff <name>` compares the stored file with its target.
- `dotman edit <name>` opens the stored file in `$VISUAL`, `$EDITOR`, or `vi`.
- `dotman apply <name>` copies the stored file to its target, backing up an existing target.
- `dotman git <git arguments...>` runs Git in the dotman data directory.
- `dotman tui` opens a split-pane entry list with details and diff. Use arrows or `j`/`k` to navigate, `a` to apply, `e` to edit, `d` to remove after confirmation, and `q` to quit.

## Data location and settings

By default, dotman stores its manifest, managed files, backups, and `config.toml` under the platform configuration directory in `dotman/`. `dotman init --path <dir>` selects a custom data directory and persists that selection in `dotman-location.toml` under the platform configuration directory. `DOTMAN_HOME` overrides the selected directory for the current process; `DOTMAN_CONFIG_DIR` changes where dotman reads and writes the location pointer.

`config.toml` currently supports:

```toml
backup = true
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
