# Security Policy

## Supported Versions

GradeCore is currently in **Phase 0 (Research, Planning, and Architecture)**. Security fixes will be tracked once the first alpha releases are published.

| Version | Supported |
| ------- | --------- |
| `planning/architecture` (Phase 0) | Design & threat modeling only |
| `0.x` (Alpha / Beta) | Latest minor release |
| `1.0+` (Stable) | Latest minor release |

## Reporting a Vulnerability

Please **do not** report security vulnerabilities through public GitHub issues.

Instead, report vulnerabilities privately via **GitHub Security Advisories** on the official repository:
- https://github.com/SoyGaboXD/GradeCore/security/advisories/new

Include as much of the following as possible:
- Description of the vulnerability and potential impact
- Steps to reproduce or a minimal proof-of-concept (using synthetic/non-private data only)
- Affected component (e.g., `gradecore-engine`, `gradecore-syllabus`, `gradecore-storage`, Tauri capabilities, frontend)
- Suggested mitigation or patch, if known

### Response Expectations

- **Initial acknowledgement:** Within 5 business days.
- **Triage & assessment:** Within 10 business days.
- **Coordinated disclosure:** Once a fix is verified and released.

## Security Architecture

For the full threat model, PDF parsing safeguards, formula AST execution limits, SQLite safety, Tauri capability restrictions, and privacy guarantees, see [docs/SECURITY.md](docs/SECURITY.md).
