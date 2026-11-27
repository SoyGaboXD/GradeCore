# Contributing to GradeCore

Thank you for your interest in contributing to **GradeCore**, an open-source, offline-first academic grade management and simulation application built with Rust, Tauri 2, and React + TypeScript.

> **Current Status:** GradeCore is currently in **Phase 0 (Research, Planning, and Architecture)**. Implementation begins in **Alpha 0.1**.

## Code of Conduct

All contributors and community members are expected to uphold our [Code of Conduct](CODE_OF_CONDUCT.md).

## Licensing

By contributing to GradeCore, you agree that your contributions will be licensed under the **Apache License, Version 2.0** (see [LICENSE](LICENSE)).

- Do **not** submit code copied from GPL, AGPL, proprietary, or unlicensed sources.
- Preserve all upstream copyright notices and license headers when integrating compatible permissive open-source dependencies (MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib).

## How to Contribute

1. **Bug Reports & Feature Requests:** Open an issue with clear reproduction steps or use cases.
2. **University Profiles:** Contribute verified, official university grading profiles (JSON) with citations to official institutional regulations. See [docs/UNIVERSITY_PROFILES_SPEC.md](docs/UNIVERSITY_PROFILES_SPEC.md).
3. **Code & Documentation:**
   - Code and technical documentation are written in **English**.
   - Application UI translations live under `resources/locales/` (initial target language: **Spanish**).
   - Never commit private student data, real personal syllabi, local SQLite databases, `.env` files, or signing keys. Use only synthetic or explicitly redistributable fixtures for tests.

## Development Workflow

1. Fork the repository and branch from `develop` (or the active milestone branch).
2. Follow [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`, `ci:`).
3. Ensure all checks pass before opening a Pull Request:
   - `cargo fmt --all -- --check`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace`
   - `cargo deny check`
   - Frontend lint, typecheck, and unit tests (`pnpm lint && pnpm typecheck && pnpm test`)
4. Keep PRs focused, include unit/property tests for mathematical or parsing logic, and update relevant documentation under `docs/`.

See [docs/GIT_STRATEGY.md](docs/GIT_STRATEGY.md) and [docs/TESTING_STRATEGY.md](docs/TESTING_STRATEGY.md) for full details.
