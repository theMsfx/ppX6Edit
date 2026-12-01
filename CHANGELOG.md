# Changelog

All notable changes to ppX6Edit are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `examples/support-label.json`: a label with two QR codes (Buy Me a Coffee and Ko-fi).

## [0.1.0] - 2026-12-01

First public release.

### Added
- WYSIWYG page editor: text, rectangles, ellipses, lines, images and QR codes on a page that maps 1:1 to the
  printer's 384-dot paper width (default page 384 x 300 px).
- Selection tools: click, Shift/Ctrl+click, selection box, Select All, group move and **group resize**.
- Alignment of objects and text (horizontal and vertical), rotation in 90 degree steps.
- Text with font family, bold and italic (system fonts on Windows).
- Grid, snap-to-grid and smart guides; Alt temporarily disables snapping.
- Undo / redo, duplicate, arrange (front/back), copy / cut / paste between projects.
- Project files (JSON) with Save / Open and unsaved-changes protection.
- **Native Bluetooth printing** (no extra software): print dialog with exact preview, darkness, copies,
  feed after print, "Feed N dots now", trim blank paper, dithering, progress and result feedback.
- Printer page presets (384 x 200/300/400) and "Fit height to content".
- Printer auto-detection by name ("X6") with optional manual Bluetooth address.
- About dialog with version and support links.

[Unreleased]: https://github.com/theMsfx/ppX6Edit/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/theMsfx/ppX6Edit/releases/tag/v0.1.0
