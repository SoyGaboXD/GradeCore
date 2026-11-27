# GradeCore — Technical Risks & Mitigations Register

> **Owner:** Main Orchestrator  
> **Review Cadence:** Reviewed at the start and end of every milestone.

---

| ID | Risk | Likelihood | Impact | Mitigation Strategy |
| :--- | :--- | :--- | :--- | :--- |
| **R-01** | **Unverified ULima DUSAR sub-rules** — RGE 2026 (R.R. N.° 166/2026, effective 2026-04-06) verifies Art. 30, 31, 41, 42, 44, 45, 50, 51, but does not specify intermediate sub-average rounding, PPS/PPA decimal precision, or repeated-course PPA replacement | Medium (Confirmed) | Medium | Keep verified RGE 2026 rules marked `verified` with article citations; keep unstated DUSAR sub-rules explicitly marked `unverified` and user/course-configurable until official DUSAR directive is verified |
| **R-02** | **Local JDK 26 on PATH breaks Tauri 2 / Gradle 8.x Android builds** | High (Confirmed) | High | Pin `JAVA_HOME` to locally installed **JDK 17** (`C:\Users\Gabriel\AppData\Local\Programs\jdk-17`) and pin `java-version: '17'` in GitHub Actions |
| **R-03** | **Android 15/16 16 KB ELF page alignment requirement** — local NDK `27.3.13750724` defaults to 4 KB | High (Confirmed) | High | Inject `-Wl,-z,max-page-size=16384` in `src-tauri/build.rs`, set `useLegacyPackaging = false`, plan upgrade to NDK r28+ when appropriate (upon owner authorization & compatibility verification), and enforce `llvm-readelf` CI gate |
| **R-04** | **Pure-Rust PDF extraction edge cases on malformed real-world syllabi** (broken CID fonts or complex merged tables) | Medium | High | Abstract behind `PdfExtractor` trait (`pdf_oxide` primary, `oxidize-pdf` fallback, optional Phase 2+ `pdfium-render` escalation); validate early with 20–30 synthetic/real Peruvian syllabus formats; always provide pasted-text & manual entry |
| **R-05** | **Node.js / `pnpm` missing on local dev workstation** | High (Confirmed) | Medium | Does not block Alpha 0.1–0.2 (pure Rust); request owner authorization to install Node.js LTS + `pnpm` prior to Alpha 0.3 |
| **R-06** | **Android WebView process death & low-RAM jank** | Medium | Medium | Persist every edit immediately to SQLite; keep frontend bundle `< 130 KB` gzipped (no Recharts/MUI); offload PDF & SQLite work off main thread |
| **R-07** | **Accidental copyleft/unlicensed dependency drift** (e.g., crate relicensing like `evalexpr` -> AGPL-3.0) | Medium | High | Enforce `cargo-deny` and `license-checker-rseidelsohn` allowlists on every PR in CI |
| **R-08** | **Non-linear formula simulation edge cases** (e.g., penalties making grades non-monotonic, rounding cliffs) | Low–Medium | Medium | Static monotonicity detection + exact `Decimal` binary search over `scale.step` (with bounded grid scan fallback for non-monotonic rules) + `proptest` soundness verification |
| **R-09** | **Private student data or signing keys accidentally committed to public repo** | Low | Critical | Hardened `.gitignore` blocking `*.db`, `*.sqlite*`, `*.jks`, `keystore.properties`, `.env*`, `private_syllabi/`; enforce synthetic-only fixtures policy in code review |
