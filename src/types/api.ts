export interface UniversityRecord {
  id: string;
  profile_id: string | null;
  name: string;
  short_name: string | null;
  country_code: string;
  scale_min: string;
  scale_max: string;
  passing_grade: string;
  rounding_mode: string;
  rounding_decimals: number;
}

export interface CareerRecord {
  id: string;
  university_id: string;
  name: string;
  is_active: boolean;
}

export interface TermRecord {
  id: string;
  career_id: string;
  code: string;
  name: string;
  status: string;
  is_current: boolean;
}

export interface EvaluationInput {
  code: string;
  label: string;
  weight_pct: string;
  provenance_page: number | null;
  provenance_snippet: string | null;
}

export interface EvaluationWithGrade {
  id: string;
  course_id: string;
  code: string;
  label: string;
  weight_pct: string;
  display_order: number;
  provenance_page: number | null;
  provenance_snippet: string | null;
  grade_status: string;
  score: string | null;
}

export interface CourseRecord {
  id: string;
  academic_term_id: string;
  code: string;
  name: string;
  credits: string;
  attempt_number: number;
  status: string;
  scale_min: string;
  scale_max: string;
  passing_grade: string;
  rounding_mode: string;
  rounding_decimals: number;
  formula_text: string | null;
}

export interface CourseWithEvaluations {
  course: CourseRecord;
  evaluations: EvaluationWithGrade[];
}

export type FeasibilityStatus =
  | { kind: "AlreadyAchieved"; guaranteed_min: string }
  | {
      kind: "Feasible";
      solution: {
        required_score: string;
        resulting_final_grade: string;
        method: string;
        explanation: string;
      };
    }
  | {
      kind: "MathematicallyImpossible";
      max_possible: string | null;
      deficit: string | null;
      reason: string;
    }
  | { kind: "Indeterminate"; reason: string }
  | {
      kind: "ComputationalLimitReached";
      evaluated_points: number;
      limit: number;
      best_found: string | null;
    };

export interface SimulationReport {
  monotonicity: string;
  current_average: string | null;
  accumulated_points: string | null;
  evaluated_pct: string;
  pending_pct: string;
  projected_final: {
    normalized_projection: string | null;
    carry_forward_projection: string | null;
  };
  best_case: string | null;
  worst_case: string | null;
  min_grade_to_pass: FeasibilityStatus;
  custom_target_feasibility: FeasibilityStatus | null;
}

export interface CourseDashboard {
  data: CourseWithEvaluations;
  simulation: SimulationReport;
}

export interface TermWeightedAverage {
  current_average: string | null;
  projected_average: string | null;
  counted_credits_current: string;
  counted_credits_projected: string;
  excluded_credits: string;
}

export interface BootstrapPayload {
  universities: UniversityRecord[];
  careers: CareerRecord[];
  terms: TermRecord[];
  active_term: TermRecord;
  courses: CourseDashboard[];
  term_gpa: TermWeightedAverage;
}

export interface SourceCitation {
  source_kind: string;
  page_number: number | null;
  verbatim_snippet: string;
  extractor_rule_id: string;
  confidence: string;
}

export interface ExtractedEvaluation {
  code: string;
  label: string;
  weight_pct: string | null;
  citation: SourceCitation;
}

export interface ExtractionConflict {
  severity: "error" | "warning";
  code: string;
  message: string;
}

export interface SyllabusDraft {
  source_kind: string;
  course_name: string | null;
  course_code: string | null;
  credits: string | null;
  academic_term: string | null;
  raw_formula: string | null;
  evaluations: ExtractedEvaluation[];
  conflicts: ExtractionConflict[];
  warnings: string[];
  page_count: number | null;
}
