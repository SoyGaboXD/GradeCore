# GradeCore — Windows Platform Specification (Future Port)

> **Owner:** Agent 6 — Platform  
> **Target Milestone:** Alpha 0.7 — Windows Port (Do **not** implement during Android-first phases)  
> **Target Platform:** Windows 11 x64 (`x86_64-pc-windows-msvc`)

---

## 1. Platform-Agnostic Guarantee

All four core Rust crates (`gradecore-common`, `gradecore-engine`, `gradecore-syllabus`, `gradecore-academic`, `gradecore-storage`) and the React/TypeScript frontend are **100% shared** between Android and Windows. Zero grading math, syllabus parsing, or database logic is duplicated.

Platform differences are isolated strictly inside:
- **Rust:** `src-tauri/src/platform/desktop.rs` (`#[cfg(desktop)]`) implementing `AppStoragePaths` and `DocumentIO`.
- **Frontend:** `src/services/platformAdapter.ts` abstracting file dialogs, drag-and-drop, and keyboard shortcuts.
- **Capabilities:** `src-tauri/capabilities/desktop.json` (`"platforms": ["windows"]`).

## 2. Toolchain & Runtime Requirements

- **Target Triple:** `x86_64-pc-windows-msvc` (recommended over `x86_64-pc-windows-gnullvm` for first-class Tauri 2 WebView2 linking, Windows `.rc` manifest/icon embedding, and WiX/NSIS packaging). Requires Microsoft C++ Build Tools.
- **WebView2 Runtime:** Pre-installed on Windows 11. Configure `bundle.windows.webviewInstallMode = { "type": "downloadBootstrapper" }` (~1.8 MB overhead vs ~130+ MB fixed runtime) with `minimumWebview2Version` enforcing custom URI scheme support.
- **App Data Directory:** `%LOCALAPPDATA%\GradeCore\` via `app.path().app_local_data_dir()`.

## 3. Packaging & Installers

- **NSIS (`-setup.exe`) — Primary:** Supports per-user installation without UAC administrator elevation, compact installer size (`< 10 MB` target), clean uninstall.
- **MSI (WiX Toolset) — Secondary/Enterprise:** Optional build target on Windows CI runners (requires `VBSCRIPT` Windows feature for `light.exe`).
- **Code Signing:** Optional Authenticode signing via CI secret when a signing certificate is available; SHA-256 checksums (`SHA256SUMS.txt`) always published alongside installers.

## 4. Desktop-Specific UX Features (Alpha 0.7)

- **Drag-and-Drop Syllabi:** Native Tauri `dragDropEnabled: true` with `getCurrentWebviewWindow().onDragDropEvent(...)` to drop PDF syllabi directly onto the Course or Import screen. (Note: if internal list reordering is added later, use pointer-event DnD such as `@dnd-kit` rather than HTML5 DnD to avoid conflicts with native Tauri drag-drop.)
- **Keyboard Shortcuts:** Standard in-app `keydown` bindings (`Ctrl+K` quick jump, `Ctrl+N` new course/grade, `Ctrl+S` save, `Esc` close dialog) requiring zero OS-level global hook permissions.
- **Adaptive Large-Screen Layout (`>=840px`):** Permanent collapsible Navigation Drawer, Master-Detail split panes (`Course List` + `Course Detail`; `Syllabus Provenance` + `Formula Editor`), side-panel Simulator, hover states, and window geometry persistence (`tauri-plugin-window-state`).
