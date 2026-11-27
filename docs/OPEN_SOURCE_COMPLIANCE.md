# GradeCore — Open-Source License & Compliance Policy

> **Project License:** Apache License, Version 2.0 ([LICENSE](../LICENSE))  
> **Owner:** Main Orchestrator

---

## 1. Licensing Policy

- All original GradeCore source code, documentation, schemas, and assets are licensed under **Apache License 2.0**.
- Existing `LICENSE` in the repository root is preserved unmodified.
- Root governance files prepared in Phase 0: `LICENSE`, `NOTICE`, `THIRD_PARTY_LICENSES.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`.

## 2. Dependency License Allowlist & Exclusions

### Approved Permissive Licenses (Default Allowlist)
- `MIT`
- `Apache-2.0`
- `BSD-2-Clause`, `BSD-3-Clause`
- `ISC`
- `Zlib`
- `0BSD`, `Unlicense`, `CC0-1.0`
- `Unicode-3.0` (standard Rust Unicode data tables)
- `MPL-2.0` (case-by-case review only; file-level copyleft)

### Prohibited Licenses (Blocked in CI)
- **`GPL-*`**, **`AGPL-*`** (e.g., `evalexpr >= 12.0` AGPL-3.0-only, `mupdf` AGPL-3.0 — both explicitly rejected in Phase 0).
- **`LGPL-*`** without explicit dynamic-linking evaluation and owner approval.
- **Unlicensed / All-Rights-Reserved** repositories (e.g., `jacksonrakena/gradekeeper` — rejected in Phase 0).
- **Unknown or proprietary licenses.**

## 3. Automated Compliance Enforcement

1. **Rust Workspace (`deny.toml` via `cargo-deny`):**
   - Enforces the SPDX allowlist across all direct **and transitive** dependencies.
   - Fails CI on any copyleft, unknown, or unapproved license, and flags RustSec advisories (`cargo-audit`).
2. **Frontend (`pnpm` + `license-checker-rseidelsohn` + `osv-scanner`):**
   - Verifies production npm dependencies match the exact same permissive SPDX allowlist.
   - Generates the third-party attribution bundle displayed in Screen 12 (*Ajustes -> Licencias de código abierto*).
3. **Attribution Maintenance:**
   - Every direct dependency and any adapted permissive snippet must preserve upstream copyright notices and be recorded in `THIRD_PARTY_LICENSES.md` (and `NOTICE` where required by Apache-2.0 Section 4(d)).
   - Never claim third-party code as original GradeCore authorship.
