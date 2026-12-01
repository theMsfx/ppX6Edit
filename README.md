<div align="center">

# ppX6Edit

### Design it. Print it.

**A fast, friendly WYSIWYG label and graphics editor with built-in Bluetooth printing for the Mafiti Portable Printer X6.**

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Version](https://img.shields.io/badge/version-0.1.0-blue.svg)](CHANGELOG.md)
[![Built with Rust](https://img.shields.io/badge/built%20with-Rust-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-Windows-lightgrey.svg)](#requirements)
[![Buy Me A Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-ffdd00?logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/themsfx)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-FF5E5B?logo=ko-fi&logoColor=white)](https://ko-fi.com/themsfx)

<img src="docs/screenshot.png" alt="ppX6Edit showing a label with a heading, a QR code and text" width="860">

</div>

---

## What is this?

The Mafiti Portable Printer X6 is a tiny Bluetooth thermal printer. ppX6Edit lets you lay out what you want on
the paper, see **exactly** what will come out, and send it to the printer with one click. No phone app, no
cloud account, no driver, no Python: one native program.

- Place **text, shapes, lines, images and QR codes** on a page that maps 1:1 to the printer's 384-dot paper width.
- Check the dithered black-and-white **print preview** before spending any paper.
- **Print over Bluetooth** straight from the app, with progress, copies and paper feed control.

## Features

| Area | What you get |
| --- | --- |
| **Objects** | Text, rectangles (rounded), ellipses, lines, images, QR codes |
| **Text** | Font family, bold, italic, size, colour, left/center/right and top/middle/bottom alignment |
| **Arranging** | Multi-select (click, Shift/Ctrl+click, selection box), group move and **group resize**, align objects, bring to front / send to back, duplicate, rotate in 90 degree steps |
| **Precision** | Grid, snap-to-grid and **smart guides** that snap to other objects and the page (hold `Alt` to bypass) |
| **Workflow** | Undo / redo, copy / cut / paste (also **between projects**), save / open (JSON), unsaved-changes protection |
| **Printing** | Exact preview, darkness 1-10, copies, feed after print, **"Feed N dots now"**, trim blank paper, dithering, progress and result feedback |
| **Paper-friendly** | Page presets (384 x 200 / 300 / 400), **Fit height to content**, automatic trimming of blank paper |
| **Nice to have** | Dark UI, zoom and pan, context menu, keyboard shortcuts (`F1`) |

## Requirements

- **Windows 10 / 11** with Bluetooth LE (this is what ppX6Edit is developed and tested on).
- A **Mafiti Portable Printer X6** (the BLE "cat printer" protocol). Other models that speak the same protocol may
  work, but only the X6 has been tested.

> The code is built on cross-platform libraries ([egui](https://github.com/emilk/egui) and
> [btleplug](https://github.com/deviceplug/btleplug)), so Linux and macOS builds may be possible, but they are
> **untested**. Bold/italic font families are currently discovered in the Windows font folder; on other systems the
> built-in font is used.

## Download

Grab the latest ready-to-run Windows build from the
**[Releases page](https://github.com/theMsfx/ppX6Edit/releases/latest)**:

1. Download `ppX6Edit-v<version>-windows-x64.zip` and unzip it anywhere.
2. Start `ppX6Edit.exe`. There is nothing to install.

The program is not code-signed, so Windows SmartScreen may show a warning the first time: click
**More info > Run anyway**. Prefer to check it yourself? Every release lists a SHA-256 checksum, and you can
always [build it from source](#building-from-source).

## Building from source

### 1. Install the tools

1. **Rust** (stable): install with [rustup](https://rustup.rs/).
2. **Windows only:** the *Visual Studio Build Tools* with the **"Desktop development with C++"** workload
   (rustup will point you to it if it is missing).
3. **Git**, to clone the repository.

### 2. Clone and build

```powershell
git clone https://github.com/theMsfx/ppX6Edit.git
cd ppX6Edit
cargo build --release
```

The optimized executable is created at:

```
target\release\ppX6Edit.exe
```

It is a single self-contained file: copy it anywhere you like.

### 3. Run

```powershell
cargo run --release
# or just start target\release\ppX6Edit.exe
```

A debug build (`cargo build`) is faster to compile but noticeably slower at runtime, especially for the print
preview, so use `--release` for everyday work.

<details>
<summary>Linux / macOS notes (untested)</summary>

- Linux needs the usual windowing libraries (X11 or Wayland) for `eframe`, plus BlueZ headers for `btleplug`:
  `sudo apt install libdbus-1-dev pkg-config` (Debian/Ubuntu names).
- macOS asks for Bluetooth permission the first time you print.
- Please open an issue with your findings if you try it.

</details>

## Quick start

1. Start ppX6Edit. You get an empty **384 x 300 px** page (the printer is 384 dots wide, so 1 px = 1 dot).
2. Pick a tool on the left (or press its key) and **click or drag** on the page:
   `T` text, `R` rectangle, `E` ellipse, `L` line, `Q` QR code. Use the picture button (`I`) to insert an image.
3. Select an object to edit it in the **inspector** on the right: position, size, text, font, colours, alignment.
4. Press **`Ctrl+P`** to open the print dialog and check the preview.
5. Switch the printer on and click **Print**.

Want something to play with? Open **`examples/demo-label.json`** (a simple label) or **`examples/support-label.json`** (two QR codes with captions) with `Ctrl+O`.

### Printing

1. **Switch the printer on** and keep it close. Close any phone app that might be holding its Bluetooth connection.
2. Open **File > Print...** (`Ctrl+P`).
3. Adjust the options:

| Option | Meaning |
| --- | --- |
| **Darkness** | 1 (light) to 10 (darkest). 4-6 is a good start; QR codes and photos often like 5-8 |
| **Copies** | How many times to print the page |
| **Feed after print** | Paper advanced after each copy (in dots, 8 dots = 1 mm). Use it so the label clears the tear bar |
| **Dither gray tones** | Simulates grays with dots. Turn it off for crisp line art |
| **Trim blank paper** | Cuts empty space below your last object so no paper is wasted |
| **Printer > Bluetooth address** | Leave empty to auto-detect a printer named `X6`, or enter an address to pick a specific one |

4. Click **Print**. A progress bar shows each step, and the dialog tells you when it is done (or what went wrong).
5. **Feed N dots now** advances the paper without printing: handy to load or tear off a label.

**Tips for good results**

- Design on a page that is **384 px wide** (use a preset or *Fit height to content* in the inspector).
- Black text and shapes print best. Light colour fills turn into dot patterns.
- QR codes need **at least 2 printed dots per module** to scan reliably; the inspector warns you when yours is too small.

## Controls

| Keys | Action |
| --- | --- |
| `V` `T` `R` `E` `L` `Q` | Select, Text, Rectangle, Ellipse, Line, QR tools |
| `I` | Insert image |
| `Shift`/`Ctrl` + click | Add or remove an object from the selection |
| Drag on empty space | Selection box |
| `Ctrl+A` | Select all |
| Arrow keys (`Shift` = 10 px) | Nudge the selection |
| `Delete` | Delete the selection |
| `Ctrl+D` | Duplicate |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | Copy, cut, paste (also between projects) |
| `Ctrl+R` | Rotate 90 degrees |
| `Ctrl+Z` / `Ctrl+Y` | Undo / redo |
| `Ctrl+N` / `Ctrl+O` / `Ctrl+S` / `Ctrl+Shift+S` | New / open / save / save as |
| `Ctrl+P` | Print |
| `Ctrl` + scroll, `Ctrl+0`, `Ctrl+1` | Zoom, fit to window, 100% |
| Scroll, `Space` + drag, middle mouse | Pan |
| `Alt` while dragging | Temporarily disable snapping |
| `Esc` | Deselect |
| `F1` | Keyboard shortcut list |

## Project files

Projects are saved as human-readable **JSON** (images are embedded as base64), so they are easy to version, diff
and generate with scripts. See [`examples/demo-label.json`](examples/demo-label.json) for a complete example.

## Troubleshooting

| Problem | Try this |
| --- | --- |
| *"No printer named X6 found"* | Switch the printer on, move it closer, make sure no other device is connected to it, then retry. If your printer advertises a different name, enter its Bluetooth address under **Printer** in the print dialog |
| *"Could not connect"* / Bluetooth errors | Make sure Bluetooth is on in Windows. Pairing the printer once in *Settings > Bluetooth & devices* can make the connection more reliable |
| Print is too light or too dark | Change **Darkness** in the print dialog |
| QR code does not scan | Make it larger, raise the darkness, or shorten the data |
| Text wraps differently than expected | The preview in the print dialog is exactly what gets printed: trust it over the canvas |
| Bold / italic is greyed out | Pick a font family other than *Default* (system fonts are read from the Windows font folder) |

## Related projects

- **[ppX6Tool](https://github.com/theMsfx/ppX6Tool)**: the command-line companion for the same printer. Print text,
  images and QR codes straight from the terminal or from your own scripts.

## Roadmap

Planned ideas live in the backlog section of [`tasks/todo.md`](tasks/todo.md), for example automated tests, persisted
print settings and free-angle rotation. Ideas and pull requests are welcome.

## Versioning

ppX6Edit follows [Semantic Versioning](https://semver.org/). Notable changes are listed in the
[CHANGELOG](CHANGELOG.md) and every release is tagged `vMAJOR.MINOR.PATCH`. The version is defined once, in
`Cargo.toml`, and shown in **Help > About**.

## Contributing

Bug reports, ideas and pull requests are welcome. Before opening a PR please run:

```powershell
cargo fmt
cargo build --release
```

and describe what you changed and how you tested it (ideally with a screenshot of the preview or the printout).

## License

ppX6Edit is released under the [MIT License](LICENSE). It is an independent project and is not affiliated with
or endorsed by Mafiti.

## Support the project

> **Keep the paper rolling.**

ppX6Edit is a free, open-source hobby project built in spare hours, fuelled by coffee and the smell of freshly
printed thermal paper. If it saved you from hand-writing labels, made your inventory shelf prettier, or just
sparked joy when the first QR code scanned on the first try, you can help keep the updates coming:

<p align="center">
  <a href="https://buymeacoffee.com/themsfx"><img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-ffdd00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black" alt="Buy Me a Coffee"></a>
  &nbsp;
  <a href="https://ko-fi.com/themsfx"><img src="https://img.shields.io/badge/Support%20on%20Ko--fi-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white" alt="Support on Ko-fi"></a>
</p>

Every coffee turns into new features, bug fixes and more supported printers. Starring the repo, sharing it and
reporting bugs help just as much. **Thank you!**
