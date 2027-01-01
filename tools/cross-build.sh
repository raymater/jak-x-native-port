#!/bin/bash
# cross-build.sh windows|old|mac [build …]: builds the program for another system, from Linux. "old": the 32-bit program (SSE3, Direct3D 9) for Windows 2000 to 7, or for a modest PC.
# Needs Zig (https://ziglang.org), which brings the linker and the libraries of these systems: in the PATH, or ZIG=/path/to/zig; and the sources of Rust's
# library (rustup component add rust-src), which is rebuilt. Output: target/cross/<system>/…/release/ps2rt(.exe).
P="$(dirname "$(readlink -f "$0")")/.."; cd "$P" || exit 1; export ZIG="${ZIG:-$(command -v zig)}"; [ -x "$ZIG" ] || { echo "zig not found: ZIG=/path/to/zig $0 $*"; exit 1; }
T="${CARGO_TARGET_DIR:-$PWD/target}/cross"; export CROSS="$T/lib" ZIG_GLOBAL_CACHE_DIR="$T/zig" ZIG_LOCAL_CACHE_DIR="$T/zig" RUSTC_BOOTSTRAP=1 PATH="$PWD/tools/cross:$PATH"; mkdir -p "$CROSS"; V="$(rustc --print sysroot)/lib/rustlib/src/rust/library/vendor"
case "$1" in
windows) "$ZIG" dlltool -m i386:x86-64 -d tools/cross/synch.def -l "$CROSS/libsynchronization.a"; export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER="$PWD/tools/cross/link-windows"; to=x86_64-pc-windows-gnullvm; more=(--config profile.release.strip=true);;
old) export OLD="$CROSS/old-libs" CARGO_TARGET_I686_PC_WINDOWS_GNULLVM_LINKER="$PWD/tools/cross/link-old"; [ -f "$OLD/libws2_32.a" ] || python3 tools/cross/old_libs.py "$ZIG" "$OLD" || exit 1; to=i686-pc-windows-gnullvm; more=(--config profile.release.strip=true);;
mac) mkdir -p "$T/sdk/usr/lib"; export CARGO_TARGET_X86_64_APPLE_DARWIN_LINKER="$PWD/tools/cross/link-mac" SDKROOT="$T/sdk" MACOSX_DEPLOYMENT_TARGET=13.0; to=x86_64-apple-darwin; more=();;
*) echo "cross-build.sh windows|old|mac"; exit 1;; esac
case $1 in mac) . tools/cross/clean.sh target.x86_64-apple-darwin;; old) . tools/cross/clean.sh build; clean[1]="${clean[1]/rustflags=[/rustflags=[\"-Ctarget-cpu=prescott\",}";; *) . tools/cross/clean.sh build;; esac
cargo "${2:-build}" --release --offline --target-dir "$T/$1" --config 'source.crates-io.replace-with="own"' --config "source.own.directory=\"$V\"" "${more[@]}" "${clean[@]}" -Z build-std=std,panic_unwind --target "$to" "${@:3}" && [ "${2:-build}" = build ] && python3 tools/cross/clean.py "$T/$1/$to/release/ps2rt"$([ "$1" = mac ] || echo .exe) && { [ "$1" != old ] || python3 tools/cross/old_check.py "$T/old/$to/release/ps2rt.exe" "$OLD"; }
