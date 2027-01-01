<div align="center">

<img src="src/installer/art/logo.png" alt="Jak X" width="360">

# Jak X: Combat Racing, native port

**The 2005 PlayStation 2 racer, running on today's PCs from your own disc: up to 4K, 120 pictures per second, 16:9 to 21:9.**

Linux · Windows 10/11 · Windows 2000 to 7 · macOS

[**Download the installers**](../../releases/latest) · [What it brings](#what-the-port-brings) · [Before and after](#before-and-after) · [NVIDIA, AMD, Intel](#what-your-graphics-card-adds) · [Drives](#made-for-your-drive) · [Requirements](#minimum-requirements) · [Build it](#building-from-source)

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

![The same instant of a race in Kras City, as on the console and with the port](docs/comparison.jpg)
*Kras City, the same instant of the same race. [More comparisons below](#before-and-after).*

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

### Before and after
On the left, the rendering of the PlayStation 2; on the right, the port in 2560x1440 with its improvements on. Each pair shows the same moment of the same race, and the same part of the picture.

#### Draw distance
**Spargus City**: the tower gets its horns back. At that distance, the console shows a simplified building; the port keeps the detailed one.
![The heights of Spargus City, before and after](docs/compare-distance-spargus.jpg)

**Forbidden Jungle**: tall grass by the road, and the weapons waiting at the end of the track, seen in full from afar.
![The end of the track in the Forbidden Jungle, before and after](docs/compare-distance-jungle.jpg)

#### Light
**Kras City**: each lamp of the vault and its halo stand out, and the light falls on sharp beams.
![The vault of Kras City, before and after](docs/compare-light-vault.jpg)

**The temple of the Forbidden Jungle**: the flame of the torch has a shape again, and lights carved stone.
![The temple of the Forbidden Jungle, before and after](docs/compare-light-temple.jpg)

#### Aliasing
These two are enlarged about four times, to show the points of the picture.

**A barrier in Kras City**: the stair-steps become clean curves.
![A barrier in Kras City, before and after](docs/compare-aliasing-barrier.jpg)

**The beams of Icebound Citadel**: straight edges against the sky, and the grain of the wood.
![The beams of Icebound Citadel, before and after](docs/compare-aliasing-beams.jpg)

#### Colourful places
**Forbidden Jungle**: brighter greens, a clear sky, and cliffs that are no longer blurred by speed.
![The valley of the Forbidden Jungle, before and after](docs/compare-colours-jungle.jpg)

**Under the trees**: leaves, creepers and rock, each with its own detail.
![The foliage of the Forbidden Jungle, before and after](docs/compare-colours-canopy.jpg)

**Spargus City**: yellow bodywork, orange dust and pebbles under the wheels.
![The sand of Spargus City, before and after](docs/compare-colours-spargus.jpg)

**In the grass**: blades cut out cleanly, without the blur of speed.
![In the grass of the Forbidden Jungle, before and after](docs/compare-jungle.jpg)

#### Textures and interface
**Spargus City**: the stones of the wall, the steps and the ground get their detail back.
![The walls of Spargus City, before and after](docs/compare-spargus.jpg)

**Icebound Citadel**: the ground stays sharp into the distance.
![Icebound Citadel, before and after](docs/compare-icebound.jpg)

**Frozen Speedway**: the car and the ice, with a visible grain.
![Frozen Speedway, before and after](docs/compare-frozen.jpg)

**Mini-map, names and portraits**: drawn again at the size of the screen, with the same shapes.
![Mini-map, names and portraits, before and after](docs/compare-hud.jpg)

*The pictures on the left are not captures of a real console: the port made them with its improvements off, in 448 lines, with the original draw distances and speed blur, then they were enlarged as a television would.*

### What your graphics card adds
Everything above works on any card with Vulkan 1.3, whatever its maker, as far as its power, its driver and the screen allow: 120 pictures per second, finer textures, MSAA, FSR 1, HDR, variable refresh rate and movies decoded by the card. Each maker then brings something more:

| | NVIDIA GeForce | AMD Radeon | Intel Arc |
|---|---|---|---|
| **Picture rebuilt by AI** | **DLSS Super Resolution**: Quality, Balanced or Performance (RTX) | – | **XeSS Super Resolution** (Windows) |
| **Smoothing by AI, at full resolution** | **DLAA** (RTX) | – | **XeSS Native AA** (Windows) |
| **Upscaling without AI** | FSR 1 | **FSR 1** | FSR 1 |
| **Pictures added by the driver**, instead of the port's own | **Smooth Motion** (RTX 40 or later) | **Fluid Motion Frames (AFMF)** | – |
| **Direct access to the card's memory** | Resizable BAR | Smart Access Memory | Resizable BAR |
| **Variable refresh rate** | G-Sync, G-Sync Compatible | FreeSync | Adaptive-Sync |
| **Making the HD movies** | On the card (NVENC), in H.265 or H.264 | On the processor | On the processor |

- **NVIDIA**: DLSS and DLAA are fed with the real movement of every triangle, which the port already knows for its 120 pictures per second. Figures and text do not go through the network: they are drawn afterwards, at full resolution. The installer picks the DLSS version that suits your driver. If DLSS turns out to be too heavy for the card, the port goes back to normal drawing by itself.
- **AMD**: FSR 1 has four settings, Ultra Quality, Quality, Balanced and Performance. It follows the edges of the picture, then sharpens it. The same family of filters, FidelityFX, also serves to enlarge what is seen up close and to sharpen the final picture, on every card.
- **Intel**: XeSS takes the place of DLSS in the options and receives the same movement data. The installer offers to download it from Intel.
- On Linux, Smooth Motion and AFMF appear in *Options, Display, Smoothness* when their Vulkan layer is installed. On Windows, they are turned on in the maker's own program. The port's own added pictures remain the default: they start from the real positions, where the driver only sees the finished picture.

#### Resizable BAR (Smart Access Memory)
Normally, the processor only sees a small window of 256 MB on the memory of the graphics card. With Resizable BAR, which AMD calls Smart Access Memory, it reaches the whole of it.

**What it does in the game.** For every picture, the processor hands the card the triangles to draw and, when new ones appear, the textures. Without Resizable BAR, they are first put in the memory of the PC, from where the card fetches them. With it, they are written **straight into the card's memory**: one trip less, so less waiting for the card and less traffic between the two. It should help most when much changes at once, such as the start of a race, a crowded screen or 120 pictures per second. Do not expect a leap: the gain depends on the PC and should stay modest, and the picture is exactly the same. The game also runs perfectly well without it.

**Nothing to set in the game**: it notices Resizable BAR when it starts and uses it. The installer shows whether it is on, in *Your configuration*.

**How to turn it on.** It takes a graphics card that supports it (GeForce RTX 30, Radeon RX 6000, Intel Arc, or later), an up-to-date driver, and a motherboard that offers it. Restart the PC, tap the first key until the UEFI (BIOS) opens, press the second one for the full menus, change the two lines, then save with F10:

| Motherboard | Keys | Menu | Lines to change |
|---|---|---|---|
| **ASUS** | Del or F2, then F7 | Advanced > PCI Subsystem Settings | Above 4G Decoding = Enabled<br>Re-Size BAR Support = Auto |
| **Gigabyte** | Del, then F2 | Settings > IO Ports | Above 4G Decoding = Enabled<br>Re-Size BAR Support = Auto |
| **MSI** | Del, then F7 | Settings > Advanced > PCI Subsystem Settings | Above 4G memory = Enabled<br>Re-Size BAR Support = Enabled |
| **ASRock** | Del or F2, then F6 | Advanced > Chipset Configuration | Above 4G Decoding = Enabled<br>Clever Access Memory = Enabled |

Names vary a little from one model to another. If the lines are missing, the maker's latest UEFI may add them. Change nothing else there.

The version for old Windows (Direct3D 9) has none of the technologies of this section.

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

### Made for your drive
At every start, the game recognises the drive it is on and reads the disc image in the way that suits it, ahead of time and beside the game:

| Drive | How it is read | Why |
|---|---|---|
| **NVMe SSD** | 8 reads of 1 MB at the same time | Such a drive gives its full speed only when its queues are full |
| **SATA SSD** | 2 reads of 4 MB at the same time | One on the wire, the next one ready |
| **Hard disk** | One read at a time, by blocks of 4 MB, in the order of the disc; music or a movie that has begun is read to its end | The head moves as little as possible: its movements are what costs |
| **USB drive, SD card** | One read at a time, whose size follows the real speed of the drive; what the game loads is kept in memory, the rest is read in quiet moments | No long wait behind another read, and no need to go back to the drive in the middle of a race |

On every drive:
- **Tracks, cars and menus in memory**: everything the game loads in one go is in the first 407 MB of the disc, read while the game starts if there is enough free memory. What the game asks for always goes first.
- **Unpacking shared between the cores** of the processor.

On USB drives and SD cards:
- A read that drags on is asked again, and a drive that is unplugged then put back is found again.
- If the drive slows down, the original textures stay on screen a little longer instead of freezing the picture.
- Nothing is written to it while you play: saves, settings and caches are in your personal folder.

The installer takes the drive into account too: it shows the type and free space of each one, reserves the room in one piece, lets a USB drive or a card breathe when it slows down, tells you when a USB 3 drive is plugged into a USB 2 socket, and refuses FAT32, which cannot hold a file as large as the game.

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
