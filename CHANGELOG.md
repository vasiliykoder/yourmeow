# Changelog

## [3.1.0] - 2026-12-11

### Added

- a command palette (`ctrl+k`): every action and every open file behind one fuzzy filter, with the
  shortcut beside each command.
- global project search (`ctrl+shift+f`): text and file names across the whole project, the line is
  shown, enter opens it in the editor. palette and search stay available while a terminal has the
  keyboard.
- the build theater (`ctrl+shift+b`): every step of the last build on one clock, the time it took,
  cache and reuse counts, the parallelism and the critical path.
- desktop notifications when a build succeeds, fails or is stopped, with an optional sound. the
  best system tool is used (`notify-send`, `osascript`, a Windows toast, `canberra-gtk-play` or
  `paplay`), no new dependency.
- smart diagnostics: each error and warning gets a short plain-language next step, shown below the
  issue and in the step inspector, with the first error leading when there are several.
- the dependency graph (`ctrl+shift+g`): targets, steps and packages in columns by depth, pan,
  wheel zoom and a fit button, colored by what the last build did.
- the theme studio (`ctrl+alt+t`): accent, design, mode, corners and backdrop on one page with a
  live preview, a match-the-logo button and a theme file that can be saved and loaded.
- the size map (`ctrl+alt+u`): a squarified treemap of a built deb, ipa or `.app`. a deb is unpacked
  through its data member, an ipa read from its zip directory, and the real file sizes are shown.
- the release center (`ctrl+alt+r`): the packages of the project, their sizes and hashes, the
  newest changelog section as notes and the exact `gh release create` command, run in the project
  folder. `SHA256SUMS` is written next to the project.
- the device lab (`ctrl+alt+d`): the guests brighton can boot today, the iPhone 4S target, and one
  button to open brighton or install the newest package.
- the desktop AppImage now also carries the `yourmeow` command line tool, so builds, packaging and
  release checks run from the window without a second install.
- `MEOW_SELF` names the binary the internal pack and verify commands run with; the window sets it
  to the tool beside it and otherwise the running executable is used.

### Changed

- the desktop shell has a Tools menu with the palette, the search and the seven new pages, and the
  appearance settings gain the notification switches and a Theme Studio button.
- the key map grows from 14 to 22 actions; every new shortcut can be rebound like the others.

## [3.0.4] - 2026-12-10

### Added

- the **yourmeow Studio** design, now the default: ink surfaces, an ember accent, a soft accent
  glow behind the welcome screen, crisper cards and a slim accent line under the toolbar. the
  studio is visibly different from the upstream Material You look.
- a `Corners` setting: sharp, soft or round. it moves the cards, dialogs, fields and controls
  together.
- a `Backdrop` setting: solid, accent glow or a faint blueprint grid, painted behind the welcome
  screen.
- the `Design` setting now offers yourmeow Studio next to Material You and Xcode, and picking a
  preset moves the corners to that preset. the accent, theme, density, font and scale stay free.

### Changed

- the default palette is ember on ink, the default mode is dark and the default accent matches the
  paw instead of the old red.
- an old settings file written with the material default is lifted to the studio once; a deliberate
  Xcode choice is kept.

## [3.0.3] - 2026-12-09

### Added

- `yourmeow about`: prints the version, the fork maintainer, the upstream links and the license.
- credits on the welcome screen and in the About dialog, with links to `vasiliykoder` (fork
  maintainer) and `sqmrak` (upstream meow author).
- a Credits section in the README.

### Changed

- the desktop shell is branded `yourmeow`: window title, window app id, welcome wordmark with a
  `FORK` badge, status bar label and a reworked About dialog.
- `yourmeow-gui --version` prints `yourmeow-gui v3.0.3`, and the command line messages use the
  `yourmeow` prefix.
- version bumped to 3.0.3.

## [3.0.2] - 2026-12-09

### Added

- Linux AppImages: `yourmeow` for x86_64 and arm64, and `yourmeow-gui` (the desktop shell) for
  x86_64. They are self-contained and need no install, only `chmod +x`.
- `yourmeow update [--check] [--version V] [--to FILE]`: downloads the latest release for the host,
  checks the archive against the published `SHA256SUMS` and swaps the running binary. macOS points
  at a source build, Windows leaves the new executable next to the old one.
- the release workflow now builds and attaches the AppImages alongside the archives.

### Changed

- version bumped to 3.0.2; `--version` prints `yourmeow v3.0.2 (meow-compatible)`.
- the desktop shell prints `yourmeow-gui v3.0.2` for `--version`.
- `SHA256SUMS` now also covers the `.AppImage` assets.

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
- `install.sh` for Linux: resolves the latest release, verifies the checksum and installs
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
