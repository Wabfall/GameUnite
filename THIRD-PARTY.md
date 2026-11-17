# Third-party software

GameUnite includes no emulator: it downloads them from their authors when the user asks for it. Their licenses are shown in Settings › Emulators.

The license texts of every library built into GameUnite (Rust crates, the interface's npm packages, rcheevos, SDL 3, fonts) are in [`src-tauri/resources/THIRD-PARTY-LICENSES.txt`](src-tauri/resources/THIRD-PARTY-LICENSES.txt), which the installers carry next to the executable. `scripts/third-party-licenses.mjs` writes it (`npm run licenses`; `npm run tauri build` runs it too). Notable components: SDL 3 (zlib), rcheevos (MIT, compiled into GameUnite), chd (BSD-3-Clause).

## ES-DE system definitions and find rules

`catalog/systems.json` (the launch commands, labels and extensions) and
`catalog/find_rules/{windows,macos,linux,android}.xml` are derived from ES-DE 3.5.0's system
definitions for Windows, macOS, Linux and Android.

Copyright (c) 2024-2026 Northwestern Software AB
Copyright (c) 2020-2024 Leon Styhre
Copyright (c) 2014 Alec Lofquist

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.

## Barlow Condensed (Néon example theme)

`themes/neon/BarlowCondensed-ExtraBoldItalic.ttf` is the Barlow Condensed ExtraBold Italic font,
Copyright 2017 The Barlow Project Authors (https://github.com/jpt/barlow), under the SIL Open Font
License 1.1. The license text is next to the font: `themes/neon/OFL.txt`.
