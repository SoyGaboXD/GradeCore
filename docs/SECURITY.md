# GradeCore — Security & Privacy Architecture

> **Owner:** Main Orchestrator (with Agents 1, 2, 4, 6)  
> **Core Principle:** Local-first by default, zero mandatory telemetry, zero arbitrary code execution, least-privilege Tauri capabilities.

---

## 1. Privacy Guarantees

1. **Local-Only Academic Data:** All grades, courses, syllabi, and simulation scenarios remain exclusively in app-private local storage (`<app_local_data_dir>`).
2. **Zero Mandatory Accounts or Telemetry:** GradeCore requires no login, no cloud account, no analytics SDK, and no background network activity.
3. **Opt-In Future Features:** Any future cloud sync (Beta 0.8) or optional AI syllabus assistance must be disabled by default, require explicit user consent, and preserve 100% offline functionality when disabled.
4. **Public Repository Hygiene:** Never commit private syllabi, student grades, `.db`/`.sqlite` files, `.env` files, credentials, or Android signing keystores (enforced via `.gitignore`). All public test fixtures must be synthetic or explicitly redistributable.

## 2. Threat Model & Concrete Mitigations

| Attack Vector | Threat Description | Mitigation |
| :--- | :--- | :--- |
| **Malicious / Corrupted PDF Syllabus** | Decompression bombs, infinite object loops, memory exhaustion, or C++ memory corruption | Pure-Rust `pdf_oxide` (memory-safe, zero JS/V8/XFA); Stage 0 caps: **25 MB** max file, **100 pages**, **50 MB / 100:1** decompression cap, **100k objects**, **depth 64**, **10s timeout** on isolated worker thread |
| **Malicious Academic Formula** | Arbitrary code execution, stack overflow, or DoS via crafted syllabus formula | Closed declarative `FormulaNode` AST (no `eval`, no loops, no I/O); max **2,048 chars**, **AST depth 16**, **512 nodes**, checked `rust_decimal` arithmetic (`#![forbid(unsafe_code)]`) |
| **SQL Injection & Imported DB Tampering** | Crafted inputs or malicious `.db` backups executing triggers/views | Parameterized `rusqlite` queries exclusively in Rust (no raw SQL from JS); `PRAGMA trusted_schema = OFF`; schema & checksum validation on import |
| **Excessive Tauri / Android Permissions** | Compromised WebView reading arbitrary device files or running shell commands | Minimal split capabilities (`default.json`, `mobile.json`, `desktop.json`); **exclude** `tauri-plugin-shell` and `tauri-plugin-http`; zero `READ/WRITE/MANAGE_EXTERNAL_STORAGE` (SAF only); strict CSP (`default-src 'self'`, no `'unsafe-eval'`) |
| **Supply Chain / Vulnerable Dependencies** | Compromised Rust crates or npm packages | Pinned `Cargo.lock` & `pnpm-lock.yaml`; automated CI gates with `cargo-deny`, `cargo-audit`, `pnpm audit`, and `osv-scanner` |
| **Residual Data After Wipe** | Deleted grades remaining in SQLite freelist or WAL files | Secure in-app wipe: `PRAGMA secure_delete = ON` + `DELETE` + `PRAGMA wal_checkpoint(TRUNCATE)` + `VACUUM` + unlinking unreferenced syllabus PDFs |
| **Credential / Keystore Leak** | Android upload keystore or secrets pushed to public GitHub | `.gitignore` blocks `*.jks`, `*.keystore`, `keystore.properties`, `.env*`, `*.pem`, `*.key`; CI decodes signing secrets strictly into ephemeral `$RUNNER_TEMP` |
