# GradeCore

**GradeCore** is a free, open-source, offline-first academic grade management, calculation, analysis, and simulation application built with **Rust**, **Tauri 2**, and **React + TypeScript**.

> **Project Status: Phase 0 — Research, Planning, and Architecture**  
> GradeCore is currently in its architectural planning phase on the `planning/architecture` branch. Application implementation (**Alpha 0.1 — Mathematical Core**) has **not** started yet. All features described below are planned specifications.

---

## Core Goals

- **Offline-First & Private:** All academic data stays locally on your device in SQLite. No mandatory accounts, no advertisements, and no mandatory telemetry.
- **Exact Academic Math in Rust:** Pure Rust grading engine (`gradecore-engine`) using fixed-point decimal arithmetic (`rust_decimal`), declarative safe formula ASTs (no arbitrary code execution), nested evaluations, drop-lowest rules, substitutory exams, rounding policies, and explainable simulations.
- **Deterministic Offline Syllabus Parsing:** Planned support (`gradecore-syllabus`) for importing PDFs, pasted text, and manual formulas with source page/snippet provenance, conflict detection, and mandatory user review before saving.
- **Modular University Profiles:** Versioned JSON profiles (`gradecore-academic`) starting with **Universidad de Lima (Peru)**, allowing new universities to be added without modifying the mathematical engine.
- **Android-First, Windows-Ready:** Designed mobile-first for **Android ARM64** (Material Design 3, Storage Access Framework, lightweight bundle), with planned desktop compatibility for **Windows 11 x64** sharing 100% of the Rust core and UI codebase.
- **Initial UI Language:** Spanish (`es`), with English (`en`) code, technical documentation, and i18n support.

## Planned Architecture

- **Core Business Logic:** Pure Rust workspace (`gradecore-common`, `gradecore-engine`, `gradecore-syllabus`, `gradecore-academic`, `gradecore-storage`)
- **Multiplatform Shell:** Tauri 2 (Android ARM64 primary, Windows 11 x64 planned for Alpha 0.7)
- **Shared UI:** React 19 + TypeScript + Tailwind CSS v4 (Material Design 3 tokens) + Custom SVG charts
- **Local Persistence:** SQLite (`rusqlite` bundled + `rusqlite_migration`) + external content-addressed syllabus PDFs

## Documentation (Phase 0 Specifications)

All architectural plans and technical specifications live under [`docs/`](docs/):

- [Project Plan](docs/PROJECT_PLAN.md) & [Roadmap](docs/ROADMAP.md)
- [System Architecture](docs/ARCHITECTURE.md), [Tech Stack](docs/TECH_STACK.md) & [Contracts](docs/CONTRACTS.md)
- [Open-Source Research](docs/OSS_RESEARCH.md)
- [Grading Engine Spec](docs/GRADING_ENGINE_SPEC.md)
- [Syllabus Parser Spec](docs/SYLLABUS_PARSER_SPEC.md)
- [University Profiles Spec](docs/UNIVERSITY_PROFILES_SPEC.md)
- [Database Schema](docs/DATABASE_SCHEMA.md)
- [UI/UX Spec](docs/UI_UX_SPEC.md)
- [Android Platform Spec](docs/ANDROID_PLATFORM_SPEC.md) & [Windows Platform Spec](docs/WINDOWS_PLATFORM_SPEC.md)
- [Performance Targets](docs/PERFORMANCE_TARGETS.md)
- [Agent Ownership](docs/AGENT_OWNERSHIP.md), [Git Strategy](docs/GIT_STRATEGY.md), [Testing Strategy](docs/TESTING_STRATEGY.md) & [CI/CD Strategy](docs/CI_CD_STRATEGY.md)
- [Security](docs/SECURITY.md), [Open-Source Compliance](docs/OPEN_SOURCE_COMPLIANCE.md) & [Risks & Mitigations](docs/RISKS_AND_MITIGATIONS.md)

## License & Governance

- Licensed under the **Apache License, Version 2.0** — see [LICENSE](LICENSE) and [NOTICE](NOTICE).
- See [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md), [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md), and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
