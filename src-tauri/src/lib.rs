#![forbid(unsafe_code)]

use gradecore_common::{EvalId, GradeStatus};
use gradecore_engine::{
    simulate, term_weighted_average, CourseSummary, RoundingMode, RoundingPolicy, SimulationQuery,
    SimulationReport, TermCourseStatus, TermWeightedAverage,
};
use gradecore_storage::{
    CareerRecord, CourseWithEvaluations, EvaluationInput, StorageEngine, TermRecord,
    UniversityRecord,
};
use gradecore_syllabus::{parse_syllabus, SecurityLimits, SyllabusDraft, SyllabusInput};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::str::FromStr;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use tauri::{Manager, State};

struct AppState {
    db: Mutex<StorageEngine>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CourseDashboard {
    pub data: CourseWithEvaluations,
    pub simulation: SimulationReport,
}

#[derive(Debug, Clone, Serialize)]
pub struct BootstrapPayload {
    pub universities: Vec<UniversityRecord>,
    pub careers: Vec<CareerRecord>,
    pub terms: Vec<TermRecord>,
    pub active_term: TermRecord,
    pub courses: Vec<CourseDashboard>,
    pub term_gpa: TermWeightedAverage,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateCourseRequest {
    pub term_id: String,
    pub code: String,
    pub name: String,
    pub credits: String,
    pub formula_text: Option<String>,
    pub evaluations: Vec<EvaluationInput>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SetGradeRequest {
    pub evaluation_id: String,
    pub status: String,
    pub score: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SimulateWhatIfRequest {
    pub course_id: String,
    pub overrides: BTreeMap<String, String>,
    pub custom_target: Option<String>,
}

fn parse_dec_str(s: &str) -> Result<Decimal, String> {
    Decimal::from_str(s.trim().replace(',', ".").as_str())
        .map_err(|e| format!("Número decimal inválido '{s}': {e}"))
}

fn build_dashboard(course: CourseWithEvaluations) -> Result<CourseDashboard, String> {
    let (validated, inputs) =
        StorageEngine::build_engine_inputs(&course).map_err(|e| e.to_string())?;
    let simulation =
        simulate(&validated, &inputs, &SimulationQuery::default()).map_err(|e| e.to_string())?;
    Ok(CourseDashboard {
        data: course,
        simulation,
    })
}

#[tauri::command]
fn bootstrap_state(state: State<'_, AppState>) -> Result<BootstrapPayload, String> {
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    let active_term = db
        .seed_default_ulima_if_empty()
        .map_err(|e| e.to_string())?;
    let universities = db.list_universities().map_err(|e| e.to_string())?;
    let mut careers = Vec::new();
    for u in &universities {
        careers.extend(db.list_careers(&u.id).map_err(|e| e.to_string())?);
    }
    let terms = db.list_all_terms().map_err(|e| e.to_string())?;
    let raw_courses = db
        .list_courses_for_term(&active_term.id)
        .map_err(|e| e.to_string())?;

    let mut courses = Vec::with_capacity(raw_courses.len());
    let mut summaries = Vec::with_capacity(raw_courses.len());
    for c in raw_courses {
        let dash = build_dashboard(c)?;
        summaries.push(CourseSummary {
            code: dash.data.course.code.clone(),
            name: dash.data.course.name.clone(),
            credits: dash.data.course.credits,
            status: TermCourseStatus::InProgress,
            current_grade: dash.simulation.current_average,
            projected_grade: dash.simulation.projected_final.normalized_projection,
        });
        courses.push(dash);
    }

    let term_gpa = term_weighted_average(
        &summaries,
        Some(RoundingPolicy {
            mode: RoundingMode::HalfUp,
            scale: 2,
        }),
    )
    .map_err(|e| e.to_string())?;

    Ok(BootstrapPayload {
        universities,
        careers,
        terms,
        active_term,
        courses,
        term_gpa,
    })
}

#[tauri::command]
fn create_term(
    state: State<'_, AppState>,
    career_id: String,
    code: String,
    name: String,
    set_current: bool,
) -> Result<TermRecord, String> {
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    db.create_term(&career_id, code, name, set_current)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_active_term(state: State<'_, AppState>, term_id: String) -> Result<(), String> {
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    db.set_active_term(&term_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn create_university(
    state: State<'_, AppState>,
    name: String,
    short_name: Option<String>,
    scale_min: String,
    scale_max: String,
    passing_grade: String,
) -> Result<UniversityRecord, String> {
    let min = parse_dec_str(&scale_min)?;
    let max = parse_dec_str(&scale_max)?;
    let pass = parse_dec_str(&passing_grade)?;
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    let uni = db
        .create_university(
            None,
            name,
            short_name,
            "PE".to_owned(),
            min,
            max,
            pass,
            "half_up".to_owned(),
            0,
        )
        .map_err(|e| e.to_string())?;
    let _ = db.create_career(&uni.id, "Pregrado".to_owned());
    Ok(uni)
}

#[tauri::command]
fn create_course(
    state: State<'_, AppState>,
    req: CreateCourseRequest,
) -> Result<CourseDashboard, String> {
    let credits = parse_dec_str(&req.credits)?;
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    let course = db
        .create_course_with_evaluations(
            &req.term_id,
            req.code,
            req.name,
            credits,
            req.formula_text,
            req.evaluations,
        )
        .map_err(|e| e.to_string())?;
    build_dashboard(course)
}

#[tauri::command]
fn replace_course_evaluations(
    state: State<'_, AppState>,
    course_id: String,
    evaluations: Vec<EvaluationInput>,
) -> Result<CourseDashboard, String> {
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    let course = db
        .replace_course_evaluations(&course_id, evaluations)
        .map_err(|e| e.to_string())?;
    build_dashboard(course)
}

#[tauri::command]
fn delete_course(state: State<'_, AppState>, course_id: String) -> Result<(), String> {
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    db.delete_course(&course_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_evaluation_grade(state: State<'_, AppState>, req: SetGradeRequest) -> Result<(), String> {
    let score = match req.score {
        Some(ref s) if !s.trim().is_empty() => Some(parse_dec_str(s)?),
        _ => None,
    };
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    db.set_evaluation_grade(&req.evaluation_id, &req.status, score)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_course_dashboard(
    state: State<'_, AppState>,
    course_id: String,
) -> Result<CourseDashboard, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let course = db
        .get_course_with_evaluations(&course_id)
        .map_err(|e| e.to_string())?;
    build_dashboard(course)
}

#[tauri::command]
fn simulate_course_what_if(
    state: State<'_, AppState>,
    req: SimulateWhatIfRequest,
) -> Result<SimulationReport, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let course = db
        .get_course_with_evaluations(&req.course_id)
        .map_err(|e| e.to_string())?;
    let (validated, mut inputs) =
        StorageEngine::build_engine_inputs(&course).map_err(|e| e.to_string())?;

    for (code, raw_val) in req.overrides {
        let trimmed = raw_val.trim();
        if trimmed.is_empty() {
            continue;
        }
        let val = parse_dec_str(trimmed)?;
        inputs.set(EvalId::from(code), GradeStatus::Hypothetical(val));
    }

    let custom_target = match req.custom_target {
        Some(ref s) if !s.trim().is_empty() => Some(parse_dec_str(s)?),
        _ => None,
    };

    simulate(
        &validated,
        &inputs,
        &SimulationQuery {
            custom_target,
            ..Default::default()
        },
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn parse_syllabus_pdf_bytes(filename: String, bytes: Vec<u8>) -> Result<SyllabusDraft, String> {
    let cancel = AtomicBool::new(false);
    parse_syllabus(
        SyllabusInput::PdfBytes { filename, bytes },
        &SecurityLimits::default(),
        &cancel,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn parse_syllabus_text(text: String) -> Result<SyllabusDraft, String> {
    let cancel = AtomicBool::new(false);
    parse_syllabus(
        SyllabusInput::PlainText(text),
        &SecurityLimits::default(),
        &cancel,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn parse_syllabus_formula(formula: String) -> Result<SyllabusDraft, String> {
    let cancel = AtomicBool::new(false);
    parse_syllabus(
        SyllabusInput::ManualFormula(formula),
        &SecurityLimits::default(),
        &cancel,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn store_course_syllabus_pdf(
    state: State<'_, AppState>,
    course_id: String,
    filename: String,
    bytes: Vec<u8>,
    page_count: Option<u32>,
) -> Result<(), String> {
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    db.store_syllabus_pdf(&course_id, filename, &bytes, page_count)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn export_backup_json(state: State<'_, AppState>) -> Result<String, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.export_json().map_err(|e| e.to_string())
}

#[tauri::command]
fn secure_wipe_all(state: State<'_, AppState>) -> Result<(), String> {
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    db.secure_wipe_all().map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?;
            let engine = StorageEngine::open(data_dir)
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
            app.manage(AppState {
                db: Mutex::new(engine),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap_state,
            create_term,
            set_active_term,
            create_university,
            create_course,
            replace_course_evaluations,
            delete_course,
            set_evaluation_grade,
            get_course_dashboard,
            simulate_course_what_if,
            parse_syllabus_pdf_bytes,
            parse_syllabus_text,
            parse_syllabus_formula,
            store_course_syllabus_pdf,
            export_backup_json,
            secure_wipe_all,
        ])
        .run(tauri::generate_context!())
        .expect("error while running GradeCore");
}
