# Contributing to mcview

Thanks for your interest in improving mcview! This guide covers the basics of
building, testing, and submitting changes.

## Getting started

1. Fork the repository and clone your fork.
2. Make sure you have a working Rust toolchain (edition 2021 or newer):

   ```sh
   cargo --version
   ```

3. Build and run the test suite before making changes:

   ```sh
   cargo build --release
   cargo test
   ```

## Project layout

The implementation lives in a single crate:

- `src/main.rs` — CLI argument parsing, `.litematic` / `.schem` readers,
  NBT parsing, geometry/shape generation, rendering, `scene.json` export,
  diagnostics, and the test suite.
- `extract_minecraft_assets.py` — standalone helper that extracts vanilla
  block assets from a local Minecraft Java version JAR.
- `render.sh` — convenience wrapper around `cargo run --release`.
- `mcview-linux-x86_64` — prebuilt Linux x86_64 binary; rebuild with
  `cargo build --release` when shipping a new release.

## Making changes

- Keep changes focused. One logical change per pull request.
- Follow the existing code style in `src/main.rs` (compact, dependency-light
  Rust with `anyhow` for error handling).
- Add or update tests in the `#[cfg(test)] mod tests` block for anything
  that changes block shapes, texture resolution, schema loading, scene
  export, or diagnostics. Tests run with `cargo test`.
- Update `README.md` and `docs/` when behavior or the CLI surface changes.
- Do not add Minecraft asset files to the repository. The renderer always
  uses assets extracted locally from a user-owned version JAR; the asset
  helper must never download or redistribute game assets.

## Commit and pull request guidelines

- Write clear commit messages describing what changed and why.
- Fill in the pull request template: describe the change, the motivation,
  and how it was tested.
- Ensure CI passes (`cargo build` and `cargo test` on the workflow matrix).

## Reporting issues

Use the bug report or feature request templates in
[`.github/ISSUE_TEMPLATE`](.github/ISSUE_TEMPLATE). For bugs, include the
schematic file format (`.litematic` or `.schem`), the mcview command line
used, and the expected vs. actual output.

## License

By contributing, you agree that your contributions are licensed under the
project's [MIT License](LICENSE).
