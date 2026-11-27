# GradeCore — Technology Stack Specification

> **Status:** Phase 0 Final Proposed Stack (incorporating the definitive architectural decision to use **Tauri 2 + Rust + React/TypeScript**).

---

## 1. Locked-In Architectural Pillars

Per the project owner's architectural update:
- **Multiplatform Framework:** **Tauri 2** (definitively selected; alternative Rust-first UI frameworks such as Dioxus, Slint, and egui are excluded from evaluation).
- **Business Core Language:** **Rust** (100% of math, syllabus parsing, academic profiles, and SQLite persistence).
- **Shared UI Layer:** **React + TypeScript** (mobile-first Material Design 3 for Android ARM64, responsive desktop adaptation for future Windows x64).

## 2. Backend / Rust Workspace Stack

| Layer | Selected Crate | Verified Version | License | Justification |
| :--- | :--- | :--- | :--- | :--- |
| **App Framework** | `tauri` / `tauri-cli` | `2.x` (local CLI `2.12.6`) | MIT OR Apache-2.0 | Locked-in multiplatform shell; native Android WebView + Windows WebView2; minimal binary footprint |
| **Decimal Arithmetic** | `rust_decimal` (`serde-with-str`) | `1.43.0` | MIT | 128-bit base-10 fixed-point precision (28–29 digits); eliminates IEEE-754 float boundary bugs (`10.499999` vs `10.50`) |
| **Serialization** | `serde`, `serde_json` | `1.0.229` / `1.0.154` | MIT OR Apache-2.0 | Industry-standard zero-boilerplate JSON IPC & profile serialization |
| **Error Handling** | `thiserror` | `2.0.21` | MIT OR Apache-2.0 | Ergonomic, strongly typed domain errors across all crates |
| **UUIDs** | `uuid` (`v7`, `v4`, `serde`) | `1.x` | MIT OR Apache-2.0 | Time-ordered UUIDv7 primary keys for SQLite B-tree locality & future sync |
| **SQLite Driver** | `rusqlite` (`bundled`, `backup`, `modern_sqlite`) | `0.43.0` | MIT (+ SQLite Public Domain) | Compiles SQLite C amalgamation via NDK `cc`; identical SQLite across Android/Windows; native online Backup API; ~0.5–1.5 MB stripped vs ~2–4 MB for `sqlx` |
| **DB Migrations** | `rusqlite_migration` | `2.7.0` | Apache-2.0 | Atomic `PRAGMA user_version` migrations with built-in CI `validate()` |
| **PDF Extraction** | `pdf_oxide` (behind `PdfExtractor` trait; `oxidize-pdf` fallback) | Latest `0.x` | MIT OR Apache-2.0 | Pure Rust (zero Android NDK C++ friction), full CID/ToUnicode Spanish UTF-8 decoding, span bounding boxes & XY-Cut reading order for syllabus tables |
| **Hashing** | `sha2` | `0.10.x` | MIT OR Apache-2.0 | Content-addressed SHA-256 hashing for external syllabus PDFs and AST integrity |
| **Timestamps** | `chrono` (UTC-only, `default-features = false`) | `0.4.45` | MIT OR Apache-2.0 | RFC 3339 UTC timestamps without Bionic/Win32 local-TZ FFI overhead in core crates |
| **Property Testing** | `proptest` (dev-dependency) | `1.12.0` | MIT OR Apache-2.0 | Mathematical invariant testing (monotonicity, solver bounds, rounding edge cases) |
| **Benchmarking** | `criterion` (dev-dependency) | `0.5.x` | MIT OR Apache-2.0 | Reproducible latency benchmarks for PDF parsing & SQLite queries |

### Explicitly Rejected Rust Crates
- **`evalexpr` (`13.1.0`):** Relicensed to **AGPL-3.0-only** at v12.0.0; `f64`-only; no academic primitives.
- **`mupdf` (`mupdf-rs`):** **AGPL-3.0** viral copyleft + heavy C/NDK build overhead.
- **`lopdf` / `pdf-extract` (as primary):** `lopdf` lacks text/layout extraction; `pdf-extract` drops Spanish accents on composite CID/ToUnicode fonts and scrambles multi-column syllabus tables.
- **`sqlx` / `tauri-plugin-sql`:** Larger Android binary footprint, offline macro cache ceremony (`sqlx`), and `tauri-plugin-sql` leaks raw SQL into TypeScript instead of keeping persistence encapsulated in Rust.

## 3. Frontend Stack (React + TypeScript)

| Layer | Selected Package | Verified Version | Est. Gzipped Payload | License | Justification |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **UI Runtime** | `react`, `react-dom` | `^19.3.0` | ~45 KB | MIT | Locked-in; React 19 compiler reduces re-render overhead on mobile WebView |
| **Language** | `typescript` | `^5.x` | 0 KB (build) | Apache-2.0 | Strict typing for Rust↔TS IPC contracts and i18n keys |
| **Build Tool** | `vite` | `^8.4.0` (or `^6.x`) | 0 KB (build) | MIT | Fast ESM bundling & aggressive tree-shaking for local WebView assets |
| **Package Manager** | `pnpm` | `^12.x` | 0 KB (dev) | MIT | Fast, strict, deterministic lockfile installs |
| **Styling & MD3** | `tailwindcss` + `@tailwindcss/vite` | `^4.3.5` | <10 KB CSS (0 KB JS) | MIT | Zero-runtime CSS mapped directly to Material Design 3 semantic tokens (`@theme`) |
| **Dynamic Color** | `@material/material-color-utilities` (lazy/optional) | `^0.3.x` | ~3 KB | Apache-2.0 | Offline HCT tonal palette generation fallback when Android Material You API 31+ is unavailable |
| **Icons** | `lucide-react` | `^0.5x` | ~2–4 KB (tree-shaken) | ISC | Crisp vector icons with per-icon tree-shaking; zero external icon font CDN |
| **State Management** | `zustand` | `^5.1.0` | ~1.2 KB | MIT | Minimalist store for active context, ephemeral simulator drafts, and back-button overlay stack |
| **Routing** | `wouter` | `^3.13.0` | ~2.1 KB | Unlicense | ~10× smaller than React Router; hooks-first SPA routing |
| **Charts** | **Custom React SVG Primitives** | In-house | ~2–3 KB | Apache-2.0 | Replaces `Recharts` (~55–150+ KB gzipped); 60fps on Android WebView, instant MD3 CSS variable theming, native ARIA accessibility |
| **i18n** | Typed JSON + `t()` hook + `Intl` | In-house | ~0.5 KB | Apache-2.0 | Compile-time key safety, zero runtime bloat, Spanish (`es`) default, English (`en`) ready |
| **Testing** | `vitest`, `@testing-library/react`, `@playwright/test` | `^5.1` / `^16.3` / `^1.65` | 0 KB (dev) | MIT / MIT / Apache-2.0 | Fast unit/component tests with Tauri IPC mocks + multi-viewport E2E regression |

### Note on Charting Decision (`Recharts` vs Custom SVG)
`Recharts` was evaluated as an initial candidate (~55–150+ KB gzipped with deep React SVG reconciliation trees). Because GradeCore's academic charts display 4–50 data points (term GPA trend, course grade bars, weight distribution, progress ring) and must maintain 60fps on budget Android ARM64 WebViews within a `< 130 KB` total gzipped JS+CSS budget, **custom React SVG primitives** are selected as the primary solution, with **`uPlot` (~22 KB, MIT)** reserved as the fallback if high-density analytics (>1,000 points) are ever introduced.
