use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

use crate::shared::{blocking, fsutil};

/// Emplacements réellement utilisés par Plume pour ses fichiers locaux.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalPaths {
    /// Préférence de barre de titre, lue avant la création de la fenêtre.
    pub config_file: String,
    /// Sauvegardes créées avant chaque modification d'un fichier de configuration.
    pub backups_dir: String,
}

#[tauri::command]
pub async fn local_paths() -> Result<LocalPaths, String> {
    blocking(|| {
        let config = dirs::config_dir()
            .unwrap_or_else(|| fsutil::home().join(".config"))
            .join("plume/title-bar.json");
        let backups = dirs::data_dir()
            .unwrap_or_else(|| fsutil::home().join(".local/share"))
            .join("plume/backups");

        Ok(LocalPaths {
            config_file: config.display().to_string(),
            backups_dir: backups.display().to_string(),
        })
    })
    .await
}

/// Lit la liste des licences tierces embarquée dans le bundle de l'application.
///
/// Le fichier est une ressource Tauri : la lecture fonctionne hors ligne sur
/// Linux, Windows et macOS. En développement, on retombe sur le fichier du dépôt.
#[tauri::command]
pub async fn third_party_licenses(app: AppHandle) -> Result<String, String> {
    let bundled = app
        .path()
        .resource_dir()
        .map(|dir| dir.join("THIRD-PARTY-LICENSES.txt"))
        .unwrap_or_else(|_| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../THIRD-PARTY-LICENSES.txt")
        });

    blocking(move || {
        fs::read_to_string(&bundled)
            .or_else(|_| {
                fs::read_to_string(
                    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../THIRD-PARTY-LICENSES.txt"),
                )
            })
            .map_err(|_| "licenses_unavailable".to_string())
    })
    .await
}
