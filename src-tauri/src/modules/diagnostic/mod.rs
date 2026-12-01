mod collect;
mod linux;
mod model;
mod report;
mod storage;

use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Instant,
};
use tauri::{AppHandle, Emitter};

use crate::shared::blocking;
use collect::CollectionOutcome;
use model::{DiagnosticFile, DiagnosticStateView, Extras, Meta, StoredState, SCHEMA_VERSION};
use report::DiagnosticReport;

/// Bornes absolues imposées par le backend, même si l'interface est contournée.
pub const MIN_DURATION_SECS: u64 = 10;
pub const MAX_DURATION_SECS: u64 = 300;

/// Borne haute du délai personnalisable entre deux relevés : 30 jours.
pub const MAX_COOLDOWN_SECS: u64 = 30 * 24 * 60 * 60;

/// Variable d'environnement permettant de contourner le délai en développement.
pub const BYPASS_ENV: &str = "PLUME_DIAGNOSTIC_BYPASS_COOLDOWN";

/// Un seul relevé à la fois. L'annulation est un drapeau atomique lu par le
/// thread de collecte à chaque courte attente.
pub struct DiagnosticState {
    runtime: Arc<Mutex<Runtime>>,
}

struct Runtime {
    running: bool,
    cancel: Arc<AtomicBool>,
    started: Option<Instant>,
    duration_secs: u64,
    /// Repli en mémoire si l'écriture de `diagnostic_state.json` échoue.
    last_completed_at: Option<u64>,
}

impl Default for DiagnosticState {
    fn default() -> Self {
        Self {
            runtime: Arc::new(Mutex::new(Runtime {
                running: false,
                cancel: Arc::new(AtomicBool::new(false)),
                started: None,
                duration_secs: 0,
                last_completed_at: None,
            })),
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProgressPayload {
    elapsed_secs: u64,
    duration_secs: u64,
    sample_count: usize,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FinishedPayload {
    id: String,
    file: String,
    directory: String,
    finished_at: u64,
    sample_count: usize,
    report: DiagnosticReport,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ErrorPayload {
    code: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CancelledPayload {
    elapsed_secs: u64,
}

/// État courant pour l'interface : progression éventuelle et délai restant.
#[tauri::command]
pub async fn get_diagnostic_state(
    app: AppHandle,
    state: tauri::State<'_, DiagnosticState>,
    cooldown_secs: u64,
) -> Result<DiagnosticStateView, String> {
    let cooldown_secs = validate_cooldown(cooldown_secs)?;
    let runtime = state.runtime.clone();
    blocking(move || {
        let paths = storage::paths(&app)?;
        let stored = storage::read_state(&paths);
        let (running, running_elapsed_secs, running_duration_secs, last_completed_at) = {
            let runtime = runtime
                .lock()
                .map_err(|_| "diagnostic_internal".to_string())?;
            (
                runtime.running,
                runtime.started.map(|started| started.elapsed().as_secs()),
                runtime.running.then_some(runtime.duration_secs),
                runtime.last_completed_at.or(stored.last_completed_at),
            )
        };

        let bypass_cooldown = bypass_cooldown();
        let cooldown_remaining_secs = if bypass_cooldown {
            0
        } else {
            cooldown_remaining(last_completed_at, cooldown_secs)
        };

        Ok(DiagnosticStateView {
            running,
            running_elapsed_secs,
            running_duration_secs,
            last_completed_at,
            last_file: stored.last_file,
            cooldown_secs,
            cooldown_remaining_secs,
            bypass_cooldown,
            can_start: !running && cooldown_remaining_secs == 0,
            diagnostics_dir: paths.dir.display().to_string(),
        })
    })
    .await
}

/// Relit un relevé déjà enregistré et renvoie son résumé. Utile pour revoir le
/// dernier diagnostic sans relancer une collecte.
#[tauri::command]
pub async fn read_diagnostic_report(
    app: AppHandle,
    file: String,
) -> Result<DiagnosticReport, String> {
    blocking(move || {
        let paths = storage::paths(&app)?;
        let path = validated_file(&paths.dir, &file)
            .map_err(|error| report_error("diagnostic_read_failed", error))?;
        let raw = std::fs::read_to_string(&path)
            .map_err(|error| report_error("diagnostic_read_failed", error))?;
        let parsed: DiagnosticFile = serde_json::from_str(&raw)
            .map_err(|error| report_error("diagnostic_read_failed", error))?;
        Ok(report::build(&parsed, &path))
    })
    .await
}

/// Ouvre le fichier JSON du relevé dans l'application associée par le système.
#[tauri::command]
pub async fn open_diagnostic_file(app: AppHandle, file: String) -> Result<(), String> {
    blocking(move || {
        let paths = storage::paths(&app)?;
        let path = validated_file(&paths.dir, &file)
            .map_err(|error| report_error("diagnostic_open_failed", error))?;
        open_path(&path).map_err(|error| report_error("diagnostic_open_failed", error))
    })
    .await
}

/// Démarre un relevé dans un thread dédié. La commande valide la durée et le
/// délai personnalisé côté Rust, puis rend la main immédiatement.
#[tauri::command]
pub async fn start_diagnostic(
    app: AppHandle,
    state: tauri::State<'_, DiagnosticState>,
    duration_secs: u64,
    cooldown_secs: u64,
) -> Result<(), String> {
    if duration_secs < MIN_DURATION_SECS {
        return Err("diagnostic_duration_too_short".into());
    }
    if duration_secs > MAX_DURATION_SECS {
        return Err("diagnostic_duration_too_long".into());
    }
    let cooldown_secs = validate_cooldown(cooldown_secs)?;

    let runtime = state.runtime.clone();
    blocking(move || {
        let paths = storage::paths(&app)?;
        let stored = storage::read_state(&paths);
        let cancel = Arc::new(AtomicBool::new(false));

        {
            let mut runtime = runtime
                .lock()
                .map_err(|_| "diagnostic_internal".to_string())?;
            if runtime.running {
                return Err("diagnostic_already_running".into());
            }

            let last_completed_at = runtime.last_completed_at.or(stored.last_completed_at);
            if !bypass_cooldown() {
                let remaining = cooldown_remaining(last_completed_at, cooldown_secs);
                if remaining > 0 {
                    // Le temps restant accompagne le code pour un message clair.
                    return Err(format!("diagnostic_cooldown:{remaining}"));
                }
            }

            runtime.running = true;
            runtime.cancel = cancel.clone();
            runtime.started = Some(Instant::now());
            runtime.duration_secs = duration_secs;
            runtime.last_completed_at = last_completed_at;
        }

        let id = storage::new_id();
        let interval_secs = sample_interval(duration_secs);
        let thread_app = app.clone();
        let thread_runtime = runtime.clone();
        let thread_cancel = cancel.clone();
        let spawn = std::thread::Builder::new()
            .name("plume-diagnostic".into())
            .spawn(move || {
                run(
                    thread_app,
                    thread_runtime,
                    thread_cancel,
                    paths,
                    id,
                    duration_secs,
                    interval_secs,
                );
            });

        if let Err(error) = spawn {
            eprintln!("Impossible de démarrer le relevé : {error}");
            if let Ok(mut runtime) = runtime.lock() {
                runtime.running = false;
                runtime.cancel = Arc::new(AtomicBool::new(false));
                runtime.started = None;
            }
            return Err("diagnostic_internal".into());
        }

        let _ = app.emit(
            "diagnostic-progress",
            ProgressPayload {
                elapsed_secs: 0,
                duration_secs,
                sample_count: 0,
            },
        );

        Ok(())
    })
    .await
}

/// Demande l'annulation du relevé en cours. Un relevé annulé n'écrit aucun
/// fichier et ne déclenche pas le délai de 5 heures.
#[tauri::command]
pub async fn cancel_diagnostic(state: tauri::State<'_, DiagnosticState>) -> Result<(), String> {
    let runtime = state.runtime.clone();
    blocking(move || {
        let runtime = runtime
            .lock()
            .map_err(|_| "diagnostic_internal".to_string())?;
        if !runtime.running {
            return Err("diagnostic_not_running".into());
        }
        runtime.cancel.store(true, Ordering::SeqCst);
        Ok(())
    })
    .await
}

fn run(
    app: AppHandle,
    runtime: Arc<Mutex<Runtime>>,
    cancel: Arc<AtomicBool>,
    paths: storage::Paths,
    id: String,
    duration_secs: u64,
    interval_secs: u64,
) {
    let outcome = collect::collect(&app, &cancel, duration_secs, interval_secs);

    match outcome {
        CollectionOutcome::Cancelled { elapsed_secs } => {
            mark_finished(&runtime);
            let _ = app.emit("diagnostic-cancelled", CancelledPayload { elapsed_secs });
        }
        CollectionOutcome::Completed {
            started_at,
            system,
            samples,
            top_applications,
        } => {
            // Les extras sont recueillis en dernier, après l'arrêt des mesures.
            let extras: Extras = linux::collect_extras();

            // Une annulation demandée pendant les extras ne doit pas produire
            // de fichier.
            if cancel.load(Ordering::SeqCst) {
                mark_finished(&runtime);
                let _ = app.emit(
                    "diagnostic-cancelled",
                    CancelledPayload {
                        elapsed_secs: duration_secs,
                    },
                );
                return;
            }

            let finished_at = storage::now_secs();
            let sample_count = samples.len();
            let file = DiagnosticFile {
                meta: Meta {
                    id: id.clone(),
                    started_at,
                    finished_at,
                    requested_duration_secs: duration_secs,
                    interval_secs,
                    sample_count,
                    schema_version: SCHEMA_VERSION,
                },
                system,
                samples,
                top_applications,
                extras,
            };

            match storage::save_diagnostic(&paths, &id, &file) {
                Ok(path) => {
                    let stored = StoredState {
                        last_completed_at: Some(finished_at),
                        last_file: Some(path.display().to_string()),
                    };
                    if let Err(code) = storage::write_state(&paths, &stored) {
                        // Le relevé est bien écrit : on le signale comme réussi,
                        // tout en gardant un repli mémoire pour le délai.
                        eprintln!("Impossible d'enregistrer l'état du diagnostic : {code}");
                    }

                    if let Ok(mut runtime) = runtime.lock() {
                        runtime.last_completed_at = Some(finished_at);
                    }
                    mark_finished(&runtime);

                    let report = report::build(&file, &path);
                    let _ = app.emit(
                        "diagnostic-finished",
                        FinishedPayload {
                            id,
                            file: path.display().to_string(),
                            directory: paths.dir.display().to_string(),
                            finished_at,
                            sample_count,
                            report,
                        },
                    );
                }
                Err(code) => {
                    mark_finished(&runtime);
                    let _ = app.emit("diagnostic-error", ErrorPayload { code });
                }
            }
        }
    }
}

/// Libère l'état avant d'émettre l'événement final : un `get_diagnostic_state`
/// déclenché par l'interface voit immédiatement que le relevé est terminé.
fn mark_finished(runtime: &Arc<Mutex<Runtime>>) {
    if let Ok(mut runtime) = runtime.lock() {
        runtime.running = false;
        runtime.cancel = Arc::new(AtomicBool::new(false));
        runtime.started = None;
        runtime.duration_secs = 0;
    }
}

/// Résout un fichier de relevé en refusant tout chemin hors du dossier des
/// diagnostics, y compris via `..` ou un lien symbolique.
fn validated_file(dir: &Path, file: &str) -> Result<PathBuf, std::io::Error> {
    let path = std::fs::canonicalize(file)?;
    let dir = std::fs::canonicalize(dir)?;
    if !path.starts_with(dir) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "fichier hors du dossier des diagnostics",
        ));
    }
    Ok(path)
}

/// Ouvre un fichier avec l'application associée par le système.
fn open_path(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");

    command.arg(path).spawn().map(|_| ())
}

fn report_error(code: &str, error: impl std::fmt::Display) -> String {
    eprintln!("Diagnostic : {code} ({error})");
    code.to_string()
}

/// Intervalle adaptatif : 1 s pour les relevés courts, 2 s jusqu'à 4 min, puis
/// 3 s. Le nombre d'échantillons reste ainsi largement sous 300.
fn sample_interval(duration_secs: u64) -> u64 {
    match duration_secs {
        0..=90 => 1,
        91..=240 => 2,
        _ => 3,
    }
}

fn cooldown_remaining(last_completed_at: Option<u64>, cooldown_secs: u64) -> u64 {
    let Some(last_completed_at) = last_completed_at else {
        return 0;
    };
    let elapsed = storage::now_secs().saturating_sub(last_completed_at);
    cooldown_secs.saturating_sub(elapsed)
}

/// Refuse une valeur de délai déraisonnable envoyée par l'interface.
fn validate_cooldown(cooldown_secs: u64) -> Result<u64, String> {
    if cooldown_secs > MAX_COOLDOWN_SECS {
        return Err("diagnostic_cooldown_invalid".into());
    }
    Ok(cooldown_secs)
}

/// Contournement réservé aux compilations de développement. En release, la
/// variable d'environnement est ignorée.
fn bypass_cooldown() -> bool {
    if !cfg!(debug_assertions) {
        return false;
    }

    std::env::var(BYPASS_ENV)
        .map(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false)
}
