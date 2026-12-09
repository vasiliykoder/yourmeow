# Changelog

## [3.0.1] - 2026-12-09

first release of the `yourmeow` fork, based on meow `3.0.0-stable` (`28aead9`).

### Added

- GitHub Actions release workflow: builds Linux x86_64, Linux arm64 (musl, static) and Windows
  x86_64 binaries and attaches them to the GitHub release. macOS builds from source for now.
- iOS SDKs 10.0, 10.1 and 10.2 in `yourmeow sdk` (pinned to `GrowtopiaJaw/iPhoneOS-SDK`;
  these are the unpatched Apple SDKs, 10.3 remains the patched `theos/sdks` build).
- `yourmeow ios` lists every minor release from 2.0 to 12.4, including 10.0–10.3, plus 13.0–18.0
  and 26.0.
- `SHA256SUMS` for every release asset.
- `install.sh` for Linux and macOS: resolves the latest release, verifies the checksum and installs
  `yourmeow` plus the `meow` alias into `~/.local/bin` (configurable with `PREFIX`).
- CI workflow running `cargo test --locked` and a release build on pushes and pull requests.

### Changed

- the command-line binary is now `yourmeow`; unix archives and the Windows zip still include a
  `meow` alias for compatibility.
- `--version` prints `yourmeow v3.0.1 (meow-compatible)`.
- the terminal banner and error prefix use the `yourmeow` name.
- documentation rewritten for the fork, with download and install instructions.

### Compatibility

- `meow.toml`, `MEOW_*` environment variables, cache locations and command-line options are
  unchanged.
- the build engine is unchanged from upstream commit `28aead9`.
