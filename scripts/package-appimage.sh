#!/bin/sh
# Build a portable AppImage for the command line tool or the desktop editor.
#
# usage: scripts/package-appimage.sh BINARY cli|gui TAG ARCH [CLI_BINARY]
#   BINARY      the executable to package
#   cli         yourmeow, terminal application
#   gui         yourmeow-gui, desktop application
#   TAG         release tag, for example v3.1.0
#   ARCH        x86_64 or aarch64
#   CLI_BINARY  with gui: include the command line tool for packaging and verify
#
# APPIMAGETOOL must point at an appimagetool AppImage. the result is written to
# dist/yourmeow[-gui]-TAG-linux-ARCH.AppImage.
set -eu

if [ "$#" -lt 4 ] || [ "$#" -gt 5 ]; then
    echo "usage: $0 BINARY cli|gui TAG ARCH [CLI_BINARY]" >&2
    exit 2
fi

bin=$1
kind=$2
tag=$3
arch=$4
side=${5:-}
tool=${APPIMAGETOOL:?set APPIMAGETOOL to an appimagetool AppImage}

case "$kind" in
    cli) name="yourmeow" ;;
    gui) name="yourmeow-gui" ;;
    *)
        echo "package-appimage: kind must be cli or gui" >&2
        exit 2
        ;;
esac

appdir="dist/${name}-${tag}-linux-${arch}.AppDir"
out="dist/${name}-${tag}-linux-${arch}.AppImage"
rm -rf "$appdir" "$out"
mkdir -p "$appdir/usr/bin" "$appdir/usr/share/icons/hicolor/256x256/apps"

cp "$bin" "$appdir/usr/bin/$name"
chmod 0755 "$appdir/usr/bin/$name"

# keep old scripts working: the command was called meow upstream
if [ "$kind" = cli ]; then
    ln -s "$name" "$appdir/usr/bin/meow"
else
    ln -s "$name" "$appdir/usr/bin/meow-gui"
    # the window runs its packaging and verify commands with this tool
    if [ -n "$side" ]; then
        cp "$side" "$appdir/usr/bin/yourmeow"
        chmod 0755 "$appdir/usr/bin/yourmeow"
        ln -s yourmeow "$appdir/usr/bin/meow"
    fi
fi

cp "gui/packaging/icons/meow-256.png" "$appdir/$name.png"
cp "gui/packaging/icons/meow-256.png" "$appdir/usr/share/icons/hicolor/256x256/apps/$name.png"

cat > "$appdir/AppRun" <<EOF
#!/bin/sh
HERE=\$(dirname "\$(readlink -f "\$0")")
exec "\$HERE/usr/bin/$name" "\$@"
EOF
chmod 0755 "$appdir/AppRun"

if [ "$kind" = cli ]; then
    terminal=true
    comment="parallel incremental build tool for legacy iOS projects"
else
    terminal=false
    comment="graphical shell for the parallel incremental iOS build tool"
fi

cat > "$appdir/$name.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=$name
GenericName=Build tool for legacy iOS projects
Comment=$comment
Exec=$name %f
Icon=$name
Terminal=$terminal
Categories=Development;IDE;
Keywords=ios;build;meow;yourmeow;
StartupWMClass=meow
EOF

chmod +x "$tool"
ARCH="$arch" APPIMAGE_EXTRACT_AND_RUN=1 "$tool" --no-appstream "$appdir" "$out"
echo "$out"
