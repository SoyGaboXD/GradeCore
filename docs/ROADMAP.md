# GradeCore — Development Roadmap

> **Status:** Phase 0 Planning (Preliminary Roadmap subject to owner approval)

---

## 1. Milestone Dependency Graph

```mermaid
flowchart LR
    P0["Phase 0\nResearch & Architecture"]
    A01["Alpha 0.1\nMathematical Core"]
    A02["Alpha 0.2\nAcademic Storage"]
    A03["Alpha 0.3\nAndroid Interface"]
    A04["Alpha 0.4\nSyllabus Engine"]
    A05["Alpha 0.5\nAndroid MVP"]
    A06["Alpha 0.6\nAndroid Optimization"]
    A07["Alpha 0.7\nWindows Port"]
    B08["Beta 0.8\nOptional Sync"]
    B09["Beta 0.9\nRelease Candidate"]
    R10["Release 1.0\nStable"]

    P0 --> A01
    A01 --> A02
    A01 --> A04
    A02 --> A03
    A03 --> A05
    A04 --> A05
    A05 --> A06
    A06 --> A07
    A07 --> B08
    B08 --> B09
    B09 --> R10
```

## 2. Detailed Phases, Dependencies & Acceptance Criteria

| Phase | Goal | Dependencies | Key Deliverables | Acceptance Criteria |
| :--- | :--- | :--- | :--- | :--- |
| **Phase 0** — Research & Architecture | Establish technical foundation, OSS audit, contracts, and specs | None | 21 docs in `docs/`, expanded `.gitignore`, OSS governance files, `planning/architecture` branch | Owner approves architecture, tech stack, and unresolved decisions; zero implementation prematurely started |
| **Alpha 0.1** — Mathematical Core | Pure Rust grading engine & simulator | Phase 0 | `crates/gradecore-common`, `crates/gradecore-engine` (AST, DSL parser, validator, evaluator, trace, simulator), `proptest` suite, CI rust-quality workflow | 100% deterministic `Decimal` tests passing; `proptest` monotonicity & solver soundness passing; zero `unsafe` code; `clippy -D warnings` clean |
| **Alpha 0.2** — Academic Storage | SQLite persistence & university profiles | Alpha 0.1 | `crates/gradecore-storage` (`rusqlite` + `rusqlite_migration` + backup/export), `crates/gradecore-academic`, verified `pe-ulima.json` profile (once RGE verified) | All migrations pass `Migrations::validate()`; FK & `STRICT` constraints verified; hot backup/restore & JSON export/import round-trip lossless |
| **Alpha 0.3** — Android Interface | Mobile-first Tauri 2 + React UI on Android | Alpha 0.2 | `src-tauri/` (Android ARM64 init, 16 KB alignment, minimal capabilities), `src/` (MD3 tokens, Screens 1–6, 9–12, grade entry, interactive simulator) | Runs on physical Android ARM64 device; <1.5s cold start; hardware Back button works deterministically; grade entry & simulator match Rust engine outputs |
| **Alpha 0.4** — Syllabus Engine | Deterministic offline syllabus parser | Alpha 0.1 | `crates/gradecore-syllabus` (`PdfExtractor` trait + `pdf_oxide`, plain text, manual formula, provenance `SourceCitation`, Stage 4 conflict detector, Stage 0 guardrails) | Parses synthetic Peruvian/ULima syllabus corpus with 100% Spanish UTF-8 accuracy; detects weight/formula conflicts; enforces 25 MB / 100 page / 10s limits |
| **Alpha 0.5** — Android MVP | End-to-end functional Android APK | Alpha 0.3, Alpha 0.4 | Integrate Screens 7–8 (Syllabus Import & Formula Review with provenance), SAF PDF picker, end-to-end course lifecycle, first internal ARM64 APK | Student can import a PDF/text syllabus, review/fix conflicts, save course, log grades, and run simulations completely offline on Android ARM64 |
| **Alpha 0.6** — Android Optimization | Performance, accessibility, security & stability | Alpha 0.5 | Material You dynamic color bridge, TalkBack/WCAG AA audit, APK size & RAM profiling, `cargo-deny`/`cargo-audit`/OWASP security review, edge-case bugfixes | Meets all targets in `PERFORMANCE_TARGETS.md` (<15 MB APK, <90 MB idle RAM, <1.2s cold start, 0 background wakeups); 16 KB page alignment verified |
| **Alpha 0.7** — Windows Port | Desktop adaptation & Windows 11 x64 packaging | Alpha 0.6 | `src-tauri/src/platform/desktop.rs`, responsive >=840px master-detail layout, keyboard shortcuts, PDF drag-and-drop, NSIS (+ optional MSI) installers | Builds cleanly on `x86_64-pc-windows-msvc`; zero duplicated business logic; passes Windows E2E & performance targets (<10 MB NSIS installer) |
| **Beta 0.8** — Optional Synchronization | Privacy-preserving opt-in multi-device sync | Alpha 0.7 | Architecture RFC & threat model for E2EE sync (user-controlled storage or optional relay), delta sync using `sync_version` & tombstones | Strictly opt-in with explicit consent; app remains 100% functional offline; zero plaintext academic data leaves device |
| **Beta 0.9** — Release Candidate | Full QA, documentation & release hardening | Beta 0.8 | Full regression suite (Rust, frontend, Android real device, Windows 11), user documentation in Spanish, signed draft release pipeline | Zero P0/P1 bugs; all licenses audited; reproducible build & `SHA256SUMS.txt` verified |
| **Release 1.0** — Stable | First public stable open-source release | Beta 0.9 | Public GitHub Release (signed Android AAB/APK + Windows NSIS installer), community university profile contribution guide | Publicly announced under Apache 2.0 with full provenance and zero telemetry |
