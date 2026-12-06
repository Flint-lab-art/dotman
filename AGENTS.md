# Repository Guidelines

## Project Structure & Module Organization

This repository is a small Rust command-line application. `Cargo.toml` defines the package and dependencies, and `src/main.rs` contains the current executable entry point. Put additional application modules under `src/`; place integration tests in `tests/` and unit tests alongside the code they exercise. Cargo-generated build output belongs in `target/` and is ignored by Git.

## Build, Test, and Development Commands

- `cargo build` compiles the application in the default development profile.
- `cargo run -- [arguments]` builds and runs the CLI, passing optional arguments to it.
- `cargo test` runs unit and integration tests. Add tests as functionality is introduced.
- `cargo fmt --check` checks formatting; run `cargo fmt` to apply standard Rust formatting.
- `cargo clippy --all-targets --all-features -- -D warnings` runs lint checks and treats warnings as errors.

## Coding Style & Naming Conventions

Use Rust 2024 conventions and the standard `rustfmt` style (4-space indentation, no manual alignment). Use `snake_case` for functions, variables, and modules; `UpperCamelCase` for types and traits; and `SCREAMING_SNAKE_CASE` for constants and statics. Keep the CLI entry point focused and move substantive behavior into small, testable functions or modules. Avoid adding dependencies unless they provide clear value.

## Testing Guidelines

No test framework or test suite is present yet; use Rust's built-in test harness. Name tests for the behavior they verify, keep unit tests near implementation, and add integration tests under `tests/` for end-to-end CLI behavior. Run `cargo test` and `cargo fmt --check` before submitting changes; run Clippy when practical.

## Commit & Pull Request Guidelines

There is no Git history yet, so no established commit convention can be inferred. Use concise imperative commit subjects (for example, `Add config parsing`) and keep each commit focused. Pull requests should explain the user-visible change, note relevant validation commands and results, and link related issues. Include terminal output or screenshots only when they help reviewers understand CLI behavior.

## Security & Configuration

Do not commit credentials, machine-specific paths, or local configuration. Keep generated artifacts such as `target/` out of commits, and review dependency changes in `Cargo.toml` before adding them.
