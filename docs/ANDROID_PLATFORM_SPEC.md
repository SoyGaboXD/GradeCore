# GradeCore — Android Platform Specification

> **Owner:** Agent 6 — Platform  
> **Priority:** Primary Platform (`aarch64-linux-android` physical devices; `x86_64-linux-android` emulator/testing)  
> **Framework:** Tauri 2 (`tauri-cli 2.12.6` verified locally)

---

## 1. Local Environment Audit & Required Toolchain Pinning

Verified directly on the development workstation during Phase 0:

| Tool / SDK | Verified Local Status | Requirement for Alpha 0.3+ | Action Needed |
| :--- | :--- | :--- | :--- |
| **Rust / Cargo** | `rustc 1.100.0`, `cargo 1.100.0` | Stable + `aarch64-linux-android` + `x86_64-linux-android` | `aarch64-linux-android` already installed; add `x86_64-linux-android` when emulator testing begins |
| **Tauri CLI** | `tauri-cli 2.12.6` | Tauri 2.x matching crate versions | Ready |
| **JDK** | **JDK 26.0.2.1** on PATH; **JDK 17** at `C:\Users\Gabriel\AppData\Local\Programs\jdk-17` | **JDK 17 (Mandatory)** | **Pin `JAVA_HOME` to JDK 17** — Gradle 8.x & Android D8/R8 fail under JDK 26 (`Unsupported class file major version`) |
| **Android SDK** | Installed at `%LOCALAPPDATA%\Android\Sdk` (`android-35`, `36`, `36.1`, `37.0`; `build-tools 35.0.0`, `36.0.0`) | `compileSdk = 36`, `targetSdk = 36` | Set `ANDROID_HOME`; SDK 36 satisfies Google Play post-Aug 2026 target requirement |
| **Android NDK** | **`27.3.13750724`** installed | **NDK r28+** recommended for automatic **16 KB page alignment** | Configure `NDK_HOME` AND enforce `-Wl,-z,max-page-size=16384` in `src-tauri/build.rs`; consider upgrading to NDK r28+ when appropriate, subject to owner installation authorization and compatibility verification |
| **Node.js / pnpm** | **Not found on default PATH** | Node.js LTS + `pnpm` | Owner authorization required to install before Alpha 0.3 frontend development |

## 2. SDK Versions & WebView Baseline

- **`compileSdkVersion` / `targetSdkVersion`:** **API 36 (Android 16)** — required for Google Play submissions/updates post-August 31, 2026.
- **`minSdkVersion`:** **API 26 (Android 8.0 Oreo)** (planned future bump to API 29 once older student device share drops).
  - *Rationale:* Covers budget/hand-me-down Android 8–9 devices used by university students while providing Adaptive Icons, Notification Channels, reliable SAF, and WebView Chromium 138 (supporting modern CSS Grid, `:has()`, ES2023+). Because GradeCore is 100% offline with strict CSP and loads zero remote web content, Chromium 138 on Android 8–9 poses no remote browsing exposure.
- **Process Death Resilience:** Android aggressively reclaims background WebView processes; all grade edits and syllabus drafts persist immediately to SQLite so Activity recreation is lossless.

## 3. Mandatory 16 KB ELF Page Alignment (Android 15+ / Google Play)

Google Play mandates 16 KB ELF page alignment for all `arm64-v8a` `.so` libraries on API 35+:
- Inject in `src-tauri/build.rs` when `TARGET` contains `"android"`:
  - `cargo:rustc-link-arg=-Wl,-z,max-page-size=16384`
  - `cargo:rustc-link-arg=-Wl,-z,common-page-size=16384`
- Set `packaging { jniLibs { useLegacyPackaging = false } }` in `src-tauri/gen/android/app/build.gradle.kts`.
- Verify every release `.so` via `llvm-readelf -l libgradecore_lib.so | grep LOAD` confirming `Align 0x4000` (`16384`) and test on a 16 KB Android 15/16 emulator image.

## 4. Storage Access Framework (SAF) & Minimal Permissions

- **Zero Broad Storage Permissions:** `AndroidManifest.xml` must **never** request `READ_EXTERNAL_STORAGE`, `WRITE_EXTERNAL_STORAGE`, or `MANAGE_EXTERNAL_STORAGE`.
- **Document Picking:** `tauri-plugin-dialog` invokes Android SAF (`ACTION_OPEN_DOCUMENT` for PDF/backup import, `ACTION_CREATE_DOCUMENT` for backup export), returning `content://` URIs.
- **Stream I/O:** `tauri-plugin-fs` streams bytes from `content://` URIs via Android `ContentResolver` into `gradecore-syllabus` (`&[u8]` / `impl Read + Seek`). Avoid `ACTION_OPEN_DOCUMENT_TREE` due to OEM fragmentation.
- **App-Private Storage:** SQLite database, rolling backups, and content-addressed syllabus PDFs live under `app.path().app_local_data_dir()` (`/data/data/<app_id>/files/`), requiring zero runtime permissions.

## 5. Build, Signing & Release Size Optimization

- **Debug:** `cargo tauri android build --debug --target aarch64` (`--target x86_64` for emulator).
- **Release AAB (Google Play):** `cargo tauri android build --aab --target aarch64`.
- **Release APK (Direct/QA):** `cargo tauri android build --apk --split-per-abi --target aarch64`.
- **Signing:** Upload keystore (`*.jks`) and `keystore.properties` are strictly `.gitignore`d and stored outside the repository locally (and in GitHub Environment Secrets in CI release jobs).
- **Size Optimization:** Rust `[profile.release]` uses `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`; Android Gradle release enables R8 (`isMinifyEnabled = true`, `isShrinkResources = true`).
