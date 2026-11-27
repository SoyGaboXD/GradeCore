# GradeCore — Git Strategy & Release Workflow

> **Status:** Phase 0 Planning (Only `planning/architecture` is created locally during Phase 0; `main` remains untouched.)

---

## 1. Branch Topology

| Branch | Purpose | Lifetime | Protection / Merge Policy |
| :--- | :--- | :--- | :--- |
| `main` | Stable, releasable codebase | Permanent | Protected: PR required, CI green, no force push, no direct commits |
| `develop` | Integration branch for active milestones | Permanent (created in Alpha 0.1) | PR from agent/feature branches, CI green |
| `planning/architecture` | Phase 0 research, architecture & specs | Phase 0 | Reviewed & merged to `main` only with owner approval |
| `agent/core-engine` | Agent 1 (`gradecore-engine`) | Milestone-scoped | Squash/rebase PR into `develop` |
| `agent/syllabus-engine` | Agent 2 (`gradecore-syllabus`) | Milestone-scoped | Squash/rebase PR into `develop` |
| `agent/academic-data` | Agent 3 (`gradecore-academic`, profiles) | Milestone-scoped | Squash/rebase PR into `develop` |
| `agent/storage` | Agent 4 (`gradecore-storage`) | Milestone-scoped | Squash/rebase PR into `develop` |
| `agent/frontend` | Agent 5 (`src/`) | Milestone-scoped | Squash/rebase PR into `develop` |
| `agent/platform` | Agent 6 (`src-tauri/`, CI/CD) | Milestone-scoped | Squash/rebase PR into `develop` |

## 2. Independent Git Worktrees Evaluation

For parallel multi-agent development starting in Alpha 0.1, **Git worktrees** (`git worktree add ../GradeCore-engine agent/core-engine`) are strongly recommended:
- **Advantages:** Each agent compiles and tests independently without stashing, branch-switching conflicts, or invalidating another agent's working tree. Shared `.git` object store avoids duplicating repo history.
- **Caveat:** Share Cargo's build cache carefully (`CARGO_TARGET_DIR` per worktree to prevent Cargo lock contention during parallel `cargo test` runs).
- **Cleanup:** Remove worktrees (`git worktree remove`) once a milestone branch merges into `develop`.

## 3. Commit Conventions

Follow [Conventional Commits 1.0.0](https://www.conventionalcommits.org/):
- Format: `<type>(<scope>): <imperative summary>`
- Allowed types: `feat`, `fix`, `docs`, `refactor`, `test`, `perf`, `build`, `ci`, `chore`.
- Scopes: `engine`, `syllabus`, `academic`, `storage`, `ui`, `android`, `windows`, `ci`, `docs`, `deps`.
- Examples: `feat(engine): add DropExtremes AST evaluator with trace`, `docs(architecture): add Phase 0 specs`.

## 4. Pull Requests, Code Review & Conflict Resolution

1. **PR Requirements:** Linked milestone/issue, passing CI checks, unit/property tests for math/parsing logic, no private data or secrets.
2. **Code Review:** Main Orchestrator reviews cross-crate contracts (`gradecore-common`, `docs/CONTRACTS.md`), security boundaries, and license compliance.
3. **Conflict Resolution:** Rebase agent branches onto `develop` (`git pull --rebase origin develop`) before merging; never force-push shared branches (`main`, `develop`).

## 5. Semantic Versioning, Tags & GitHub Releases

- Follow **SemVer 2.0.0**: `v0.1.0-alpha.1` through `v0.9.0-rc.1`, culminating in `v1.0.0`.
- Annotated Git tags (`git tag -a v0.5.0-alpha.1 -m "..."`) trigger the **Draft** GitHub Release workflow.
- Releases attach signed ARM64 APK/AAB (Android), NSIS installer (Windows, Alpha 0.7+), `SHA256SUMS.txt`, and changelog—published manually by the owner after verification.
