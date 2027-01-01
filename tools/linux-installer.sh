#!/bin/bash
# linux-installer.sh: builds the program and makes it the installer for Linux, one single file: install_jakx_linux. It holds neither the game nor DLSS; it does hold ffmpeg, if tools/ffmpeg/linux.jak is there (see tools/ffmpeg/README.md).
cd "$(dirname "$(readlink -f "$0")")/.." || exit 1; o=install_jakx_linux; T="${CARGO_TARGET_DIR:-$PWD/target}"; n="$T/$o"
. tools/cross/clean.sh build; more=(); [ -f tools/ffmpeg/linux.jak ] && more=(ffmpeg=tools/ffmpeg/linux.jak ffmpeg-licence=tools/ffmpeg/LICENSE.txt) || echo "no tools/ffmpeg/linux.jak: this installer will use the ffmpeg of the computer"
cargo build --release "${clean[@]}" && strip -o "$n" "$T/release/ps2rt" && python3 tools/cross/clean.py "$n" && python3 tools/cross/join.py "$n" $o "${more[@]}" && rm "$n" && ls -l $o
