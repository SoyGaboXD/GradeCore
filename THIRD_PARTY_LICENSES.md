# Third-Party Licenses

GradeCore is licensed under the **Apache License, Version 2.0** (see [LICENSE](LICENSE)).

> **Current Status (Phase 0):** No third-party source code or compiled dependencies have been vendored or added to the repository yet. As crates and frontend packages are introduced starting in **Alpha 0.1**, this file will be automatically maintained and verified in CI using `cargo-deny` and `license-checker-rseidelsohn`.

## Planned Core Dependencies (Pre-Audited in Phase 0)

All planned dependencies carry Apache-2.0-compatible permissive licenses:

### Rust Workspace (Planned for Alpha 0.1–0.4)
| Crate | License | Usage |
| :--- | :--- | :--- |
| `tauri` / `tauri-build` / `tauri-plugin-dialog` / `tauri-plugin-fs` | MIT OR Apache-2.0 | Multiplatform application host |
| `rust_decimal` | MIT | Exact base-10 decimal arithmetic |
| `serde` / `serde_json` | MIT OR Apache-2.0 | Serialization & IPC |
| `thiserror` | MIT OR Apache-2.0 | Domain error types |
| `uuid` | MIT OR Apache-2.0 | UUIDv7 / UUIDv4 identifiers |
| `rusqlite` | MIT (+ SQLite Public Domain) | Embedded SQLite storage |
| `rusqlite_migration` | Apache-2.0 | Versioned SQLite migrations |
| `pdf_oxide` | MIT OR Apache-2.0 | Pure-Rust deterministic PDF extraction |
| `sha2` | MIT OR Apache-2.0 | Content-addressed syllabus hashing |
| `chrono` | MIT OR Apache-2.0 | UTC timestamps |
| `proptest` *(dev)* | MIT OR Apache-2.0 | Property-based testing |
| `criterion` *(dev)* | MIT OR Apache-2.0 | Performance benchmarking |

### Frontend (Planned for Alpha 0.3+)
| Package | License | Usage |
| :--- | :--- | :--- |
| `react` / `react-dom` | MIT | UI runtime |
| `typescript` *(dev)* | Apache-2.0 | Type checking |
| `vite` *(dev)* | MIT | Build tooling |
| `tailwindcss` / `@tailwindcss/vite` | MIT | Utility CSS & MD3 tokens |
| `zustand` | MIT | Lightweight client state |
| `wouter` | Unlicense | Lightweight SPA routing |
| `lucide-react` | ISC | Tree-shaken SVG icons |
| `@material/material-color-utilities` | Apache-2.0 | Offline MD3 tonal palettes |
| `vitest` / `@testing-library/react` *(dev)* | MIT | Unit & component tests |
| `@playwright/test` *(dev)* | Apache-2.0 | Responsive E2E tests |

## Explicitly Excluded Software
- `evalexpr >= 12.0` (**AGPL-3.0-only**) — excluded.
- `mupdf` / `mupdf-rs` (**AGPL-3.0**) — excluded.
- `jacksonrakena/gradekeeper` (**No OSI license**) — excluded.
