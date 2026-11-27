# GradeCore — System Architecture

> **Status:** Phase 0 Specification  
> **Framework Decision:** Tauri 2 + Rust Core + React/TypeScript Shared UI (Android ARM64 primary, Windows x64 future)

---

## 1. Architectural Philosophy

GradeCore follows a **Hexagonal (Ports & Adapters), Offline-First, Rust-Core** architecture:

1. **Pure Domain Core:** All mathematical calculations, formula AST evaluation, grade simulation, syllabus extraction, and academic policy evaluation live in platform-independent Rust crates (`crates/*`) with zero dependency on Tauri, Android JNI, WebView, or Win32.
2. **Thin Native Shell:** `src-tauri/` acts strictly as a secure IPC boundary and platform adapter (Android SAF / Material You dynamic colors on Android; native file dialogs / drag-and-drop / window state on Windows).
3. **Stateless Presentation Layer:** The React + TypeScript frontend renders mobile-first Material Design 3 views and holds only ephemeral UI/simulator state. SQLite (managed by `gradecore-storage`) is the single source of truth.
4. **Zero-Trust Input Processing:** Untrusted PDFs, pasted text, and user-entered formulas pass through strict size/complexity guardrails and a declarative AST validator—arbitrary code execution is structurally impossible.

## 2. High-Level System Context

```mermaid
flowchart TB
    subgraph UI["Shared Frontend (React 19 + TypeScript + Tailwind v4 MD3)"]
        Screens["12 Mobile-First Screens"]
        Store["Zustand (Context / Ephemeral Simulator / UI)"]
        Charts["Custom React SVG Charts"]
        IPCClient["Typed Tauri IPC Service"]
    end

    subgraph Tauri["Tauri 2 Native Shell (src-tauri)"]
        Cmds["IPC Commands & Capability Guard"]
        AndroidAdapter["Android Adapter (SAF, Dynamic Color, AppData)"]
        DesktopAdapter["Future Windows Adapter (File Dialog, DnD, Window)"]
    end

    subgraph Core["Platform-Agnostic Rust Workspace (crates/*)"]
        Engine["gradecore-engine\n(AST, Decimal Math, Simulator)"]
        Syllabus["gradecore-syllabus\n(PDF/Text/Formula Parser + Provenance)"]
        Academic["gradecore-academic\n(University Profiles & Standing Rules)"]
        Storage["gradecore-storage\n(rusqlite WAL, Migrations, Backups)"]
        Common["gradecore-common\n(UUIDv7, Decimal Serde, Citations, DTOs)"]
    end

    subgraph LocalFS["Device Local Storage (App-Private)"]
        DB[("SQLite DB\ngradecore.db (WAL)")]
        PDFs["Content-Addressed PDFs\nsyllabi/<sha256>.pdf"]
        Backups["Rolling Backups\nbackups/pre_vN.db"]
    end

    Screens --> Store
    Screens --> Charts
    Screens --> IPCClient
    IPCClient <-->|"JSON IPC (Decimal as String)"| Cmds
    Cmds --> Engine
    Cmds --> Syllabus
    Cmds --> Academic
    Cmds --> Storage
    Cmds --> AndroidAdapter
    Cmds --> DesktopAdapter

    Engine --> Common
    Syllabus --> Engine
    Syllabus --> Common
    Academic --> Engine
    Academic --> Common
    Storage --> Common

    Storage --> DB
    Storage --> PDFs
    Storage --> Backups
```

## 3. Rust Workspace Crate Dependency Graph

```mermaid
flowchart LR
    Tauri["src-tauri (App Host)"]
    Storage["gradecore-storage"]
    Syllabus["gradecore-syllabus"]
    Academic["gradecore-academic"]
    Engine["gradecore-engine"]
    Common["gradecore-common"]

    Tauri --> Storage
    Tauri --> Syllabus
    Tauri --> Academic
    Tauri --> Engine
    Tauri --> Common

    Storage --> Common
    Syllabus --> Engine
    Syllabus --> Common
    Academic --> Engine
    Academic --> Common
    Engine --> Common
```

### Dependency Rules (Enforced in CI)
- `gradecore-common`: Zero internal crate dependencies; depends only on `serde`, `rust_decimal`, `uuid`, `thiserror`.
- `gradecore-engine`: Pure computation (`#![forbid(unsafe_code)]`), zero filesystem/OS/SQLite/Tauri dependencies.
- `gradecore-syllabus`: Operates on `&[u8]` / `impl Read + Seek` streams only; never accesses the OS filesystem or SQLite directly.
- `gradecore-academic`: Pure JSON profile validation and institutional policy rules; no UI or OS coupling.
- `gradecore-storage`: Owns SQLite (`rusqlite`) and content-addressed file I/O given an injected `app_data_dir: PathBuf`.
- `src-tauri`: The **only** crate allowed to depend on `tauri`, `tauri-plugin-*`, Android JNI bridges, or Windows-specific crates.

## 4. Threading & Execution Model

- **Main/UI Thread (WebView):** Strictly non-blocking. Never performs PDF parsing or heavy SQLite I/O synchronously.
- **SQLite Blocking Executor:** `StorageEngine` is held in `tauri::State` and executed inside `tauri::async_runtime::spawn_blocking` with `BEGIN IMMEDIATE` transactions in WAL mode, preventing Android ANRs and `SQLITE_BUSY` lock upgrade failures.
- **Syllabus Parsing Worker:** Runs on a dedicated blocking worker thread with an `AtomicBool` cancellation token and a hard 10-second wall-clock timeout so malformed PDFs cannot freeze or exhaust device memory.
- **Mathematical Engine:** Runs synchronously in sub-millisecond time (`O(nodes)` AST evaluation; `<= 15` iterations for binary-search simulation solver).

## 5. Offline-First & Future Sync Architecture

- **Phase 1–Alpha 0.7:** 100% local execution. Zero network permissions in Tauri capabilities; zero external API calls.
- **Sync Readiness (Beta 0.8):** All SQLite domain tables include `UUIDv7` primary keys, UTC `created_at` / `updated_at`, soft-delete tombstones (`deleted_at`), `sync_version`, and `origin_device_id`. This enables future opt-in end-to-end encrypted delta sync without schema rewrites.
