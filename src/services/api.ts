import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { readFile } from "@tauri-apps/plugin-fs";
import type {
  BootstrapPayload,
  CourseDashboard,
  EvaluationInput,
  SimulationReport,
  SyllabusDraft,
  TermRecord,
  UniversityRecord,
} from "../types/api";

export const api = {
  bootstrapState: () => invoke<BootstrapPayload>("bootstrap_state"),

  createTerm: (
    careerId: string,
    code: string,
    name: string,
    setCurrent: boolean,
  ) =>
    invoke<TermRecord>("create_term", {
      careerId,
      code,
      name,
      setCurrent,
    }),

  setActiveTerm: (termId: string) =>
    invoke<void>("set_active_term", { termId }),

  createUniversity: (
    name: string,
    shortName: string | null,
    scaleMin: string,
    scaleMax: string,
    passingGrade: string,
  ) =>
    invoke<UniversityRecord>("create_university", {
      name,
      shortName,
      scaleMin,
      scaleMax,
      passingGrade,
    }),

  createCourse: (req: {
    term_id: string;
    code: string;
    name: string;
    credits: string;
    formula_text: string | null;
    evaluations: EvaluationInput[];
  }) => invoke<CourseDashboard>("create_course", { req }),

  replaceCourseEvaluations: (
    courseId: string,
    evaluations: EvaluationInput[],
  ) =>
    invoke<CourseDashboard>("replace_course_evaluations", {
      courseId,
      evaluations,
    }),

  deleteCourse: (courseId: string) =>
    invoke<void>("delete_course", { courseId }),

  setEvaluationGrade: (req: {
    evaluation_id: string;
    status: string;
    score: string | null;
  }) => invoke<void>("set_evaluation_grade", { req }),

  getCourseDashboard: (courseId: string) =>
    invoke<CourseDashboard>("get_course_dashboard", { courseId }),

  simulateCourseWhatIf: (req: {
    course_id: string;
    overrides: Record<string, string>;
    custom_target: string | null;
  }) => invoke<SimulationReport>("simulate_course_what_if", { req }),

  pickAndParsePdfSyllabus: async (): Promise<{
    filename: string;
    bytes: number[];
    draft: SyllabusDraft;
  } | null> => {
    const selected = await open({
      multiple: false,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    });
    if (!selected || typeof selected !== "string") {
      return null;
    }
    const raw = await readFile(selected);
    const bytes = Array.from(raw);
    const parts = selected.split(/[\\/]/);
    const filename = parts[parts.length - 1] || "silabo.pdf";
    const draft = await invoke<SyllabusDraft>("parse_syllabus_pdf_bytes", {
      filename,
      bytes,
    });
    return { filename, bytes, draft };
  },

  parseSyllabusText: (text: string) =>
    invoke<SyllabusDraft>("parse_syllabus_text", { text }),

  parseSyllabusFormula: (formula: string) =>
    invoke<SyllabusDraft>("parse_syllabus_formula", { formula }),

  storeCourseSyllabusPdf: (
    courseId: string,
    filename: string,
    bytes: number[],
    pageCount: number | null,
  ) =>
    invoke<void>("store_course_syllabus_pdf", {
      courseId,
      filename,
      bytes,
      pageCount,
    }),

  exportBackupJson: () => invoke<string>("export_backup_json"),

  secureWipeAll: () => invoke<void>("secure_wipe_all"),
};
