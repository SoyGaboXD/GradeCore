# GradeCore — CI/CD Strategy (GitHub Actions)

> **Phase 0 Policy:** Workflows are designed here and will be activated starting in **Alpha 0.1**. No automated publishing or credential-bearing release jobs are enabled during Phase 0.

---

## 1. Continuous Integration Workflow (`.github/workflows/ci.yml`)

Triggered on Pull Requests and pushes to `main` / `develop` (with `concurrency: cancel-in-progress: true` on PRs):

1. **`rust-quality` (`ubuntu-latest`):**
   - `cargo fmt --all -- --check`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace` (unit, `proptest`, SQLite migration validation, synthetic syllabus fixtures, university profile golden tests)
2. **`security-and-licenses` (`ubuntu-latest`):**
   - `cargo deny check` (enforces permissive SPDX allowlist, bans GPL/AGPL, checks advisories & duplicates)
   - `cargo audit` (RustSec advisory scan)
   - Frontend: `pnpm audit --prod --audit-level=high`, `osv-scanner`, and `license-checker-rseidelsohn`
3. **`frontend-quality` (`ubuntu-latest`, activated Alpha 0.3+):**
   - `pnpm tsc --noEmit`
   - `pnpm lint`
   - `pnpm test` (Vitest + RTL)
   - `pnpm build` (Vite production build + bundle-size budget check `< 130 KB` gzipped)
4. **`android-debug-build` (`ubuntu-latest`, activated Alpha 0.3+):**
   - `actions/setup-java@v4` (**JDK 17 Temurin**, Gradle cache)
   - `android-actions/setup-android@v3` (`platforms;android-36`, `build-tools;36.0.0`, pinned NDK)
   - `dtolnay/rust-toolchain` (`aarch64-linux-android`, plus `x86_64-linux-android` on `main`)
   - `Swatinem/rust-cache@v2`
   - `cargo tauri android build --debug --target aarch64`
   - **Automated 16 KB Alignment Gate:** Extracts `libgradecore_lib.so` from APK and asserts `llvm-readelf -l` shows `Align 0x4000` (`16384`).
   - Uploads debug APK artifact (7-day retention) for manual QA.
5. **`windows-build-check` (`windows-latest`, activated Alpha 0.7+):**
   - `dtolnay/rust-toolchain` (`x86_64-pc-windows-msvc`)
   - On PRs: `cargo tauri build --debug --no-bundle`
   - On `main`: `cargo tauri build --bundles nsis`

## 2. Draft Release Workflow (`.github/workflows/release.yml`, Future Alpha 0.5+)

Triggered only by SemVer tag (`v*.*.*`) or manual `workflow_dispatch`, gated by a protected GitHub `release` Environment requiring owner approval:
- **Never auto-publishes** to Google Play or Microsoft Store; attaches artifacts to a **GitHub Draft Release** only.
- **Android Job:** Decodes `ANDROID_KEYSTORE_BASE64` into `$RUNNER_TEMP`, builds signed AAB (`--aab --target aarch64`) and per-ABI APK (`--apk --split-per-abi --target aarch64`), verifies 16 KB alignment (`llvm-readelf`), signature (`apksigner verify`), and `< 15 MB` APK size budget, then deletes ephemeral keystore.
- **Windows Job (Alpha 0.7+):** Builds release NSIS installer (and optional MSI), applies optional Authenticode signing, generates `SHA256SUMS.txt`.
