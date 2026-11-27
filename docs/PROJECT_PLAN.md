# GradeCore — Project Plan

> **Phase:** Phase 0 — Research, Planning, and Architecture  
> **Status:** Planning (No application code implemented yet)  
> **Repository:** https://github.com/SoyGaboXD/GradeCore  
> **License:** Apache License 2.0  

---

## 1. Mission & Vision

**GradeCore** is a free, open-source, offline-first, cross-platform academic grade management, calculation, analysis, and simulation application. Built with **Rust** as its deterministic business core and **Tauri 2 + React + TypeScript** as its shared UI layer, GradeCore empowers university students to model real course syllabi—including nested evaluation trees, custom weighted formulas, drop-lowest rules, substitutory exams, and institutional rounding policies—without cloud lock-in, advertisements, mandatory accounts, or tracking.

## 2. Core Project Identity & Constraints

| Attribute | Definition |
| :--- | :--- |
| **Project Name** | GradeCore |
| **Owner** | SoyGaboXD |
| **License** | Apache License 2.0 |
| **Primary Language** | Rust (all core math, syllabus parsing, academic profiles, and local storage) |
| **Multiplatform Framework** | **Tauri 2** (definitively selected) |
| **Shared UI Layer** | React 19 + TypeScript + Tailwind CSS v4 (Material Design 3 tokens) |
| **Primary Platform** | Android ARM64 (`aarch64-linux-android`) |
| **Secondary Platform** | Windows 11 x64 (`x86_64-pc-windows-msvc`, deferred to Alpha 0.7) |
| **Initial University** | Universidad de Lima (Peru) |
| **Initial UI Language** | Spanish (`es-PE` / `es`), i18n-ready for English (`en`) |
| **Code & Technical Docs Language** | English |
| **Operating Model** | Offline-first, zero mandatory accounts, zero ads, zero mandatory telemetry |

## 3. Scope of Phase 0

Phase 0 establishes the complete technical, architectural, legal, and operational foundation before a single line of application code is written:

1. **Repository Preparation:** Clone official repository, verify Apache 2.0 license and Git history, create local `planning/architecture` branch, expand `.gitignore`, and initialize OSS governance files (`NOTICE`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `THIRD_PARTY_LICENSES.md`).
2. **Open-Source Research:** Audit candidate repositories (`H3rmt/grades`, `nstr-dev/grade-calculator`, `jacksonrakena/gradekeeper`, `bayardlouis470/rust-grade-calculator`, plus Rust formula evaluators) and establish a grounded build-vs-reuse recommendation.
3. **Architecture & Contracts:** Define the 5-crate Rust workspace, Tauri 2 IPC boundary, platform adapters, SQLite relational schema, and shared DTO contracts.
4. **Domain Specifications:** Design `gradecore-engine` (safe AST + exact decimal math + simulator), `gradecore-syllabus` (deterministic PDF/text/formula parser + provenance), and `gradecore-academic` (versioned JSON university profiles starting with Universidad de Lima).
5. **Platform, UX & Quality Engineering:** Specify mobile-first Material Design 3 UI/UX across 12 screens, Android ARM64 & Windows x64 requirements, measurable performance targets, Git workflow, testing strategy, CI/CD, security threat model, and OSS compliance.

**Explicit Non-Goals in Phase 0:** No Rust crate scaffolding, no frontend code, no Alpha 0.1 implementation, no Git push/merge/release, and no unauthorized global tool installations.

## 4. Proposed Repository Structure

```text
GradeCore/
├── crates/
│   ├── gradecore-common/       # Shared IDs (UUIDv7), Decimal serde, SourceCitation, common DTOs
│   ├── gradecore-engine/       # Pure Rust AST, formula parser, validator, evaluator, simulator
│   ├── gradecore-syllabus/     # Deterministic PDF/text/formula extractor + provenance + guardrails
│   ├── gradecore-academic/     # University profile loader/validator, standing & GPA policies
│   └── gradecore-storage/      # SQLite (rusqlite), migrations, external PDF store, backup/export
├── src/                        # React + TypeScript shared UI (mobile-first MD3)
│   ├── components/             # Reusable MD3 primitives & custom SVG charts
│   ├── features/               # Feature modules (courses, grades, simulator, syllabus, stats)
│   ├── screens/                # 12 primary application screens
│   ├── services/               # Typed Tauri IPC clients & PlatformAdapter
│   ├── store/                  # Minimal Zustand stores (context, simulator, UI)
│   ├── i18n/                   # Typed Spanish/English dictionaries
│   ├── styles/                 # Tailwind v4 + MD3 semantic CSS tokens
│   └── types/                  # TypeScript IPC contract types mirroring Rust DTOs
├── src-tauri/                  # Tauri 2 native host (Android ARM64 + future Windows x64)
│   ├── src/
│   │   ├── commands/           # Thin IPC command handlers delegating to core crates
│   │   └── platform/           # android.rs & desktop.rs adapters
│   └── capabilities/           # Minimal split permissions (default, mobile, desktop)
├── resources/
│   ├── universities/           # Versioned official university JSON profiles (e.g., pe-ulima.json)
│   ├── schemas/                # JSON Schema Draft 2020-12 definitions
│   ├── templates/              # Optional reusable syllabus formula templates
│   └── locales/                # Externalized locale metadata
├── tests/
│   ├── fixtures/               # Synthetic / anonymized test syllabi & profile golden fixtures
│   └── integration/            # Cross-crate integration tests
├── docs/                       # Phase 0 architectural & engineering specifications (21 docs)
├── scripts/                    # Verification & release helper scripts
├── .github/
│   ├── workflows/              # CI/CD pipelines (added in Alpha 0.1+)
│   └── ISSUE_TEMPLATE/
├── Cargo.toml                  # Rust workspace manifest (created in Alpha 0.1)
├── README.md
├── LICENSE
├── NOTICE
├── THIRD_PARTY_LICENSES.md
├── CONTRIBUTING.md
├── SECURITY.md
└── CODE_OF_CONDUCT.md
```

## 5. Success Criteria for Phase 0 Sign-Off

- All 21 mandatory specification documents in `docs/` are complete, consistent, and grounded in verified evidence.
- All unverified institutional rules (specifically Universidad de Lima intranet-restricted RGE articles) are explicitly flagged rather than guessed.
- Local development environment gaps (Node.js/pnpm, JDK 17 pinning, Android NDK 16 KB page alignment) are documented with exact remediation steps.
- Repository remains cleanly on local branch `planning/architecture` with `main` untouched and no remote pushes performed.
