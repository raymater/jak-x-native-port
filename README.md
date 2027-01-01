<div align="center">

<img src="src/installer/art/logo.png" alt="Jak X" width="360">

# Jak X: Combat Racing, native port

**The 2005 PlayStation 2 racer, running on today's PCs from your own disc: up to 4K, 120 pictures per second, 16:9 to 21:9.**

Linux · Windows 10/11 · Windows 2000 to 7 · macOS

[**Download the installers**](../../releases/latest) · [What it brings](#what-the-port-brings) · [Requirements](#minimum-requirements) · [Build it](#building-from-source)

</div>

![A race in the Forbidden Jungle](docs/forbidden-jungle.jpg)

> [!IMPORTANT]
> **The game is not here.** Neither this repository nor the installers contain it, and they do not say where to find it. You need your own original PlayStation 2 DVD, **European version (SCES-53286)**, or the disc image you made of it for your private use, where the law allows it. No console BIOS is needed.
>
> This is an unofficial port, neither approved nor supported by Sony or Naughty Dog.

## At a glance

- **The original game, untouched.** Physics, rules, opponents and lap times come from the code on your disc, which is only ever read.
- **A picture worthy of a modern screen**, without changing the art direction: the models and textures are those of your disc, only drawn finer. Two deliberate touches: dull colours are slightly livened up, and the blur the game added at high speed is removed.
- **Written from scratch in Rust**, without a single third-party crate.
- **An installer that does the work**, in seven languages, usable with a mouse, a keyboard or a gamepad.

![The same instant of the same race, at the resolution of the console and with the port](docs/comparison.jpg)
*The same instant of the same race. Left: the resolution of the console, 640x448. Right: the port, 2560x1440 with MSAA 8x.*

## What the port brings

### Picture
| | |
|---|---|
| **Resolution** | 720p to 4K, in 16:9, 16:10 or 21:9. A wider screen shows more of the track; nothing is stretched |
| **120 pictures per second** | Between two pictures of the game, the port draws one more: each triangle is matched with the previous picture and the scene is drawn again half-way. Purely visual: the game still computes 60 per second and knows nothing of it |
| **Upscaling** | NVIDIA DLSS and DLAA, Intel XeSS (Arc cards, Windows), Apple MetalFX, AMD FSR 1 everywhere |
| **Textures** | Enlarged 2 or 4 times on the graphics card, while the game loads, by a small neural network that learnt from the textures of this game only; colours are then brought back to the original ones |
| **Smoothing** | MSAA up to 8x, including the edges of foliage and fences, 16x anisotropic filtering, FXAA, CAS |
| **Light and shadow** | Colours computed in floating point (no more bands in the sky), softened car shadows, sharp reflections |
| **Draw distance** | Detailed models visible 8 times further, shadows and effects 4 times further |
| **Screen** | HDR 10-bit, variable refresh rate (G-Sync, FreeSync, Adaptive-Sync), V-Sync, pictures that are never torn |
| **Text and mini-map** | Turned into outlines when the game starts, then drawn at the size of your screen |
| **Movies** | Made again in high definition from your disc during the installation, in H.265 or H.264, and decoded by the graphics card |

![Night race in Kras City](docs/kras-city.jpg)

### Sound
- The original stereo mix, or **Dolby Digital 5.1** made from the surround mode of the game, for an amplifier.
- During a race, sound effects also come out of the speaker of the **DualSense** (USB cable) and of the **DualShock 4**.

### Gamepads
Plug it in: it is recognised, and the buttons shown in the game become its own. Every button can be changed, and so can the keyboard.

- **Xbox**: 360, Wireless, Elite, Elite Series 2
- **PlayStation**: Sixaxis, DualShock 3, DualShock 4, DualSense, DualSense Edge
- **Nintendo**: Switch Pro, Switch 2 Pro
- **Handhelds**: Steam Deck, ROG Ally X, Legion Go, GPD Win 4

![The controls page with a DualSense](docs/controls.jpg)

### Playing together
Split screen as on the console, local network, and **online from player to player**, without a server: 2 to 6 players, a code to share with your friends, UDP port 53286.

### At ease on every machine
- **Maximum** mode on a desktop PC, **Portable** mode on a laptop or a handheld: 60 pictures per second at most, resolution that follows the load, a fraction of the graphics memory.
- Everything is set from the Options menu of the game, while playing.

<div align="center"><img src="docs/display-options.jpg" alt="The Display page of the options" width="620"></div>

## Minimum requirements

![Minimum configuration for each system](docs/compatibility.svg)

| | Linux | Windows 10 / 11 | Windows 2000 to 7 | macOS |
|---|---|---|---|---|
| **Installer** | `install_jakx_linux` | `install_jakx_win_vulkan.exe` | `install_jakx_win_dx9.exe` | `install_jakx_mac.zip` |
| **System** | 64-bit, from 2022 or later (Ubuntu 22.04, Debian 12, Fedora 36, SteamOS 3…) | 64-bit | 2000 SP4, XP, Vista, 7, 32-bit or 64-bit | Apple chip: 15 to 27, with Rosetta 2. Intel: 13 or later |
| **Processor** | 4 cores with AVX2: Core i5-7600, Ryzen 5 2600 | 4 cores with AVX2: Core i5-7600, Ryzen 5 2600 | SSE3. A Pentium 4 or a Core 2 will most likely be slow | Apple M1, or Intel with 4 cores |
| **Memory** | 8 GB | 8 GB | 1 GB | 8 GB |
| **Graphics** | Vulkan 1.3: GTX 1060, RX 570 | Vulkan 1.3: GTX 1060, RX 570, Intel Arc | DirectX 9.0c, pixel shaders 2.0 | Metal 3 |
| **Drive** | 5 GB, 11 to 14 GB with HD movies | 5 GB, 11 to 14 GB with HD movies | 5 GB, NTFS | 5 GB, 12 GB with HD movies |

These figures are estimates, for 60 pictures per second in 720p with the graphics options at their lowest. The installer tries your PC and tells you whether it is suitable.

**What has really been tested**

| | |
|---|---|
| **Linux** | The reference: played and measured on a real PC (GeForce RTX 3070, Ryzen 7, KDE Wayland) |
| **Windows, both versions** | Run under Wine only, never yet on a real Windows |
| **macOS** | **Trial version**: never started on a real Mac |
| **Not yet tried on real equipment** | HDR screens, 5.1 amplifiers, handhelds, online play through real home routers, and most gamepads other than the Xbox One S and the DualSense |

Reports are welcome in the [issues](../../issues).

The old Windows version keeps the original textures and movies, from 640x480 to 1920x1080, and does without DLSS, HDR and 120 pictures per second.

## Installing

![Two pages of the installer: the language, and the place](docs/installer.jpg)

1. Download the installer for your system from the [latest release](../../releases/latest).
2. Start it.
   - **Linux**: allow it to run first (`chmod +x install_jakx_linux`).
   - **Windows**: the file is not signed; choose *More info*, then *Run anyway*.
   - **macOS**: the application is not signed; *System Settings, Privacy & Security, Open Anyway*.
3. Choose the language: English, French, German, Spanish and Italian with voices; Russian and Portuguese with English voices.
4. Insert your DVD, or choose your own disc image. The installer checks it, copies it, and makes the movies in high definition.

Good to know:
- FFmpeg is inside the installers that need it: nothing to download for the movies.
- **DLSS** is offered on a GeForce RTX only: the installer downloads the library from NVIDIA once you have accepted its licence. To add it later, start the installer again, or make a folder named `dlss` beside the game and put in it `libnvidia-ngx-dlss.so.*` (Linux) or `nvngx_dlss.dll` (Windows), from [NVIDIA's own repository](https://github.com/NVIDIA/DLSS).
- On Windows 2000, Service Pack 4 must already be there: Microsoft's file cannot be distributed here.

## How it works

![How the port works](docs/architecture.svg)

The program reads the game's own code from your disc and translates it, as it runs, into code for your processor. What the console's graphics chip was told to draw is drawn again by your graphics card, at the size of your screen. Each part has its own thread: main processor, vector units, drawing, sound, display, and a small team for the added pictures.

| Folder | Role |
|---|---|
| `src/ee`, `src/iop`, `src/core` | The console's two processors, its memory and its clock |
| `src/jit` | The recompiler, for x86-64 and for 32-bit x86 |
| `src/gs`, `src/video` | Graphics: decoding, Vulkan, Metal and Direct3D 9 drawing, shaders, textures, added pictures |
| `src/audio` | Mixing, stereo and Dolby Digital output |
| `src/game` | What the port knows of this game: widescreen, draw distance, menus, languages |
| `src/input`, `src/net` | Gamepads, keyboard; local and online play |
| `src/os` | What differs between Linux, Windows and macOS |
| `src/installer` | The installer, which is the same program as the game |

## Building from source

You need [Rust](https://rustup.rs) 1.88 or later and `glslangValidator` (package `glslang-tools` or `glslang`). Nothing else is downloaded: there are no dependencies.

```bash
cargo build --release
```

Start the installer, or the game directly from your own disc image:

```bash
target/release/ps2rt installer
```
```bash
target/release/ps2rt "/path/to/your/disc.iso"
```

### Building the installers
All four are built from Linux. You also need [Zig](https://ziglang.org), Python 3, `ffmpeg`, and the sources of the Rust library:

```bash
rustup component add rust-src
```
```bash
ZIG=/path/to/zig tools/build-installers.sh
```

They are written in `installers/`. Two things are to be fetched first, if you want them inside: [FFmpeg](tools/ffmpeg/README.md) and [DirectX 9.0c](tools/microsoft/README.md).

## Licence and credits

The code of this port is under the [MIT licence](LICENSE). That licence does **not** cover what belongs to others: see [THIRD-PARTY.md](THIRD-PARTY.md).

- *Jak X: Combat Racing* was developed by **Naughty Dog** and originally published by Sony Computer Entertainment Europe. "PlayStation", "PS2" and "Jak X" are trademarks of Sony Interactive Entertainment Inc.
- Gamepad photographs come from Wikimedia Commons: [authors and licences](src/photos/credits.txt).
- The installers contain an unmodified build of [FFmpeg](https://ffmpeg.org) 9.1, under the GNU GPL version 3.
- This port was made with the help of artificial intelligence.

**If you like the game, own it.** Downloading or sharing copies of it is piracy, and no help will be given for that here.
