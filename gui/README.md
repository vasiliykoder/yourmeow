# yourmeow

graphical shell for yourmeow, written in rust with egui. it links the `meow` library, so a build here runs the same planner, scheduler and object cache as the command line. the binary built here is named `meow`; the release packages it as `yourmeow-gui`.

this fork attaches a ready-to-run `yourmeow-gui-vX.Y.Z-linux-x86_64.AppImage` to every release, so the shell can be opened without a rust toolchain: `chmod +x` it and run it. the sections below describe building from source.

## build

```bash
cd gui
cargo build --locked --release
./target/release/meow [PROJECT [FILE[:LINE]]]
```

build with a plain PATH, the theos toolchain shadows the host assembler and breaks cargo linking. on linux the native file chooser uses the desktop portal. gui has its own workspace and `Cargo.lock`, so the command line tool does not pick up its dependencies. `cargo test --locked` in `gui/` runs the host tests, including layout and keyboard input without a display server.

on a musl linux host, run the same build from `gui/`. to cross-build for x86-64 from another host, use a linker with an x86-64 musl sysroot:

```bash
cd gui
rustup target add x86_64-unknown-linux-musl
CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=x86_64-linux-musl-gcc \
  cargo build --locked --release --target x86_64-unknown-linux-musl
```

cargo reads the musl linker setting from `gui/.cargo/config.toml` when run from `gui/`. the executable uses the host musl loader and `libgcc_s.so.1`, and loads the system window and opengl libraries at runtime. brighton still needs a separately built backend that can run on the host.

PROJECT is a folder or a meow manifest. when a folder has a `meow.toml` in it or in a
parent, meow opens that project. otherwise the folder opens with the file tree, editor
and terminals. build and clean are available for projects with a manifest. **Open Project…** (`ctrl+o`) opens the system folder picker. **Open Project Manifest…** selects a TOML file. **Open Files…** (`ctrl+shift+o`) opens one or more files in the active project. drop project folders or `meow.toml` files onto the window, or repeat `--project PATH` on the command line. the project menu switches or closes projects and `ctrl+shift+pagedown` cycles through them. each open project keeps its editors, unsaved changes, build, and terminals. closing a project or quitting with unsaved edits asks what to do with them.

## what it does

- project navigator with targets, fat outputs, steps, packages, release checks and the sources the plan compiles
- plan navigator: every step, fresh or stale, with the reason a stale one is stale
- issue navigator and gutter marks from compiler diagnostics, a click opens the file at the line
- build, stop and clean, the build log is the output of `meow build -v`. click build activity to open the log, or the issue navigator when the plan fails and the navigator fits. dirty files are saved before a build
- file tree of the whole project folder (lazy, .git hidden) next to the targets and the compiled sources. **Show in File Manager** is available for project folders, source files, open tabs and built packages
- viewer for pictures (png, jpeg, gif, webp, bmp, tiff), a player for video and audio through the ffmpeg, ffprobe and ffplay of the system (frames over a pipe, sound from ffplay, seek bar), a card with the system opener for binary files and when ffmpeg is missing
- editor with highlighting for toml, c family, swift, rust, go and shell, saves with the mode of the old file. the active tab stays visible and the tab list shows paths relative to the project
- inspector with the slices a target builds and the ios releases they run on
- command palette (`ctrl+k`) with every action and open file behind one fuzzy filter, and global search (`ctrl+shift+f`) across the text and names of the whole project. enter opens the line in the editor. both keep working while a terminal has the keyboard
- build theater (`ctrl+shift+b`): every step of the last build on one clock, the wall time and step time, built and reused counts, parallelism and the critical path
- dependency graph (`ctrl+shift+g`): targets, steps and packages in columns by depth, colored by the last build, with drag to pan, the wheel to zoom and a fit button
- smart diagnostics: every error and warning gets a plain-language next step below it and in the step inspector; the first error leads when a build has several
- theme studio (`ctrl+alt+t`): accent, design, mode, corners and backdrop with a live preview, a match-the-logo button and a theme file to save or load
- size map (`ctrl+alt+u`): a squarish treemap of a built deb, ipa or `.app`; a deb is unpacked through its data member, an ipa read from its zip directory, and the real sizes are shown
- release center (`ctrl+alt+r`): the packages, their sizes and hashes, the newest changelog section as notes, `SHA256SUMS`, and the `gh release create` that runs in the project folder
- device lab (`ctrl+alt+d`): the guests brighton can boot, the iPhone 4S target, and open brighton or install the newest package in one click
- a desktop notification when a build succeeds, fails or is stopped, with an optional system sound. the switches live in the build settings
- the Tools menu in the toolbar holds the palette, the search and the seven pages

default shortcuts: `ctrl+b` build, `ctrl+.` stop, `ctrl+s` save, `ctrl+w` close tab, `ctrl+0` navigator, `ctrl+alt+0` inspector, `ctrl+shift+y` bottom panel, `ctrl+shift+k` clean, `ctrl+,` settings, ``ctrl+` `` terminal, `ctrl+k` palette, `ctrl+shift+f`
global search, `ctrl+shift+b` build theater, `ctrl+shift+g` dependency graph, `ctrl+alt+t` theme
studio, `ctrl+alt+r` release center, `ctrl+alt+u` size map, `ctrl+alt+d` device lab. the command key
on macos. they can be changed in the settings.

## brighton

see [brighton](../docs/brighton.md) for guest setup, package installation and desktop builds.

## terminal

the bottom panel holds the build log and any number of terminals, each a real shell (`$SHELL`, `cmd.exe` on windows) on a pty, started in the project folder. `ctrl+\`` shows or hides it, the plus button opens another one. programs that draw their own screen, such as editors and coding agents, work: the emulator handles colors, the alternate screen, application cursor keys and bracketed paste. drag to select, `ctrl+shift+c` copies, `ctrl+v` pastes, the wheel scrolls 5000 lines of history. while a terminal has the keyboard the shortcuts of the window are off, so `ctrl+c` and `ctrl+w` reach the program. drag the top edge of the panel to resize it. a shell that exits leaves a bar with a restart button.

## settings

the gear at the bottom of the left rail, or `ctrl+,`, opens the settings. a search box filters them across the categories and every change takes effect and is saved at once.

- appearance: yourmeow Studio, Material You or Xcode, the corner shape (sharp, soft or round), the backdrop (solid, accent glow or grid), color theme (system, dark or light), any accent color, interface size and row density. reduce motion and switch off backdrop blur, the status bar or the path above the editor. the studio is the default: ink surfaces, an ember accent, a soft glow behind the welcome screen and crisper cards. choosing a preset moves the corners to that preset, then every part stays adjustable on its own. **Theme Studio** opens the same controls with a live preview and saves the result as a theme file
- fonts: code size and interface font (rubik or the egui default)
- text editing: line numbers, current line highlight, diagnostics at the end of a line, wrapping of long lines, what the tab key writes (a tab character or 2, 4 or 8 spaces), autosave after a delay, trimming trailing whitespace and ending the file with a newline when it is saved
- terminal: font size, lines of history, cursor shape
- build: save before building, parallel jobs (auto is one per processor), object cache, printing every command into the log, clearing the log before a build, showing the log when a build starts, showing the issues when a build fails, a desktop notification when a build ends and a sound with it
- environment: variables set for every build, plan and clean of the window and for terminals opened afterwards. `SHELL` there chooses the shell of new terminals
- key bindings: every shortcut of the window can be changed. click a shortcut and press the new keys, a shortcut needs the command key or a function key and one that another action uses is refused. only the changes are written, to `keys` next to `settings`
- general: interface language (english, russian, simplified chinese, or japanese), and whether to reopen the last project when none is given
- brighton: emulator checkout, Swift executable, guest storage, disk capacity, display scale (100% fits the device to the panel) and emulator terminal font size

environment variables are applied to the process of the window, so the meow library, the compilers it starts and every new terminal see them. a change waits until no build or plan is running and takes effect when the field loses focus, then the plan is read again. a variable that is taken out of the list gets its old value back. a row with no value is not applied. names that look like keys, tokens or passwords are shown as dots. use the folder button next to a variable to choose a file or directory as its value. the list is kept in `env` next to `settings`, readable by the owner only. terminals that are already open keep the variables they started with.

set the accent with the hue, saturation and brightness sliders, a preset or a hex value. interface size changes when you release its slider.

state lives in `$XDG_CONFIG_HOME/meow` (`~/.config/meow`, `%APPDATA%` on windows): `settings` holds the settings as `key=value` lines, `keys` the shortcuts that were changed, `env` the variables, `recent` the last projects. a value that is missing or damaged falls back to its default. `MEOW_GUI_SETTINGS`, `MEOW_GUI_KEYS`, `MEOW_GUI_ENV` and `MEOW_GUI_RECENT` move the files.

## known omissions

- a file changed on disk by another program is not noticed, the editor keeps its text
- the terminal does not pass the mouse to programs that ask for it, and has no tabs for splits
- the editor is egui's text edit with its own highlighter, no folding, no multiple cursors and no completion
- files above 4 MiB or not valid utf-8 are not opened
- the bundled CJK fallback fonts cover the interface translations and language picker. file contents and logs can contain glyphs outside those subsets

## screenshots

set `MEOW_GUI_SHOT=FILE.png` before launching meow to capture a frame and exit. the window
opens without focus and ignores keyboard and mouse input. this mode requires a display server.

set `MEOW_GUI_SHOT_STEPS` to a comma-separated list. use `compact` for a 760 × 480 window,
`build` to build before capture, `plan` or `issues` to select a navigator, `terminal` for
a sample terminal session, and `markdown` to preview the active Markdown file. `welcome`
captures the welcome screen and `about` opens the About dialog. tool pages use `palette`, `search`,
`theater`, `graph`, `studio`, `sizemap`, `release` or `devicelab`; the pages that need a package
(`theater`, `sizemap`, `release`, `devicelab`) build the project first when it has a manifest. settings pages use `settings`, `settings-general`, `settings-editor`,
`settings-fonts`, `settings-keys`, `settings-terminal`, `settings-build`, `settings-env` or
`settings-brighton`.

## third party

- meow sans sc and jp are subsets of noto sans cjk regular, sil open font license 1.1. see `assets/LICENSE-meow-sans`. after changing translations, regenerate both with `python3 packaging/subset-ui-fonts.py /path/to/NotoSansCJK-Regular.ttc` from `gui/` with fonttools installed
- rubik regular, sil open font license 1.1: `assets/Rubik-Regular.ttf`, license in `assets/LICENSE-rubik`. the file is the variable font of the rubik repository instanced at weight 400 with fonttools
- google material icons (outlined), apache 2.0: `assets/MaterialIconsOutlined-Regular.otf`, license in `assets/LICENSE-material-icons`
- the logos in `assets/lang-*.png` belong to the projects they show (objective-c, c, swift, go), they are scaled to 64 px with the background removed
- the brighton icon in `assets/brighton.png` is rendered from the android adaptive launcher background and foreground, clipped to a rounded square
