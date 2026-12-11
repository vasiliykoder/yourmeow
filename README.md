# yourmeow

[![CI](https://github.com/vasiliykoder/yourmeow/actions/workflows/ci.yml/badge.svg)](https://github.com/vasiliykoder/yourmeow/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/vasiliykoder/yourmeow?label=download)](https://github.com/vasiliykoder/yourmeow/releases/latest)

**yourmeow** is a fork of [meow](https://github.com/sqmrak/meow), a parallel incremental build tool
for legacy iOS projects. it compiles and caches objects per architecture, tracks header and linker
inputs, and writes `deb` and `ipa` packages. the desktop editor in [`gui/`](gui/README.md) uses the
same planner and can run an iOS 6.1.6 guest through [brighton](docs/brighton.md).

this fork keeps the build engine compatible with meow and adds **ready-to-download binaries** for
every release, so the tool can be installed without a rust toolchain. it is maintained by
[vasiliykoder](https://github.com/vasiliykoder); upstream is [meow](https://github.com/sqmrak/meow)
by [sqmrak](https://github.com/sqmrak).

## download

prebuilt binaries are attached to every [release](https://github.com/vasiliykoder/yourmeow/releases/latest):

| platform | asset |
| --- | --- |
| Linux x86_64 (static) | `yourmeow-vX.Y.Z-linux-x86_64.tar.gz` |
| Linux arm64 (static) | `yourmeow-vX.Y.Z-linux-aarch64.tar.gz` |
| Linux x86_64 (AppImage) | `yourmeow-vX.Y.Z-linux-x86_64.AppImage` |
| Linux arm64 (AppImage) | `yourmeow-vX.Y.Z-linux-aarch64.AppImage` |
| Linux x86_64 desktop shell (AppImage) | `yourmeow-gui-vX.Y.Z-linux-x86_64.AppImage` |
| Windows x86_64 | `yourmeow-vX.Y.Z-windows-x86_64.zip` |

macOS has no prebuilt archive yet; [build it from source](#build-from-source) with
`cargo build --locked --release`. the AppImages need no install: make them executable and run
them, and they unpack themselves into a temporary folder.

each archive contains `yourmeow`, a `meow` compatibility alias on unix, `LICENSE` and this readme.
`SHA256SUMS` covers every asset.

## install

Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/vasiliykoder/yourmeow/main/install.sh | sh
```

the installer puts `yourmeow` and the `meow` alias into `~/.local/bin`. use
`PREFIX=/usr/local sh install.sh` for a system-wide install, or pass a tag to pin a version:

```sh
curl -fsSL https://raw.githubusercontent.com/vasiliykoder/yourmeow/main/install.sh | sh -s -- v3.1.0
```

manual install:

```sh
tar -xzf yourmeow-v3.1.0-linux-x86_64.tar.gz
install -m 0755 yourmeow-v3.1.0-linux-x86_64/yourmeow ~/.local/bin/yourmeow
```

Windows: unpack the zip and put `yourmeow.exe` somewhere on `PATH`. the zip also contains
`meow.exe` for scripts that still call the upstream name.

the Linux AppImages are self-contained; the desktop shell ships the same editor as `gui/`:

```sh
chmod +x yourmeow-v3.1.0-linux-x86_64.AppImage
./yourmeow-v3.1.0-linux-x86_64.AppImage --version
./yourmeow-gui-v3.1.0-linux-x86_64.AppImage        # open the editor
```

once installed, `yourmeow update` replaces the running binary with the latest release after
checking it against `SHA256SUMS`:

```sh
yourmeow update --check                         # only report
yourmeow update                                 # install the latest release
yourmeow update --version v3.1.0 --to /tmp/yourmeow   # pin a tag, write elsewhere
```

## use

```sh
yourmeow init                           # meow.toml for the c sources in src/
yourmeow doctor                         # toolchain, sdks and host tools it found
yourmeow plan app-fat                   # commands and what is stale, runs nothing
yourmeow build app-fat -j 8             # build and lipo
yourmeow build app --slice arm64        # one slice of a target
yourmeow build                          # the names of `default` in meow.toml
yourmeow test                           # host tests
yourmeow why app-fat                    # why each stale step is stale
yourmeow update --check                 # is there a newer release?
yourmeow about                          # version, credits and links
```

config files are still called `meow.toml` and the environment variables are still `MEOW_*`, so
projects and scripts written for meow work unchanged. `yourmeow` and the `meow` alias are the same
binary.

## desktop tools

the desktop shell carries ten tools on top of the editor. the palette and search also work while a
terminal has the keyboard.

| tool | shortcut | what it shows |
| --- | --- | --- |
| command palette | `ctrl+k` | every action and every open file, filtered as you type |
| global search | `ctrl+shift+f` | text and file names across the whole project, with a jump to the line |
| build theater | `ctrl+shift+b` | every step of the last build on one clock, with the critical path |
| dependency graph | `ctrl+shift+g` | what waits for what, in columns by depth, with pan and zoom |
| smart diagnostics | | a plain-language next step under each error and warning |
| theme studio | `ctrl+alt+t` | accent, design, corners and backdrop, live, saved as a theme file |
| size map | `ctrl+alt+u` | a treemap of a deb, an ipa or an `.app`, down to the files inside |
| release center | `ctrl+alt+r` | the built packages, their hashes, the notes and one `gh release create` |
| device lab | `ctrl+alt+d` | the guests brighton can boot and install of the newest package |
| build notifications | | a desktop notification and an optional sound when a build ends |

the desktop build notification is on in the settings, the sound is off. packaging runs the
command line tool beside the window, so a release archive or AppImage builds and verifies packages
without a second install.

## slices

- armv6: iOS 2.0 to 4.2.1, needs an SDK up to 5.1
- armv7: iOS 3.0 to 10.3.3
- arm64: iOS 7.0 and later
- arm64e: iOS 12.0 and later

a slice defines a compiler and flags in `meow.toml`; each target selects its slices. run
`yourmeow ios` to list releases by architecture.

## hosts

Linux, macOS, Android (Termux) and Windows. the prebuilt archives cover Linux x86_64/arm64 and
Windows x86_64; macOS and Termux users build from source with `cargo build --locked --release`.

## documentation

- [config](docs/config.md): `meow.toml`, variables, include, default
- [hosts](docs/hosts.md): build commands and platform differences
- [toolchain](docs/toolchain.md): slices, toolchain and SDK lookup, iOS versions, armv6
- [targets](docs/targets.md): sources, link kinds, fat outputs, link inputs
- [projects](docs/projects.md): `[project]`, `[package]`, `[product.*]`
- [packages](docs/packages.md): deb, ipa, package checks, versions, install
- [verify](docs/verify.md): strip, signing, release checks on a binary
- [setup](docs/setup.md): toolchain, headers, SDKs, rust, go and swift
- [sdk](docs/sdk.md): iOS SDKs 2.0 to 16.5 from a pinned manifest
- [commands](docs/commands.md): every command and option

## what this fork adds

- GitHub Actions builds Linux x86_64, Linux arm64 and Windows x86_64 binaries on every `v*` tag
  and attaches them to the release.
- self-contained Linux AppImages for the command line tool (x86_64 and arm64) and for the desktop
  shell (x86_64), so nothing needs to be installed.
- `yourmeow update` downloads the latest release, checks it against `SHA256SUMS` and swaps the
  running binary, with `--check`, `--version` and `--to` for the other cases.
- `SHA256SUMS` and a checksum-verifying [`install.sh`](install.sh).
- the `sdk` manifest now covers iOS 10.0 through 10.3 (10.0–10.2 are the unpatched Apple SDKs;
  10.3 stays the patched `theos/sdks` build).
- a `yourmeow` command name, with a `meow` alias in every unix archive and in the Windows zip.
- the desktop shell is branded `yourmeow`: window title, welcome screen, status bar and an About
  dialog with the fork maintainer, the upstream project and the exact credits.
- the shell opens in **yourmeow Studio**, its own look: ink surfaces, an ember accent that matches
  the paw, a soft glow behind the welcome screen and crisper cards. it is not the upstream theme.
- the whole look is a setting. in **Appearance** pick the studio, Material You or Xcode preset, then
  adjust the corner shape, the backdrop (solid, glow or grid), any accent color, dark/light mode,
  density, interface font and interface scale. the studio is only the starting point.
- `yourmeow about` prints the version, the fork maintainer and the upstream links.
- CI runs `cargo test --locked`, a release build and the desktop shell build on every push to
  `main` and every pull request.

the build engine itself is unchanged from upstream commit `28aead9` (`3.0.0-stable`); this fork
renames the command-line artifact, adds its own desktop look and packaging. upstream
documentation in [`docs/`](docs/) still uses the `meow` command name and applies as written.

## build from source

```sh
git clone https://github.com/vasiliykoder/yourmeow
cd yourmeow
cargo build --locked --release
cargo test --locked
./target/release/yourmeow --version
```

the graphical shell is a separate crate in [`gui/`](gui/README.md). it links the meow library and has
its own lockfile. build with a plain `PATH`: the theos toolchain shadows the host assembler and
breaks cargo linking.

## credits

- [meow](https://github.com/sqmrak/meow) by [sqmrak](https://github.com/sqmrak): the build engine,
  the desktop shell and most of the code this fork starts from.
- [vasiliykoder](https://github.com/vasiliykoder): the fork, its `yourmeow` branding, packaging,
  release workflows and the prebuilt binaries.
- the interface uses Google Material Icons (Apache 2.0) and the Rubik font (SIL Open Font License
  1.1); the About dialog repeats these credits.

## license and attribution

yourmeow is a fork of meow by sqmrak:

```
built with meow by sqmrak, https://github.com/sqmrak/meow
```

meow is free software under the **GNU GPL version 3** with one additional term: a project that is
built with meow names meow, its author and its repository in its readme. this fork keeps the license,
the copyright notices and that term; see [`LICENSE`](LICENSE) for the full text and the exact rules.
if you build a project with yourmeow, include the line above in that project's readme.

changes made in this fork are listed in [`CHANGELOG.md`](CHANGELOG.md).
