# dotman

`dotman` is a small Rust CLI for storing, comparing, editing, and applying configuration files from a central directory.

## Install

Download the archive for your operating system from [GitHub Releases](https://github.com/Flint-lab-art/dotman/releases), extract it, and put the `dotman` executable on your `PATH`.

To build from source, install Rust and run:

```sh
cargo install --path .
```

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
- `dotman status` reports whether each managed file is missing, synchronized, or different from its target.
- `dotman remove <name>` removes an entry and its stored copy. It does not modify the target file.
- `dotman diff <name>` compares the stored file with its target.
- `dotman edit <name>` opens the stored file in `$VISUAL`, `$EDITOR`, or `vi`.
- `dotman apply <name>` copies the stored file to its target, backing up an existing target.
- `dotman git <git arguments...>` runs Git in the dotman data directory.
- `dotman tui` opens an interactive entry list. Use arrows or `j`/`k` to navigate, Enter to view a diff, `a` to apply, `e` to edit, `d` to remove after confirmation, and `q` to quit.

## Data location

By default, dotman stores its manifest, managed files, and backups in the platform configuration directory under `dotman`. Set `DOTMAN_HOME` to use a different directory. See [manifest.example.toml](manifest.example.toml) for the manifest format.

## Development

```sh
cargo test
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
```

GitHub Actions creates release archives only when a version tag matching `v*` is pushed.
