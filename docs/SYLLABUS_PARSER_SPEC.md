# GradeCore Syllabus Engine — Specification

> **Crate:** `crates/gradecore-syllabus`  
> **Owner:** Agent 2 — Syllabus Engine  
> **Policy:** 100% offline deterministic extraction first; strict provenance citations; never invent missing data; mandatory user review before saving.

---

## 1. PDF Extraction Library Selection

Evaluated for **Android ARM64 (`aarch64-linux-android`)** and **Windows x64 (`x86_64-pc-windows-msvc`)**:

| Library | License | Build Type | Spanish UTF-8 / CID / ToUnicode | Layout / Table BBoxes | ARM64 Size | Decision |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **`pdf_oxide`** | MIT OR Apache-2.0 | Pure Rust | **Strong** (full CID/ToUnicode CMap) | **Strong** (span bboxes + XY-Cut) | ~2–3 MB | **Primary (Phase 1 Default)** |
| **`oxidize-pdf`** | MIT / Apache-2.0 | Pure Rust | Good | Strong (chunk bboxes + vector lines) | ~1.5–3 MB | **Pure-Rust Fallback** |
| **`pdfium-render`** | MIT/Apache-2.0 + BSD-3 | Native C++ (`.so`/`.dll`) | Gold standard | Gold standard | ~12–15 MB slim | **Optional Phase 2+ Escalation** |
| **`lopdf`** | MIT | Pure Rust | Low-level only | None | ~0.5–1 MB | Rejected as primary |
| **`pdf-extract`** | MIT | Pure Rust | Fails on Word/CID Spanish accents | Scrambles multi-column tables | ~1–1.5 MB | Rejected as primary |
| **`mupdf`** | **AGPL-3.0** | Native C/NDK | Excellent | Excellent | ~5–12 MB | **Permanently Excluded (License)** |

All PDF parsing is abstracted behind a `PdfExtractor` trait so backends can be swapped without touching extraction rules.

## 2. Deterministic Extraction Pipeline

```mermaid
flowchart TD
    In["Input: PDF bytes / Pasted Text / Manual Formula"]
    S0["Stage 0: Security & Resource Preflight\n(25 MB max, 100 pp max, 50 MB decomp cap, 10s timeout)"]
    S1["Stage 1: Input Adapters -> RawDocument\n(PdfAdapter | PlainTextAdapter | ManualFormulaAdapter\nFuture: DocxAdapter | OcrAdapter)"]
    S2["Stage 2: Structural Reconstruction\n(Unicode NFC, Line/Column Clustering, Table Grid, Section Segmentation)"]
    S3["Stage 3: Deterministic Extractors\n(Metadata, Evaluation Table, Formula Lexer/AST, Special Rules)"]
    S4["Stage 4: Cross-Validation & Conflict Detection\n(Weight Sum, Table vs Formula Diff, Symbol Audit, Scale Coherence)"]
    Out["SyllabusDraft (with SourceCitations & ExtractionConflicts)\n-> Mandatory User Review UI -> ConfirmedSyllabus"]

    In --> S0 --> S1 --> S2 --> S3 --> S4 --> Out
```

## 3. Supported Inputs (Phase 1 & Future Extensions)

- **Phase 1 (Required):**
  1. **PDF Files (`PdfAdapter`):** Extracts `TextSpan`s with normalized top-left `[0.0..1.0]` bounding boxes. If extracted text `< 50` non-whitespace chars (or `< 20 chars/page` with raster images), emits `ExtractionWarning::LikelyScannedPdf`.
  2. **Pasted Plain Text (`PlainTextAdapter`):** Preserves exact UTF-8 `Range<usize>` character spans for provenance highlighting; handles tab/multi-space tables.
  3. **Manual Formula Entry (`ManualFormulaAdapter`):** Parses user formula directly into `FormulaNode` AST and generates stub evaluation rows marked `UserProvided`.
- **Future Extensions (Trait-Ready, Not Implemented in Phase 1):**
  - **DOCX (`DocxAdapter`):** Streaming `zip` + `quick-xml` (MIT/Apache-2.0, zero C++ deps, ZIP-bomb bounded).
  - **Local OCR (`OcrBackend` trait):** Android ML Kit Text Recognition v2 (primary on Android), Windows WinRT `OcrEngine` (primary on Windows), `ocrs` pure Rust (offline fallback); Tesseract excluded due to C++/NDK/DLL complexity.
  - **Optional AI Refiner (`AiRefiner` trait):** Strictly disabled by default and opt-in; may only propose values for `Missing`/`Ambiguous` fields with verified verbatim source citations and mandatory deterministic validation + user approval.

## 4. Target Metadata, Provenance & Conflict Detection

### 4.1 Strict "Never Invent Missing Data" Invariant
Every extracted field uses `ExtractionStatus<T>`: `Found { value, citations }`, `Ambiguous { candidates }`, or `Missing { reason }`. The parser **never** silently defaults missing passing grades, credits, scales, or weights, and **never** auto-normalizes weights that do not sum to 100%.

### 4.2 Provenance (`SourceCitation`)
Every extracted value (university, career, course name/code, credits, term, evaluations, weights, formula, special rules, passing conditions) attaches one or more `SourceCitation` records:
- `source_kind` (`Pdf | PlainText | ManualFormula | Docx | Ocr`)
- `page_number: Option<u32>` (1-indexed)
- `bounding_box: Option<NormalizedRect>` (`[0.0..1.0]` top-left normalized)
- `char_range: Option<Range<usize>>`
- `verbatim_snippet: String` (<= 240 chars)
- `extractor_rule_id: &'static str`
- `confidence: ConfidenceLevel` (`High | Medium | Low | AiSuggested | UserConfirmed`)

### 4.3 Stage 4 Conflict Detection
Emits `Vec<ExtractionConflict>` with competing `SourceCitation`s:
1. **Table-vs-Formula Weight Mismatch (`Error`)**
2. **Weight Sum Deviation != 100% (`Error`)**
3. **Symbol Set Divergence between table and formula (`Error`)**
4. **Scale / Passing Grade Incoherence (`Error`)**
5. **Multiple Competing Formulas (`Error`)**
6. **Duplicate / Conflicting Metadata (`Warning`)**

## 5. Stage 0 Security & Resource Guardrails

| Guardrail | Default Limit | Enforcement |
| :--- | :--- | :--- |
| Max input size | 25 MB (PDF/DOCX); 512 KB (text) | Checked before loading into RAM |
| Max page count | 100 pages | Checked on PDF catalog/page-tree load |
| Decompression bomb cap | 50 MB total / 100:1 ratio | Bounded `Read::take()` wrapper |
| Object graph limits | 100,000 objects; depth 64; cycle detection | Preflight & parser guards |
| Timeout & isolation | 10s wall-clock; dedicated worker thread | `AtomicBool` cancellation token; never blocks UI thread |
| Zero code execution | No JS/V8, no XFA, no external URI/DTD fetches | Structural guarantee in pure Rust |
