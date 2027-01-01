#!/bin/bash
# build-installers.sh: builds the installers for Linux, Windows (64-bit, and 32-bit for old PCs) and macOS, from Linux, into installers/. Nothing of the game enters them.
# Needs Zig and ffmpeg (see cross-build.sh), the packed ffmpeg builds (see tools/ffmpeg/README.md) and, if wanted, Microsoft's DirectX setup in tools/microsoft/ (see its README.md).
cd "$(dirname "$(readlink -f "$0")")/.." || exit 1; E=installers; T="${CARGO_TARGET_DIR:-$PWD/target}"; mkdir -p $E || exit 1; v="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
note() { cat "tools/notes/$1.txt" src/photos/credits.txt | if [[ $1 = windows* ]]; then sed "s/$/\r/"; else cat; fi > "$E/README_$1.txt"; }; film() { [ -f "tools/ffmpeg/$1.jak" ] && printf "%s\n" "ffmpeg=tools/ffmpeg/$1.jak" ffmpeg-licence=tools/ffmpeg/LICENSE.txt; }
tools/linux-installer.sh && mv install_jakx_linux $E/ && note linux || exit 1
own=(); for f in tools/microsoft/*.[eE][xX][eE]; do [ -f "$f" ] && own+=("$(basename "$f")=$f"); done; [ ${#own[@]} = 0 ] || python3 -I tools/cross/signed.py tools/microsoft/*.[eE][xX][eE] || exit 1 # signed by Microsoft, or nothing is done
mapfile -t with < <(film windows); tools/cross-build.sh windows && python3 tools/cross/join.py "$T/cross/windows/x86_64-pc-windows-gnullvm/release/ps2rt.exe" $E/install_jakx_win_vulkan.exe "${with[@]}" && note windows-64 || exit 1
tools/cross-build.sh old && python3 tools/cross/join.py "$T/cross/old/i686-pc-windows-gnullvm/release/ps2rt.exe" $E/install_jakx_win_dx9.exe "${own[@]}" && note windows-32 || exit 1
# macOS: what the installer carries is a file of its own in the application (Contents/Resources/parts), as nothing may follow a program there.
mapfile -t with < <(film mac); tools/cross-build.sh mac && python3 tools/cross/join.py /dev/null "$T/cross/mac/parts" "${with[@]}" && python3 tools/cross/bundle.py "$T/cross/mac/x86_64-apple-darwin/release/ps2rt" src/installer/art/logo.png "$v" $E/install_jakx_mac.zip "$T/cross/mac/parts" && note mac && ls -l $E
