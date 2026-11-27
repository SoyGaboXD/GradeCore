# GradeCore — UI/UX & Android Mobile-First Specification

> **Owner:** Agent 5 — Frontend  
> **Stack:** React 19 + TypeScript + Tailwind CSS v4 (Material Design 3 semantic tokens) + Zustand + Wouter + Custom React SVG Charts  
> **Initial Language:** Spanish (`es-PE` / `es`); i18n-ready for English (`en`).

---

## 1. Mobile-First Design Philosophy

GradeCore is designed **mobile-first for Android ARM64**, never as a shrunken desktop webpage:
- **Material Design 3 Tokens:** Pure CSS variables (`--md-sys-color-*`, `--gc-status-pass/risk/fail`) compiled via Tailwind v4 `@theme` (0 KB JS styling overhead).
- **Theming:** System-default Light/Dark mode (`data-theme`), plus optional **Material You Dynamic Color** on Android 12+ (API 31+) via a lightweight Tauri Kotlin plugin (`get_dynamic_palette()`), falling back gracefully to GradeCore's default MD3 palette on Android <12 and Windows.
- **Native Typography & Numbers:** System `Roboto` (0 KB font payload) with `font-variant-numeric: tabular-nums` on all grades, weights, and credits.
- **Ergonomics:** Minimum `48px × 48px` touch targets, `touch-action: manipulation`, edge-to-edge `env(safe-area-inset-*)` compliance (Android 15+), and `inputMode="decimal"` on text inputs (avoiding Android WebView `type="number"` Spanish comma/decimal bugs).
- **Accessibility:** WCAG 2.1 AA contrast, TalkBack ARIA semantics, status always encoded with **Color + Icon + Label** (never color alone), moderate motion respecting `prefers-reduced-motion`.

## 2. Navigation Architecture & Hardware Back Chain

```mermaid
flowchart TD
    Tabs["Bottom Nav Bar (<600px) / Nav Rail (600-839px) / Drawer (>=840px)"]
    Home["1. Inicio (Home & Summary)"]
    Courses["4. Cursos (Active Term)"]
    Stats["10. Estadísticas"]
    Settings["12. Ajustes"]

    Uni["2. Universidades y Carreras"]
    Terms["3. Ciclos Académicos"]
    History["11. Historial Académico"]
    Detail["5. Detalle de Curso"]
    Entry["6. Registro de Notas (Bottom Sheet)"]
    Import["7. Importación de Sílabos"]
    Review["8. Revisión de Fórmula y Pesos"]
    Sim["9. Simulador Interactivo"]

    Tabs --> Home & Courses & Stats & Settings
    Home --> Uni & History & Detail & Entry
    Uni --> Terms --> Courses
    Courses --> Detail & Entry & Import
    Detail --> Entry & Import & Review & Sim
    Import --> Review --> Detail
```

### Deterministic Android Hardware Back Button Priority
1. Dismiss topmost modal/dialog/bottom sheet (`overlayStack`).
2. Cancel active inline edit (prompting if unsaved changes exist).
3. Pop SPA route history if on a drill-down screen.
4. Navigate from non-Home primary tab to `Inicio` (`/`).
5. On `Inicio`, display 2-second MD3 snackbar *"Presiona atrás nuevamente para salir"*.

## 3. Specification of the 12 Application Screens

1. **Inicio y Resumen Académico (`/`):** Top context switcher pill (`ULima · Ing. Sistemas · 2026-I`), Hero `ProgressRing` (current & projected term GPA), credit/status chips, conditional **At-Risk Alerts** (explicitly labeled as *Proyección*, never official grades), compact active course list, quick-entry FAB.
2. **Universidades y Carreras (`/universities`):** Expandable university cards with scale/rounding badges, nested careers, FAB to add university/career.
3. **Ciclos Académicos (`/careers/:careerId/terms`):** Chronological cycle list (`2026-I`, `2025-II`), status chips, term GPA & credits, set-as-active action.
4. **Lista de Cursos (`/courses`):** Search, sort, filter chips (`Todos`, `En riesgo`, `Pendientes`, `Aprobados`), 1-column mobile cards showing projected avg, status badge, `WeightDistributionBar`, and min-grade-to-pass hint.
5. **Detalle de Curso (`/courses/:courseId`):** Displays all required fields: **projected average**, **academic status**, **recorded evaluations**, **pending evaluations**, **weights**, **accumulated points**, **minimum grade needed to pass**, **quick Simulator button**, and **evaluation formula preview**. Tapping any evaluation opens Screen 6.
6. **Registro de Notas (Modal Bottom Sheet):** Auto-focused `32sp` `inputMode="decimal"` numeric input, live average impact preview, 1-tap *"Pendiente"* / *"No se presentó (0)"* chips, *"Guardar"* and *"Guardar y siguiente"* buttons.
7. **Importación de Sílabos (`/courses/:courseId/import-syllabus`):** Segmented control for **PDF** (Android SAF / desktop file dialog), **Pegar texto**, and **Manual**, with *"Procesamiento 100% local"* privacy badge.
8. **Revisión de Fórmula y Pesos (`/courses/:courseId/formula-review`):** Sticky conflict/validation banners (hard errors block blind save), expandable **Syllabus Provenance** accordion showing page number & verbatim highlighted snippet, editable evaluation tree, live `Suma de pesos: 100%` pill.
9. **Simulador Interactivo (`/courses/:courseId/simulator`):** Distinct `"MODO SIMULACIÓN"` sticky banner (strictly ephemeral, never mutates real SQLite grades), 1-tap goal presets (*Mínimo para aprobar*, *Meta personalizada*, *Peor/Mejor caso*), sliders inset `24dp` from screen edges + numeric inputs, optional lock toggle on recorded grades for substitutorio exploration.
10. **Estadísticas Académicas (`/stats`):** Term vs. Career scope selector, 2×2 KPI grid, Custom SVG `GpaTrendLine`, `GradeDistributionBar`, and status distribution bar.
11. **Historial Académico (`/history`):** Searchable chronological archive grouped by term with cumulative GPA/credits banner and archived course inspection.
12. **Ajustes (`/settings`):** Theme (`Sistema / Claro / Oscuro`), Material You dynamic colors toggle (Android 12+), language (`Español / English`), decimal separator, offline Backup Export/Import, 2-step **Secure Wipe** (`BORRAR`), and Open-Source Licenses viewer.

## 4. Responsive Adaptation (Android Phone → Tablet → Future Windows)

- **Compact (`<600px`, Android Phone):** Bottom Navigation Bar (4 tabs), single-column stack, Modal Bottom Sheets.
- **Medium (`600–839px`, Tablet Portrait):** Left MD3 Navigation Rail (`80px`), 2-column card grids, centered dialogs.
- **Expanded (`>=840px`, Tablet Landscape & Future Windows x64):** Permanent collapsible Navigation Drawer (`240px`), Master-Detail split panes (`Course List` + `Course Detail`; `Syllabus Provenance` + `Editable Tree`), live side-drawer Simulator, full keyboard navigation (`Tab`, `Esc`, `Ctrl+K`).
