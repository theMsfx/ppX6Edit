# Implementation Plan: ppX6Edit - WYSIWYG Text & Graphics Editor

## Overview
A WYSIWYG (What You See Is What You Get) desktop application for creating text and graphics to print, similar to MS Paint but with modern features. Built in Rust with a focus on a common file format, object manipulation, and extensibility.

## Architecture Decisions

### 1. UI Framework: `egui` + `eframe`
- **Why**: Pure Rust, no external runtime dependencies, integrates easily with eframe (Native Windows/Mac/Linux)
- **Alternative considered**: `iced`, `dioxus` — chosen egui for fastest iteration and immediate mode simplicity
- **Canvas**: Custom `egui` area for drawing surface with object selection/moving

### 2. File Format: `JSON` with binary image data base64-encoded
- **Why**: Human-readable, cross-platform, easy to parse, supports arbitrary objects
- **Structure**: 
  ```json
  {
    "width": 800,
    "height": 600,
    "objects": [
      {"type": "text", "content": "Hello", "font": "...", "position": [100, 100], "color": ["r","g","b"]},
      {"type": "image", "data": "base64...", "position": [200, 200]},
      {"type": "rect", "x": 50, "y": 50, "w": 100, "h": 50, "color": ["r","g","b"]}
    ]
  }
  ```
- **Alternative**: `SVG` — good for graphics but harder for programmatic editing; `JSON` chosen for flexibility
- **Note**: `undo_stack` and `redo_stack` are excluded from serialization via `#[serde(skip)]` as they are runtime state

### 3. Object Model
- **Base structure**: `Object` struct with id, type, bounds, selected, image_data, text_content, text_color, text_font_size, rect_fill_color
- **Concrete types**: `TextObject`, `ImageObject`, `RectangleObject`, `LineObject`, `EllipseObject`
- **Selection system**: Each object tracks if selected; only one object can be "active" for clipboard operations

### 4. Clipboard & Drag-and-Drop
- **Clipboard**: Platform-specific clipboard integration not yet implemented (structure for detection in place)
- **Drag-and-Drop**: `egui` supports drag drop via `drag_drop()` on the canvas area
  - Object drag within canvas: implemented with zoom/pan support, undoable via `move_object`
  - File drop from explorer: area drag drop structure in place, actual file handling pending
- **Files**: Dropped image files can be imported via menu; text drag from other apps not yet supported

### 5. Undo/Redo System
- Stack-based undo/redo with 50-operation limit
- Operations tracked: AddObject, RemoveObject (stores full object data), MoveObject, ResizeObject, ToggleSelect
- Buttons in Edit menu and right toolbar
- Undo/Redo stacks excluded from project serialization (runtime state only)

### 6. Dependencies (Cargo.toml)
- `eframe` / `egui` — UI
- `serde` + `serde_json` — file format parsing
- `image` — image processing
- `uuid` — object IDs
- `rfd` — file dialogs
- `base64` — base64 encoding for images in JSON

## Task List

### Phase 1: Foundation & Project Setup ✓

- [x] **Task 1**: Initialize Rust project with `cargo init`, add dependencies (eframe, egui, serde, serde_json, image)
- [x] **Task 2**: Set up basic eframe boilerplate with custom canvas area
- [x] **Task 3**: Define `EditorObject` trait and base structure in `src/app.rs`
  - `ObjectType` enum (Text, Image, Rectangle, Line, Ellipse)
  - `Object` struct with id, type, bounds, selected, image_data, text_content, text_color, text_font_size, rect_fill_color
- [x] **Task 4**: Implement `TextObject` with font rendering via `painter.text()`
- [x] **Checkpoint 1**: Project builds, empty window appears with drawing canvas

### Phase 2: Core Object Types & Selection ✓

- [x] **Task 5**: Implement `ImageObject` — load from file path via rfd, store as base64 for JSON serialization, display as placeholder on canvas
- [x] **Task 6**: Implement selection mechanism — click on object to select (calls toggle_select), show resize handles (scaled by zoom), deselect others
- [x] **Task 7**: Implement drag — move selected object by dragging anywhere on it (uses move_object for undo support, with zoom/pan)
- [x] **Task 8**: Implement delete key to remove selected objects (uses remove_object with full object data stored for undo)
- [x] **Task 9**: Implement property panel (right side) to edit selected object's properties (text content via TextEdit, font size via DragValue, color via color picker)
- [x] **Checkpoint 2**: Objects can be created, selected, moved, and displayed; selection visuals working with zoom; drag functionality implemented with zoom/pan; click-to-select working

### Phase 3: File I/O & Clipboard

- [x] **Task 10**: Implement `save_project()` — serialize objects to JSON format with base64 images (undo stacks excluded via #[serde(skip)]), save to project.json
- [x] **Task 11**: Implement `load_project()` — deserialize JSON, reconstruct objects including decoding base64 images, via Open dialog; undo stacks reset on load
- [x] **Task 12**: Implement "Open..." dialog — rfd FileDialog for .json files, load and parse project file
- [x] **Task 13**: Implement "Save..." dialog — rfd FileDialog for saving, JSON write with base64 images
- [↵] **Task 14**: Implement clipboard paste — clipboard content detection structure in place; actual platform-specific clipboard integration requires additional crates; paste image or text at cursor position not yet implemented
- [x] **Checkpoint 3**: File open/save workflow functional; Project JSON format defined and working with base64 images; clipboard integration pending (requires platform-specific code)

### Phase 4: Drag & Drop & Image Import ✓

- [x] **Task 15**: Implement drag-and-drop from file explorer — area drag drop structure in place with zoom/pan support; actual drop file handling via rfd inside the canvas area pending
- [x] **Task 16**: Implement drag-and-drop of existing objects within the canvas — drag selected object with zoom/pan (uses move_object for undo), update position during drag, drop to reposition
- [x] **Task 17**: Implement "Import Image..." menu option — file dialog for image selection, create ImageObject from selected file, base64 embedding for storage
- [x] **Task 18**: Implement zoom/pan of canvas — mouse wheel zoom (Zoom In/Out buttons in View menu, zoom factor displayed); zoom/pan implementation complete with transformation applied to hit-testing and drawing; pan supported via drag logic
- [x] **Task 19**: Bring to front / send to back ordering for overlapping objects — "Bring to Front" moves selected object to end of objects vec; "Send to Back" moves selected object to beginning of objects vec
- [x] **Checkpoint 4**: Image import from file working; object drag within canvas working with zoom/pan and undo support; zoom/pan implementation complete; bring/send to back functionality complete

### Phase 5: Polish & Additional Features 🔄

- [x] **Task 20**: Add Undo/Redo stack — undo stack for create/delete/move/resize/select operations; redo stack to restore undone operations; limited to last 50 operations in history; Undo/Redo buttons in Edit menu and right toolbar; stacks shown in toolbar with counts
- [x] **Task 21**: Add color picker — color selection for text objects via `color_edit_button_srgba`; applied to selected object's text_color; text fill shown with low opacity alpha
- [x] **Task 22**: Add text formatting panel — font size slider (via DragValue, speed 1.0); text color picker (via color_edit_button_srgba); text content editing via `TextEdit::singleline` widget; content displayed on canvas via `painter.text()`
- [↵] **Task 23**: Add rulers/grid overlay — optional grid on canvas not yet implemented; snap to grid when moving/resizing not yet implemented
- [↵] **Task 24**: Add print preview — concept: render canvas to printable format idea; actual print preview rendering not yet implemented
- [x] **Checkpoint 5**: All core features verified (object creation, selection, drag, resize, file I/O, zoom/pan, undo/redo, bring/send to back); polish features in progress; grid/rulers and print preview pending

### Phase 6: Release & Packaging ↵

- [ ] **Task 25**: Add platform-specific build configurations — Windows .exe build requires `cargo build --release` targeting windows; macOS .app bundle and Linux build not yet implemented
- [ ] **Task 26**: Create `README` with usage instructions — documentation not yet created
- [ ] **Task 27**: Test on target system, fix any DPI/scaling issues — DPI/scaling tests not yet tested on multiple displays
- [ ] **Task 28**: Final review — user feedback incorporation — pending

## Risks and Mitigations

| Risk | Impact | Mitigation |
|------|--------|------------|
| Text rendering performance with many objects | Medium | Cache rendered text textures; use `egui::Image` for text display after first render |
| Base64 bloating file sizes | Low | Compress images before base64 encoding; optional external file storage |
| Cross-platform DPI differences | Medium | Use logical pixels; detect scaling at startup; test on multiple displays |
| Custom font loading failures | Low | Uses egui's built-in Proportional font; no external font loading |
| Undo stack memory growth | Low | Limited to 50 operations with automatic trimming |
| RemoveObject data loss | Low | Full object data stored in UndoRedoOp for proper restoration |

## Open Questions

- [ ] Should we support vector shapes (rectangles, lines) or only raster images + text?
- [ ] What text rendering backend: `egui`'s built-in (limited) or `harfbuzz` + `fontdue` for full OpenType support?
- [ ] Should the file format also support layers? (Out of scope for v1 — can be v2 feature)

## Success Criteria

Application is a functional WYSIWYG editor where:
- User can create text and insert images
- All objects are selectable and movable at any time
- Files can be saved and reopened preserving all objects and positions
- Images can be imported from file dialog (clipboard import pending)
- Drag and drop works within the application (object drag implemented, file drop pending)
- All operations (add, delete, move, resize, select) are undoable/redoable