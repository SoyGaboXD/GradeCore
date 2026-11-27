import React, { useCallback, useEffect, useState } from "react";
import {
  BookOpen,
  Calculator,
  ChevronLeft,
  FileUp,
  Home,
  Moon,
  Plus,
  Settings,
  Sun,
  Trash2,
} from "lucide-react";
import { ProgressRing, WeightDistributionBar } from "./components/Charts";
import { api } from "./services/api";
import type {
  BootstrapPayload,
  CourseDashboard,
  EvaluationInput,
  SimulationReport,
  SyllabusDraft,
} from "./types/api";
import {
  formatFeasibilityEs,
  normalizeDecimalInput,
  sumWeights,
} from "./utils/format";

type View =
  | { name: "home" }
  | { name: "terms" }
  | { name: "course"; courseId: string }
  | { name: "simulator"; courseId: string }
  | { name: "add_course" }
  | { name: "settings" };

interface EditableEval {
  code: string;
  label: string;
  weight_pct: string;
  provenance_page: number | null;
  provenance_snippet: string | null;
}

const DEFAULT_EVALS: EditableEval[] = [
  { code: "EC1", label: "Evaluación Continua 1", weight_pct: "25", provenance_page: null, provenance_snippet: null },
  { code: "EC2", label: "Evaluación Continua 2", weight_pct: "25", provenance_page: null, provenance_snippet: null },
  { code: "EP", label: "Examen Parcial", weight_pct: "25", provenance_page: null, provenance_snippet: null },
  { code: "EF", label: "Examen Final", weight_pct: "25", provenance_page: null, provenance_snippet: null },
];

export const App: React.FC = () => {
  const [theme, setTheme] = useState<"light" | "dark">(() =>
    window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light",
  );
  const [data, setData] = useState<BootstrapPayload | null>(null);
  const [view, setView] = useState<View>({ name: "home" });
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  // New term form
  const [newTermCode, setNewTermCode] = useState("2026-2");
  const [newTermName, setNewTermName] = useState("Ciclo 2026-2");

  // Add course / Syllabus import state
  const [importMode, setImportMode] = useState<"manual" | "pdf" | "text" | "formula">("manual");
  const [courseName, setCourseName] = useState("");
  const [courseCode, setCourseCode] = useState("");
  const [courseCredits, setCourseCredits] = useState("4");
  const [rawFormula, setRawFormula] = useState<string | null>(null);
  const [pasteText, setPasteText] = useState("");
  const [formulaInput, setFormulaInput] = useState("PF = 0.25*EC1 + 0.25*EC2 + 0.25*EP + 0.25*EF");
  const [draft, setDraft] = useState<SyllabusDraft | null>(null);
  const [pendingPdf, setPendingPdf] = useState<{ filename: string; bytes: number[]; pageCount: number | null } | null>(null);
  const [evals, setEvals] = useState<EditableEval[]>(DEFAULT_EVALS);

  // Grade entry modal state
  const [editingEval, setEditingEval] = useState<{
    id: string;
    label: string;
    status: string;
    score: string;
  } | null>(null);

  // Simulator state (ephemeral, never mutates real SQLite grades)
  const [simOverrides, setSimOverrides] = useState<Record<string, string>>({});
  const [simTarget, setSimTarget] = useState("15");
  const [simResult, setSimResult] = useState<SimulationReport | null>(null);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
  }, [theme]);

  const reload = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      const payload = await api.bootstrapState();
      setData(payload);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }, []);

  useEffect(() => {
    void reload();
  }, [reload]);

  const activeCourse: CourseDashboard | undefined =
    view.name === "course" || view.name === "simulator"
      ? data?.courses.find((c) => c.data.course.id === view.courseId)
      : undefined;

  const applyDraftToForm = (d: SyllabusDraft) => {
    setDraft(d);
    if (d.course_name) setCourseName(d.course_name);
    if (d.course_code) setCourseCode(d.course_code);
    if (d.credits) setCourseCredits(d.credits);
    if (d.raw_formula) setRawFormula(d.raw_formula);
    if (d.evaluations.length > 0) {
      setEvals(
        d.evaluations.map((ev) => ({
          code: ev.code,
          label: ev.label,
          weight_pct: ev.weight_pct ?? "",
          provenance_page: ev.citation.page_number,
          provenance_snippet: ev.citation.verbatim_snippet,
        })),
      );
    }
  };

  const handlePickPdf = async () => {
    setError(null);
    setBusy(true);
    try {
      const res = await api.pickAndParsePdfSyllabus();
      if (res) {
        setPendingPdf({
          filename: res.filename,
          bytes: res.bytes,
          pageCount: res.draft.page_count,
        });
        applyDraftToForm(res.draft);
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleParseText = async () => {
    setError(null);
    setBusy(true);
    try {
      const d = await api.parseSyllabusText(pasteText);
      applyDraftToForm(d);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleParseFormula = async () => {
    setError(null);
    setBusy(true);
    try {
      const d = await api.parseSyllabusFormula(formulaInput);
      applyDraftToForm(d);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleCreateCourse = async () => {
    if (!data) return;
    if (!courseName.trim()) {
      setError("Ingresa el nombre del curso.");
      return;
    }
    const weightTotal = sumWeights(evals.map((e) => e.weight_pct));
    if (Math.abs(weightTotal - 100) > 0.05) {
      setError(`Los porcentajes suman ${weightTotal.toFixed(2)}% y deben sumar 100%.`);
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const payloadEvals: EvaluationInput[] = evals.map((e) => ({
        code: e.code.trim() || "EV",
        label: e.label.trim() || e.code.trim() || "Evaluación",
        weight_pct: normalizeDecimalInput(e.weight_pct),
        provenance_page: e.provenance_page,
        provenance_snippet: e.provenance_snippet,
      }));
      const created = await api.createCourse({
        term_id: data.active_term.id,
        code: courseCode.trim(),
        name: courseName.trim(),
        credits: normalizeDecimalInput(courseCredits) || "4",
        formula_text: rawFormula,
        evaluations: payloadEvals,
      });
      if (pendingPdf) {
        await api.storeCourseSyllabusPdf(
          created.data.course.id,
          pendingPdf.filename,
          pendingPdf.bytes,
          pendingPdf.pageCount,
        );
      }
      setCourseName("");
      setCourseCode("");
      setDraft(null);
      setPendingPdf(null);
      setEvals(DEFAULT_EVALS);
      await reload();
      setView({ name: "course", courseId: created.data.course.id });
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleSaveGrade = async () => {
    if (!editingEval) return;
    setBusy(true);
    setError(null);
    try {
      await api.setEvaluationGrade({
        evaluation_id: editingEval.id,
        status: editingEval.status,
        score:
          editingEval.status === "recorded"
            ? normalizeDecimalInput(editingEval.score)
            : null,
      });
      setEditingEval(null);
      await reload();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const runSimulation = useCallback(
    async (courseId: string, overrides: Record<string, string>, target: string) => {
      try {
        const rep = await api.simulateCourseWhatIf({
          course_id: courseId,
          overrides,
          custom_target: target.trim() ? normalizeDecimalInput(target) : null,
        });
        setSimResult(rep);
      } catch (e) {
        setError(String(e));
      }
    },
    [],
  );

  const openSimulator = (course: CourseDashboard) => {
    const initial: Record<string, string> = {};
    for (const ev of course.data.evaluations) {
      if (ev.grade_status === "pending") {
        initial[ev.code] = "";
      }
    }
    setSimOverrides(initial);
    setSimResult(course.simulation);
    setView({ name: "simulator", courseId: course.data.course.id });
  };

  const handleCreateTerm = async () => {
    if (!data || data.careers.length === 0) return;
    setBusy(true);
    setError(null);
    try {
      await api.createTerm(
        data.careers[0].id,
        newTermCode.trim(),
        newTermName.trim(),
        true,
      );
      await reload();
      setView({ name: "home" });
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleExportJson = async () => {
    try {
      const json = await api.exportBackupJson();
      await navigator.clipboard?.writeText(json);
      setError("Respaldo JSON copiado al portapapeles (100% local).");
    } catch (e) {
      setError(String(e));
    }
  };

  const weightTotal = sumWeights(evals.map((e) => e.weight_pct));

  return (
    <div className="min-h-[100dvh] flex flex-col max-w-xl mx-auto">
      {/* Top App Bar */}
      <header
        className="sticky top-0 z-20 flex items-center justify-between px-4 py-3 border-b"
        style={{
          backgroundColor: "var(--md-sys-color-surface-container)",
          borderColor: "var(--md-sys-color-outline)",
          paddingTop: "max(0.75rem, env(safe-area-inset-top))",
        }}
      >
        <div className="flex items-center gap-2">
          {view.name !== "home" && (
            <button
              type="button"
              onClick={() =>
                setView(
                  view.name === "simulator"
                    ? { name: "course", courseId: view.courseId }
                    : { name: "home" },
                )
              }
              className="min-h-12 min-w-12 flex items-center justify-center rounded-full"
              aria-label="Volver"
            >
              <ChevronLeft size={22} />
            </button>
          )}
          <div>
            <h1 className="text-lg font-bold leading-tight">GradeCore</h1>
            {data && (
              <button
                type="button"
                onClick={() => setView({ name: "terms" })}
                className="text-xs opacity-75 underline"
              >
                {data.universities[0]?.short_name ?? "ULima"} · {data.active_term.name}
              </button>
            )}
          </div>
        </div>
        <button
          type="button"
          onClick={() => setTheme(theme === "light" ? "dark" : "light")}
          className="min-h-12 min-w-12 flex items-center justify-center rounded-full"
          aria-label="Cambiar tema"
        >
          {theme === "light" ? <Moon size={20} /> : <Sun size={20} />}
        </button>
      </header>

      {error && (
        <div
          className="mx-4 mt-3 p-3 rounded-xl text-sm border"
          style={{
            backgroundColor: "var(--md-sys-color-surface-container-high)",
            borderColor: "var(--gc-status-risk)",
          }}
        >
          {error}
        </div>
      )}

      {/* Main Content */}
      <main className="flex-1 p-4 pb-24 space-y-4">
        {!data && busy && <p className="text-sm opacity-70">Cargando base de datos local…</p>}

        {/* HOME SCREEN */}
        {data && view.name === "home" && (
          <>
            <section
              className="rounded-2xl p-4 border flex items-center justify-between gap-4"
              style={{
                backgroundColor: "var(--md-sys-color-surface-container)",
                borderColor: "var(--md-sys-color-outline)",
              }}
            >
              <div>
                <p className="text-xs uppercase tracking-wide opacity-70">
                  Promedio Ponderado del Ciclo
                </p>
                <p className="tabular-nums text-3xl font-bold mt-1">
                  {data.term_gpa.current_average ?? "--"}
                </p>
                <p className="text-xs opacity-75 mt-1">
                  Proyectado: {data.term_gpa.projected_average ?? "--"} · Créditos:{" "}
                  {data.term_gpa.counted_credits_projected}
                </p>
              </div>
              <ProgressRing
                value={Number.parseFloat(data.term_gpa.current_average ?? "0")}
                max={20}
                label={data.term_gpa.current_average ?? "--"}
                sublabel="/ 20"
              />
            </section>

            <div className="flex items-center justify-between">
              <h2 className="font-semibold text-base">Cursos ({data.courses.length})</h2>
              <button
                type="button"
                onClick={() => setView({ name: "add_course" })}
                className="min-h-12 px-4 rounded-full font-medium text-sm flex items-center gap-2"
                style={{
                  backgroundColor: "var(--md-sys-color-primary)",
                  color: "var(--md-sys-color-on-primary)",
                }}
              >
                <Plus size={18} /> Nuevo curso / Sílabo
              </button>
            </div>

            {data.courses.length === 0 ? (
              <div
                className="rounded-2xl p-6 text-center border space-y-2"
                style={{
                  backgroundColor: "var(--md-sys-color-surface-container)",
                  borderColor: "var(--md-sys-color-outline)",
                }}
              >
                <p className="font-medium">Aún no tienes cursos en {data.active_term.name}</p>
                <p className="text-xs opacity-75">
                  Agrega un curso manualmente o importa tu sílabo PDF de forma 100% offline.
                </p>
              </div>
            ) : (
              <div className="space-y-3">
                {data.courses.map((item) => {
                  const feas = formatFeasibilityEs(item.simulation.min_grade_to_pass);
                  return (
                    <button
                      key={item.data.course.id}
                      type="button"
                      onClick={() =>
                        setView({ name: "course", courseId: item.data.course.id })
                      }
                      className="w-full text-left rounded-2xl p-4 border space-y-2"
                      style={{
                        backgroundColor: "var(--md-sys-color-surface-container)",
                        borderColor: "var(--md-sys-color-outline)",
                      }}
                    >
                      <div className="flex items-start justify-between gap-2">
                        <div>
                          <p className="font-semibold">{item.data.course.name}</p>
                          <p className="text-xs opacity-70">
                            {item.data.course.code || "Sin código"} ·{" "}
                            {item.data.course.credits} cr.
                          </p>
                        </div>
                        <span className="tabular-nums text-xl font-bold">
                          {item.simulation.current_average ?? "--"}
                        </span>
                      </div>
                      <WeightDistributionBar
                        evaluatedPct={Number.parseFloat(item.simulation.evaluated_pct)}
                      />
                      <div className="flex items-center justify-between text-xs">
                        <span className="opacity-75">
                          {item.simulation.evaluated_pct}% evaluado
                        </span>
                        <span
                          className="font-medium"
                          style={{
                            color:
                              feas.tone === "pass"
                                ? "var(--gc-status-pass)"
                                : feas.tone === "fail"
                                  ? "var(--gc-status-fail)"
                                  : "var(--gc-status-risk)",
                          }}
                        >
                          {feas.badge}
                        </span>
                      </div>
                    </button>
                  );
                })}
              </div>
            )}
          </>
        )}

        {/* TERMS MANAGEMENT */}
        {data && view.name === "terms" && (
          <section className="space-y-4">
            <h2 className="font-bold text-lg">Ciclos Académicos</h2>
            <div className="space-y-2">
              {data.terms.map((t) => (
                <button
                  key={t.id}
                  type="button"
                  onClick={async () => {
                    await api.setActiveTerm(t.id);
                    await reload();
                    setView({ name: "home" });
                  }}
                  className="w-full text-left rounded-xl p-4 border flex items-center justify-between"
                  style={{
                    backgroundColor: "var(--md-sys-color-surface-container)",
                    borderColor: t.is_current
                      ? "var(--md-sys-color-primary)"
                      : "var(--md-sys-color-outline)",
                  }}
                >
                  <div>
                    <p className="font-semibold">{t.name}</p>
                    <p className="text-xs opacity-70">{t.code}</p>
                  </div>
                  {t.is_current && (
                    <span
                      className="text-xs px-2 py-1 rounded-full font-medium"
                      style={{
                        backgroundColor: "var(--md-sys-color-primary-container)",
                        color: "var(--md-sys-color-on-primary-container)",
                      }}
                    >
                      Actual
                    </span>
                  )}
                </button>
              ))}
            </div>

            <div
              className="rounded-2xl p-4 border space-y-3"
              style={{
                backgroundColor: "var(--md-sys-color-surface-container)",
                borderColor: "var(--md-sys-color-outline)",
              }}
            >
              <h3 className="font-semibold text-sm">Crear nuevo ciclo</h3>
              <input
                value={newTermCode}
                onChange={(e) => setNewTermCode(e.target.value)}
                placeholder="Código (ej. 2026-2)"
                className="w-full min-h-12 px-3 rounded-xl border bg-transparent"
              />
              <input
                value={newTermName}
                onChange={(e) => setNewTermName(e.target.value)}
                placeholder="Nombre (ej. Ciclo 2026-2)"
                className="w-full min-h-12 px-3 rounded-xl border bg-transparent"
              />
              <button
                type="button"
                onClick={handleCreateTerm}
                className="w-full min-h-12 rounded-xl font-medium"
                style={{
                  backgroundColor: "var(--md-sys-color-primary)",
                  color: "var(--md-sys-color-on-primary)",
                }}
              >
                Guardar ciclo
              </button>
            </div>
          </section>
        )}

        {/* ADD COURSE & SYLLABUS IMPORT */}
        {data && view.name === "add_course" && (
          <section className="space-y-4">
            <h2 className="font-bold text-lg">Nuevo Curso / Importar Sílabo</h2>
            <div className="grid grid-cols-4 gap-2 text-xs">
              {(["manual", "pdf", "text", "formula"] as const).map((m) => (
                <button
                  key={m}
                  type="button"
                  onClick={() => setImportMode(m)}
                  className="min-h-12 rounded-xl border font-medium capitalize"
                  style={{
                    backgroundColor:
                      importMode === m
                        ? "var(--md-sys-color-primary-container)"
                        : "var(--md-sys-color-surface-container)",
                    color:
                      importMode === m
                        ? "var(--md-sys-color-on-primary-container)"
                        : "inherit",
                  }}
                >
                  {m === "pdf" ? "PDF" : m === "text" ? "Texto" : m === "formula" ? "Fórmula" : "Manual"}
                </button>
              ))}
            </div>

            {importMode === "pdf" && (
              <div
                className="rounded-2xl p-4 border space-y-3 text-center"
                style={{
                  backgroundColor: "var(--md-sys-color-surface-container)",
                  borderColor: "var(--md-sys-color-outline)",
                }}
              >
                <FileUp className="mx-auto" size={28} />
                <p className="text-xs opacity-75">
                  Procesamiento 100% local en tu dispositivo. Selecciona el sílabo PDF:
                </p>
                <button
                  type="button"
                  onClick={handlePickPdf}
                  className="w-full min-h-12 rounded-xl font-medium"
                  style={{
                    backgroundColor: "var(--md-sys-color-primary)",
                    color: "var(--md-sys-color-on-primary)",
                  }}
                >
                  Seleccionar PDF del dispositivo
                </button>
                {pendingPdf && (
                  <p className="text-xs font-medium">Archivo: {pendingPdf.filename}</p>
                )}
              </div>
            )}

            {importMode === "text" && (
              <div className="space-y-2">
                <textarea
                  rows={5}
                  value={pasteText}
                  onChange={(e) => setPasteText(e.target.value)}
                  placeholder="Pega aquí la sección de evaluación del sílabo (ej. EC1 25%, EP 25%, EF 25%...)"
                  className="w-full p-3 rounded-xl border bg-transparent text-sm"
                />
                <button
                  type="button"
                  onClick={handleParseText}
                  className="w-full min-h-12 rounded-xl font-medium"
                  style={{
                    backgroundColor: "var(--md-sys-color-primary)",
                    color: "var(--md-sys-color-on-primary)",
                  }}
                >
                  Extraer evaluaciones
                </button>
              </div>
            )}

            {importMode === "formula" && (
              <div className="space-y-2">
                <input
                  value={formulaInput}
                  onChange={(e) => setFormulaInput(e.target.value)}
                  className="w-full min-h-12 px-3 rounded-xl border bg-transparent text-sm font-mono"
                />
                <button
                  type="button"
                  onClick={handleParseFormula}
                  className="w-full min-h-12 rounded-xl font-medium"
                  style={{
                    backgroundColor: "var(--md-sys-color-primary)",
                    color: "var(--md-sys-color-on-primary)",
                  }}
                >
                  Analizar fórmula
                </button>
              </div>
            )}

            {draft && (draft.conflicts.length > 0 || draft.warnings.length > 0) && (
              <div
                className="rounded-xl p-3 border text-xs space-y-1"
                style={{ borderColor: "var(--gc-status-risk)" }}
              >
                {draft.conflicts.map((c, idx) => (
                  <p key={idx} className="font-medium">
                    ⚠ {c.message}
                  </p>
                ))}
                {draft.warnings.map((w, idx) => (
                  <p key={idx} className="opacity-80">
                    ℹ {w}
                  </p>
                ))}
              </div>
            )}

            <div className="space-y-2">
              <input
                value={courseName}
                onChange={(e) => setCourseName(e.target.value)}
                placeholder="Nombre del curso (ej. Cálculo II)"
                className="w-full min-h-12 px-3 rounded-xl border bg-transparent"
              />
              <div className="grid grid-cols-2 gap-2">
                <input
                  value={courseCode}
                  onChange={(e) => setCourseCode(e.target.value)}
                  placeholder="Código (opcional)"
                  className="min-h-12 px-3 rounded-xl border bg-transparent"
                />
                <input
                  type="text"
                  inputMode="decimal"
                  value={courseCredits}
                  onChange={(e) => setCourseCredits(e.target.value)}
                  placeholder="Créditos"
                  className="min-h-12 px-3 rounded-xl border bg-transparent tabular-nums"
                />
              </div>
            </div>

            <div className="space-y-2">
              <div className="flex items-center justify-between">
                <h3 className="font-semibold text-sm">Evaluaciones y Pesos (%)</h3>
                <span
                  className="text-xs font-bold tabular-nums"
                  style={{
                    color:
                      Math.abs(weightTotal - 100) < 0.05
                        ? "var(--gc-status-pass)"
                        : "var(--gc-status-fail)",
                  }}
                >
                  Total: {weightTotal.toFixed(1)}%
                </span>
              </div>
              {evals.map((ev, idx) => (
                <div key={idx} className="space-y-1">
                  <div className="grid grid-cols-12 gap-2">
                    <input
                      value={ev.code}
                      onChange={(e) => {
                        const copy = [...evals];
                        copy[idx] = { ...copy[idx], code: e.target.value };
                        setEvals(copy);
                      }}
                      placeholder="Cód"
                      className="col-span-3 min-h-12 px-2 rounded-xl border bg-transparent text-xs"
                    />
                    <input
                      value={ev.label}
                      onChange={(e) => {
                        const copy = [...evals];
                        copy[idx] = { ...copy[idx], label: e.target.value };
                        setEvals(copy);
                      }}
                      placeholder="Nombre"
                      className="col-span-5 min-h-12 px-2 rounded-xl border bg-transparent text-xs"
                    />
                    <input
                      type="text"
                      inputMode="decimal"
                      value={ev.weight_pct}
                      onChange={(e) => {
                        const copy = [...evals];
                        copy[idx] = { ...copy[idx], weight_pct: e.target.value };
                        setEvals(copy);
                      }}
                      placeholder="%"
                      className="col-span-3 min-h-12 px-2 rounded-xl border bg-transparent text-xs tabular-nums"
                    />
                    <button
                      type="button"
                      onClick={() => setEvals(evals.filter((_, i) => i !== idx))}
                      className="col-span-1 flex items-center justify-center opacity-70"
                      aria-label="Quitar evaluación"
                    >
                      <Trash2 size={16} />
                    </button>
                  </div>
                  {ev.provenance_snippet && (
                    <p className="text-[11px] opacity-60 px-1 truncate">
                      Fuente{ev.provenance_page ? ` (Pág. ${ev.provenance_page})` : ""}: “{ev.provenance_snippet}”
                    </p>
                  )}
                </div>
              ))}
              <button
                type="button"
                onClick={() =>
                  setEvals([
                    ...evals,
                    {
                      code: `EV${evals.length + 1}`,
                      label: `Evaluación ${evals.length + 1}`,
                      weight_pct: "0",
                      provenance_page: null,
                      provenance_snippet: null,
                    },
                  ])
                }
                className="w-full min-h-12 rounded-xl border text-xs font-medium"
              >
                + Añadir evaluación
              </button>
            </div>

            <button
              type="button"
              disabled={busy}
              onClick={handleCreateCourse}
              className="w-full min-h-12 rounded-xl font-semibold"
              style={{
                backgroundColor: "var(--md-sys-color-primary)",
                color: "var(--md-sys-color-on-primary)",
              }}
            >
              Confirmar y guardar curso
            </button>
          </section>
        )}

        {/* COURSE DETAIL */}
        {activeCourse && view.name === "course" && (
          <section className="space-y-4">
            <div
              className="rounded-2xl p-4 border space-y-3"
              style={{
                backgroundColor: "var(--md-sys-color-surface-container)",
                borderColor: "var(--md-sys-color-outline)",
              }}
            >
              <div className="flex items-center justify-between gap-4">
                <div>
                  <h2 className="font-bold text-lg">{activeCourse.data.course.name}</h2>
                  <p className="text-xs opacity-70">
                    {activeCourse.data.course.code || "Curso"} ·{" "}
                    {activeCourse.data.course.credits} créditos · Mínimo:{" "}
                    {activeCourse.data.course.passing_grade}
                  </p>
                  <p className="text-xs mt-2">
                    Puntos acumulados:{" "}
                    <strong className="tabular-nums">
                      {activeCourse.simulation.accumulated_points ?? "0"}
                    </strong>{" "}
                    / {activeCourse.data.course.scale_max}
                  </p>
                  <p className="text-xs">
                    Evaluado:{" "}
                    <strong className="tabular-nums">
                      {activeCourse.simulation.evaluated_pct}%
                    </strong>
                  </p>
                </div>
                <ProgressRing
                  value={Number.parseFloat(
                    activeCourse.simulation.projected_final.normalized_projection ??
                      activeCourse.simulation.current_average ??
                      "0",
                  )}
                  max={Number.parseFloat(activeCourse.data.course.scale_max)}
                  label={
                    activeCourse.simulation.projected_final.normalized_projection ??
                    "--"
                  }
                  sublabel="Proyectado"
                />
              </div>

              {(() => {
                const feas = formatFeasibilityEs(
                  activeCourse.simulation.min_grade_to_pass,
                );
                return (
                  <div
                    className="rounded-xl p-3 text-xs"
                    style={{
                      backgroundColor: "var(--md-sys-color-surface-container-high)",
                    }}
                  >
                    <p className="font-semibold">{feas.badge}</p>
                    <p className="opacity-80 mt-0.5">{feas.detail}</p>
                  </div>
                );
              })()}

              <div className="grid grid-cols-2 gap-2">
                <button
                  type="button"
                  onClick={() => openSimulator(activeCourse)}
                  className="min-h-12 rounded-xl font-medium text-sm flex items-center justify-center gap-2"
                  style={{
                    backgroundColor: "var(--md-sys-color-primary)",
                    color: "var(--md-sys-color-on-primary)",
                  }}
                >
                  <Calculator size={18} /> Simular notas
                </button>
                <button
                  type="button"
                  onClick={async () => {
                    await api.deleteCourse(activeCourse.data.course.id);
                    await reload();
                    setView({ name: "home" });
                  }}
                  className="min-h-12 rounded-xl border text-sm font-medium flex items-center justify-center gap-2"
                >
                  <Trash2 size={16} /> Eliminar
                </button>
              </div>
            </div>

            <div className="space-y-2">
              <h3 className="font-semibold text-sm">Evaluaciones (toca para ingresar nota)</h3>
              {activeCourse.data.evaluations.map((ev) => (
                <button
                  key={ev.id}
                  type="button"
                  onClick={() =>
                    setEditingEval({
                      id: ev.id,
                      label: ev.label,
                      status:
                        ev.grade_status === "pending" ? "recorded" : ev.grade_status,
                      score: ev.score ?? "",
                    })
                  }
                  className="w-full text-left rounded-xl p-4 border flex items-center justify-between"
                  style={{
                    backgroundColor: "var(--md-sys-color-surface-container)",
                    borderColor: "var(--md-sys-color-outline)",
                  }}
                >
                  <div>
                    <p className="font-medium text-sm">{ev.label}</p>
                    <p className="text-xs opacity-70">
                      {ev.code} · Peso {ev.weight_pct}%
                    </p>
                  </div>
                  <span className="tabular-nums font-bold text-base">
                    {ev.grade_status === "recorded" && ev.score !== null
                      ? ev.score
                      : ev.grade_status === "zero"
                        ? "0"
                        : ev.grade_status === "annulled"
                          ? "Anulada"
                          : "Pendiente"}
                  </span>
                </button>
              ))}
            </div>
          </section>
        )}

        {/* INTERACTIVE SIMULATOR */}
        {activeCourse && view.name === "simulator" && (
          <section className="space-y-4">
            <div
              className="rounded-2xl p-4 border border-dashed space-y-2"
              style={{
                backgroundColor: "var(--md-sys-color-surface-container)",
                borderColor: "var(--md-sys-color-primary)",
              }}
            >
              <span
                className="text-[11px] font-bold px-2 py-0.5 rounded-full"
                style={{
                  backgroundColor: "var(--md-sys-color-primary-container)",
                  color: "var(--md-sys-color-on-primary-container)",
                }}
              >
                MODO SIMULACIÓN (no altera tus notas reales)
              </span>
              <div className="flex items-baseline justify-between mt-1">
                <div>
                  <p className="text-xs opacity-75">Promedio Simulado</p>
                  <p className="tabular-nums text-3xl font-bold">
                    {simResult?.projected_final.normalized_projection ?? "--"}
                  </p>
                </div>
                <div className="text-right text-xs opacity-80">
                  <p>Mejor caso: {simResult?.best_case ?? "--"}</p>
                  <p>Peor caso: {simResult?.worst_case ?? "--"}</p>
                </div>
              </div>
              {simResult?.custom_target_feasibility && (
                <p className="text-xs font-medium">
                  Meta {simTarget}:{" "}
                  {formatFeasibilityEs(simResult.custom_target_feasibility).badge}
                </p>
              )}
            </div>

            <div className="flex items-center gap-2">
              <label className="text-xs font-medium shrink-0">Meta personalizada:</label>
              <input
                type="text"
                inputMode="decimal"
                value={simTarget}
                onChange={(e) => {
                  const val = e.target.value;
                  setSimTarget(val);
                  void runSimulation(activeCourse.data.course.id, simOverrides, val);
                }}
                className="flex-1 min-h-12 px-3 rounded-xl border bg-transparent tabular-nums"
              />
            </div>

            <div className="space-y-3">
              {activeCourse.data.evaluations.map((ev) => {
                const isPending = ev.grade_status === "pending";
                const val = simOverrides[ev.code] ?? ev.score ?? "";
                return (
                  <div
                    key={ev.id}
                    className="rounded-xl p-3 border space-y-2"
                    style={{
                      backgroundColor: "var(--md-sys-color-surface-container)",
                      borderColor: "var(--md-sys-color-outline)",
                    }}
                  >
                    <div className="flex items-center justify-between text-xs">
                      <span className="font-semibold">
                        {ev.label} ({ev.weight_pct}%)
                      </span>
                      <span className="opacity-70">
                        {isPending ? "Pendiente" : `Real: ${ev.score ?? "0"}`}
                      </span>
                    </div>
                    <div className="flex items-center gap-3 px-2">
                      <input
                        type="range"
                        min="0"
                        max={activeCourse.data.course.scale_max}
                        step="0.5"
                        value={val === "" ? "0" : normalizeDecimalInput(val)}
                        onChange={(e) => {
                          const next = { ...simOverrides, [ev.code]: e.target.value };
                          setSimOverrides(next);
                          void runSimulation(
                            activeCourse.data.course.id,
                            next,
                            simTarget,
                          );
                        }}
                        className="flex-1"
                      />
                      <input
                        type="text"
                        inputMode="decimal"
                        value={val}
                        onChange={(e) => {
                          const next = { ...simOverrides, [ev.code]: e.target.value };
                          setSimOverrides(next);
                          void runSimulation(
                            activeCourse.data.course.id,
                            next,
                            simTarget,
                          );
                        }}
                        placeholder="--"
                        className="w-16 min-h-12 px-2 rounded-xl border bg-transparent text-center tabular-nums"
                      />
                    </div>
                  </div>
                );
              })}
            </div>
          </section>
        )}

        {/* SETTINGS */}
        {view.name === "settings" && (
          <section className="space-y-3">
            <h2 className="font-bold text-lg">Ajustes</h2>
            <button
              type="button"
              onClick={handleExportJson}
              className="w-full min-h-12 px-4 rounded-xl border text-left font-medium text-sm"
              style={{ backgroundColor: "var(--md-sys-color-surface-container)" }}
            >
              Exportar respaldo local (JSON)
            </button>
            <button
              type="button"
              onClick={async () => {
                await api.secureWipeAll();
                await reload();
                setView({ name: "home" });
              }}
              className="w-full min-h-12 px-4 rounded-xl border text-left font-medium text-sm"
              style={{
                backgroundColor: "var(--md-sys-color-surface-container)",
                color: "var(--gc-status-fail)",
              }}
            >
              Borrar todos los datos locales (borrado seguro SQLite)
            </button>
            <p className="text-xs opacity-70 px-1">
              GradeCore Alpha 0.5 · Licencia Apache 2.0 · 100% offline-first, sin telemetría.
            </p>
          </section>
        )}
      </main>

      {/* GRADE ENTRY BOTTOM SHEET */}
      {editingEval && (
        <div className="fixed inset-0 z-30 bg-black/50 flex items-end justify-center">
          <div
            className="w-full max-w-xl rounded-t-3xl p-5 space-y-4"
            style={{
              backgroundColor: "var(--md-sys-color-surface-container)",
              paddingBottom: "max(1.25rem, env(safe-area-inset-bottom))",
            }}
          >
            <h3 className="font-bold text-base">{editingEval.label}</h3>
            <input
              type="text"
              inputMode="decimal"
              autoFocus
              value={editingEval.score}
              onChange={(e) =>
                setEditingEval({
                  ...editingEval,
                  status: "recorded",
                  score: e.target.value,
                })
              }
              placeholder="Ej. 14.5"
              className="w-full min-h-14 text-center text-3xl font-bold tabular-nums rounded-2xl border bg-transparent"
            />
            <div className="grid grid-cols-3 gap-2 text-xs">
              <button
                type="button"
                onClick={() =>
                  setEditingEval({ ...editingEval, status: "pending", score: "" })
                }
                className="min-h-12 rounded-xl border"
              >
                Pendiente
              </button>
              <button
                type="button"
                onClick={() =>
                  setEditingEval({ ...editingEval, status: "zero", score: "0" })
                }
                className="min-h-12 rounded-xl border"
              >
                Cero (0)
              </button>
              <button
                type="button"
                onClick={() =>
                  setEditingEval({ ...editingEval, status: "annulled", score: "" })
                }
                className="min-h-12 rounded-xl border"
              >
                Anulada
              </button>
            </div>
            <div className="grid grid-cols-2 gap-2">
              <button
                type="button"
                onClick={() => setEditingEval(null)}
                className="min-h-12 rounded-xl border font-medium"
              >
                Cancelar
              </button>
              <button
                type="button"
                onClick={handleSaveGrade}
                className="min-h-12 rounded-xl font-semibold"
                style={{
                  backgroundColor: "var(--md-sys-color-primary)",
                  color: "var(--md-sys-color-on-primary)",
                }}
              >
                Guardar nota
              </button>
            </div>
          </div>
        </div>
      )}

      {/* BOTTOM NAVIGATION BAR */}
      <nav
        className="fixed bottom-0 left-0 right-0 max-w-xl mx-auto border-t grid grid-cols-3"
        style={{
          backgroundColor: "var(--md-sys-color-surface-container)",
          borderColor: "var(--md-sys-color-outline)",
          paddingBottom: "env(safe-area-inset-bottom)",
        }}
      >
        <button
          type="button"
          onClick={() => setView({ name: "home" })}
          className="min-h-14 flex flex-col items-center justify-center text-xs gap-1"
        >
          <Home size={20} />
          Inicio
        </button>
        <button
          type="button"
          onClick={() => setView({ name: "terms" })}
          className="min-h-14 flex flex-col items-center justify-center text-xs gap-1"
        >
          <BookOpen size={20} />
          Ciclos
        </button>
        <button
          type="button"
          onClick={() => setView({ name: "settings" })}
          className="min-h-14 flex flex-col items-center justify-center text-xs gap-1"
        >
          <Settings size={20} />
          Ajustes
        </button>
      </nav>
    </div>
  );
};
