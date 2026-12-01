use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

use super::model::{DiagnosticFile, StoredState};

/// Nombre de relevés conservés dans `diagnostics/`.
const KEEP_DIAGNOSTICS: usize = 10;

/// Emplacements des fichiers de diagnostic.
pub struct Paths {
    pub dir: PathBuf,
    pub state_file: PathBuf,
}

/// Résout le dossier de données de l'application et les fichiers associés.
pub fn paths(app: &AppHandle) -> Result<Paths, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|_| "diagnostic_storage_unavailable".to_string())?;

    Ok(Paths {
        dir: base.join("diagnostics"),
        state_file: base.join("diagnostic_state.json"),
    })
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Identifiant trié chronologiquement, utilisable comme nom de fichier.
/// L'horodatage correspond au lancement du relevé, en heure locale.
pub fn new_id() -> String {
    let now = chrono::Local::now();

    // Les deux-points sont valides sous Linux et macOS, mais interdits dans un
    // nom de fichier Windows : on les remplace pour que le relevé s'écrive
    // aussi sur les autres systèmes.
    #[cfg(windows)]
    let stamp = now.format("%Y-%m-%dT%H-%M-%S").to_string();
    #[cfg(not(windows))]
    let stamp = now.format("%Y-%m-%dT%H:%M:%S").to_string();

    format!("diag-{stamp}")
}

/// Lit l'état persistant. Un fichier absent ou illisible équivaut à « aucun
/// relevé terminé », pour ne jamais bloquer l'application.
pub fn read_state(paths: &Paths) -> StoredState {
    let Ok(raw) = fs::read_to_string(&paths.state_file) else {
        return StoredState::default();
    };

    match serde_json::from_str(&raw) {
        Ok(state) => state,
        Err(error) => {
            eprintln!("État du diagnostic illisible : {error}");
            StoredState::default()
        }
    }
}

/// Enregistre l'état après un relevé réussi. L'écriture est atomique pour ne
/// jamais laisser un JSON partiel si l'application est interrompue.
pub fn write_state(paths: &Paths, state: &StoredState) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(state)
        .map_err(|error| log_error("diagnostic_state_write_failed", error))?;

    atomic_write(&paths.state_file, &bytes)
        .map_err(|error| log_error("diagnostic_state_write_failed", error))
}

/// Écrit le relevé puis ne conserve que les dix plus récents.
pub fn save_diagnostic(paths: &Paths, id: &str, file: &DiagnosticFile) -> Result<PathBuf, String> {
    fs::create_dir_all(&paths.dir).map_err(|error| log_error("diagnostic_write_failed", error))?;

    let path = paths.dir.join(format!("{id}.json"));
    let bytes =
        serde_json::to_vec(file).map_err(|error| log_error("diagnostic_write_failed", error))?;

    atomic_write(&path, &bytes).map_err(|error| log_error("diagnostic_write_failed", error))?;
    prune(&paths.dir);
    Ok(path)
}

/// Écrit dans un fichier temporaire du même dossier, synchronise, puis renomme.
fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "chemin sans dossier parent",
        )
    })?;
    fs::create_dir_all(dir)?;

    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("diagnostic");
    let tmp = dir.join(format!(".{file_name}.{}.tmp", std::process::id()));

    let result = (|| {
        let mut handle = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&tmp)?;
        handle.write_all(bytes)?;
        handle.sync_all()?;
        drop(handle);

        #[cfg(windows)]
        if path.exists() {
            let _ = fs::remove_file(path);
        }

        fs::rename(&tmp, path)?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }

    // Sur Unix, synchroniser le dossier rend le renommage durable.
    #[cfg(unix)]
    if result.is_ok() {
        if let Ok(handle) = File::open(dir) {
            let _ = handle.sync_all();
        }
    }

    result
}

/// Supprime les relevés au-delà des dix plus récents. Les erreurs sont
/// journalisées sans faire échouer le relevé qui vient d'être enregistré.
fn prune(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    // Le nom contient un horodatage ISO : l'ordre alphabétique décroissant est
    // aussi l'ordre chronologique, sans devoir analyser la date.
    let mut files: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            let name = path.file_name()?.to_str()?.to_string();
            if !name.starts_with("diag-") || !name.ends_with(".json") {
                return None;
            }
            Some((name, path))
        })
        .collect();

    files.sort_by(|left, right| right.0.cmp(&left.0));

    for (_, path) in files.into_iter().skip(KEEP_DIAGNOSTICS) {
        if let Err(error) = fs::remove_file(&path) {
            eprintln!(
                "Impossible de supprimer l'ancien relevé {} : {error}",
                path.display()
            );
        }
    }
}

fn log_error(code: &str, error: impl std::fmt::Display) -> String {
    eprintln!("Diagnostic : {code} ({error})");
    code.to_string()
}
