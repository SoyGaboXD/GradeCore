# GradeCore — Performance Targets & Verification Methodology

> **Owner:** Agent 6 — Platform (with input from Agents 2, 4, 5)  
> **Important Notice:** All numbers below are **measurable engineering targets** defined in Phase 0, **not** benchmark results. Actual measurements will be recorded on real hardware starting in Alpha 0.3–0.6.

---

## 1. Measurable Performance Budgets

| Metric | Android Target (`arm64-v8a` mid-range) | Windows 11 x64 Target | Verification Methodology & Tooling |
| :--- | :--- | :--- | :--- |
| **Cold Start (TTID / Interactive)** | `< 1.2 s` | `< 0.8 s` | Android: `adb shell am start -W -n <pkg>/.MainActivity` (`TotalTime`) + Android Studio App Startup Profiler + JS `performance.mark('app-ready')`. Windows: process launch to first IPC-ready paint. |
| **RAM Footprint (Idle / Active)** | `< 90 MB` idle / `< 140 MB` active (Total PSS) | `< 150 MB` Working Set | Android: `adb shell dumpsys meminfo <pkg>` (`TOTAL PSS`, Native Heap, WebView PSS) + Android Studio Memory Profiler. Windows: Windows Performance Recorder (app + WebView2). |
| **Install Package Size** | `< 15 MB` per-ABI APK; `< 12 MB` AAB download | `< 10 MB` NSIS installer | `apkanalyzer apk file-size`, `apkanalyzer apk download-size`, and `cargo bloat --release --crates`. |
| **Frontend Bundle Payload** | `< 130 KB` total gzipped JS+CSS (`< 85 KB` app code) | Shared bundle (`< 130 KB`) | Vite build rollup visualizer (`rollup-plugin-visualizer`) in CI. |
| **PDF Syllabus Parse Latency** | `< 300 ms` p95 (3–10 pp); `< 1.0 s` p95 (25 pp) | `< 150 ms` p95 (3–10 pp) | **Criterion.rs** benchmark suite on synthetic Peruvian syllabus corpus + on-device `std::time::Instant` logs. |
| **SQLite Query Latency** | `< 5 ms` p95 reads; `< 15 ms` p95 writes (WAL) | `< 2 ms` p95 reads; `< 8 ms` p95 writes | **Criterion.rs** seeded with 10 terms, 60 courses, 600 evaluations + `EXPLAIN QUERY PLAN` assertions ensuring zero unindexed full scans. |
| **Grade Simulator Latency** | `< 5 ms` per slider tick (60fps UI) | `< 2 ms` per update | Rust `Instant` + WebView frame-time profiling (`requestAnimationFrame` delta). |
| **Battery & Background Policy** | `0` background wakeups, `0` wake locks, `0` background network | `0%` idle CPU | Zero background services/daemons/polling timers; verified via `adb shell dumpsys batterystats <pkg>` (30-min idle test) & Android Studio Energy Profiler. |

## 2. Architectural Optimization Strategies

1. **Lazy Route & Component Loading:** Heavy screens (`Syllabus Import`, `Statistics`) load via `React.lazy` so initial WebView parse stays minimal.
2. **Off-Main-Thread Work:** PDF parsing runs on a cancellable dedicated blocking worker thread; SQLite operations run via `tauri::async_runtime::spawn_blocking`.
3. **Zero-Runtime Styling & Custom SVG Charts:** Tailwind CSS v4 (0 KB runtime JS) + custom React SVG charts (~2–3 KB) avoid `Recharts` / Emotion / MUI GC churn on low-RAM Android devices.
4. **Bounded SQLite Cache & External PDFs:** `PRAGMA cache_size = -16000` (16 MB cap) and external content-addressed PDFs prevent database bloat and WAL flash wear.
5. **Release Binary Shrinking:** `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`, Android R8 shrinking, and per-ABI APK splits.
