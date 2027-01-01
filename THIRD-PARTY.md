# What belongs to others

The [MIT licence](LICENSE) covers the code written for this port, and nothing else. What follows stays under the rights of its owners.

## The game, its images and its names
- *Jak X: Combat Racing* belongs to Sony Interactive Entertainment. No file of the disc is in this repository.
- These few files show its images or names and are **not** under the MIT licence: the logo and the artworks shown by the installer (`src/installer/art/`), the start-up sequence of the PlayStation 2 (`src/logo/`), the small animation of a car in the installer, and the screenshots of `docs/`. They belong to Sony Interactive Entertainment and, where another character or brand appears, to its own owner.
- "PlayStation", "PS2", "DualShock", "DualSense" and "Jak X" are trademarks of Sony Interactive Entertainment Inc.; "Xbox" of Microsoft; "Nintendo Switch" of Nintendo; "Steam Deck" of Valve; "ROG Ally" of ASUS; "Legion Go" of Lenovo.

If you own rights to something here and want it removed, open an issue: it will be taken away.

## Photographs of the gamepads
From Wikimedia Commons, each under its own licence (public domain, CC0, CC BY-SA 2.0, 3.0 or 4.0). Authors, titles and changes made: [`src/photos/credits.txt`](src/photos/credits.txt). The edited photographs under a Creative Commons licence stay under that same licence, as do the pictures of `docs/` that show them.

## FFmpeg
The installers for Linux, Windows 10/11 and macOS contain an unmodified build of FFmpeg 9.1, free software under the GNU General Public License, version 3 ([text](tools/ffmpeg/LICENSE.txt)). It is a separate program, started by the installer.
- Linux and Windows: `n9.1-70-g8012bd6348`, from <https://github.com/FFmpeg-Builds/FFmpeg-Builds>
- macOS: `n9.1`, from <https://evermeet.cx/ffmpeg/>
- Source code: <https://github.com/FFmpeg/FFmpeg>, commit `8012bd6348` (tag `n9.1` for macOS)

## Microsoft DirectX
The installer for old Windows contains Microsoft's own DirectX 9.0c setup (February 2010), unmodified and signed by Microsoft. It belongs to Microsoft, whose terms are shown and accepted before it runs. It is not in this repository.

## NVIDIA DLSS and Intel XeSS
Their libraries belong to NVIDIA and Intel. They are neither in this repository nor in the installers.

## AMD FidelityFX
The shapes of the filters of FidelityFX Super Resolution 1.0 and of Contrast Adaptive Sharpening were published by AMD under the MIT licence:

> Copyright (c) 2021 Advanced Micro Devices, Inc. All rights reserved.
>
> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions: The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Letters of the menus
`src/video/font.bin` is drawn from DejaVu Sans Bold.

```text
Copyright (c) 2003 by Bitstream, Inc. All Rights Reserved.
Bitstream Vera is a trademark of Bitstream, Inc.
DejaVu changes are in public domain.

Permission is hereby granted, free of charge, to any person obtaining a copy
of the fonts accompanying this license ("Fonts") and associated
documentation files (the "Font Software"), to reproduce and distribute the
Font Software, including without limitation the rights to use, copy, merge,
publish, distribute, and/or sell copies of the Font Software, and to permit
persons to whom the Font Software is furnished to do so, subject to the
following conditions:

The above copyright and trademark notices and this permission notice shall
be included in all copies of one or more of the Font Software typefaces.

The Font Software may be modified, altered, or added to, and in particular
the designs of glyphs or characters in the Fonts may be modified and
additional glyphs or characters may be added to the Fonts, only if the fonts
are renamed to names not containing either the words "Bitstream" or the word
"Vera".

This License becomes null and void to the extent applicable to Fonts or Font
Software that has been modified and is distributed under the "Bitstream
Vera" names.

The Font Software may be sold as part of a larger software package but no
copy of one or more of the Font Software typefaces may be sold by itself.

THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF COPYRIGHT, PATENT,
TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL BITSTREAM OR THE GNOME
FOUNDATION BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, INCLUDING
ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL DAMAGES,
WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF
THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM OTHER DEALINGS IN THE
FONT SOFTWARE.

Except as contained in this notice, the names of Gnome, the Gnome
Foundation, and Bitstream Inc., shall not be used in advertising or
otherwise to promote the sale, use or other dealings in this Font Software
without prior written authorization from the Gnome Foundation or Bitstream
Inc., respectively. For further information, contact: fonts at gnome dot
org.
```
