# FFmpeg in the installers
FFmpeg makes the movies in high definition. `linux.jak`, `windows.jak` and `mac.jak` hold it, packed (see `src/installer/ffmpeg.rs`); `tools/build-installers.sh` puts them in the installers for Linux, Windows 10/11 and macOS. They are too large for this repository: make them as follows. Without them the installers are still built, and use the ffmpeg of the computer. The installer for old Windows does not need it: it keeps the original movies.

1. Download these three archives:

| System | Version | From | SHA-256 |
|---|---|---|---|
| Linux | `n9.1-70-g8012bd6348`, `linux64-gpl-9.1` | <https://github.com/FFmpeg-Builds/FFmpeg-Builds>, release `autobuild-2026-12-31-12-43` | `ccf33a202987e869a76ae369baf12e5d98d4f585086f460f8980ce51e51e9943` |
| Windows | `n9.1-70-g8012bd6348`, `win64-gpl-9.1` | same release | `ba936c68e91db64e31774f1f01d91d205dbeb9f9832efd32d587ff6d71af009c` |
| macOS (Intel, and Apple chips through Rosetta) | `n9.1`, `ffmpeg-9.1.zip` | <https://evermeet.cx/ffmpeg/> | `9962f7b3c01af9ac89673c91df9ef998343a280ac0857c295e2d2a301820598a` |

2. Pack them (`-` instead of an archive leaves that one alone). An archive with another checksum is refused.

```bash
python3 -I tools/ffmpeg/prepare.py linux64.tar.xz win64.zip ffmpeg-9.1.zip
```

To move to another version, change the checksums in `prepare.py`, `VERSION` in `src/installer/ffmpeg.rs`, and the texts of `tools/notes`.

FFmpeg is free software under the GNU GPL, version 3 ([LICENSE.txt](LICENSE.txt)). Whoever passes on an installer must leave this licence in it and say where the source code is: <https://github.com/FFmpeg/FFmpeg>, commit `8012bd6348` (tag `n9.1` for macOS). The texts of `tools/notes` do so.
