use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::RwLock;

mod packages;

#[cfg(target_os = "linux")]
use crate::modules::updates::{apt_root, exec_root, run_root, Manager};
#[cfg(target_os = "linux")]
use crate::shared::blocking;
#[cfg(target_os = "windows")]
use crate::shared::blocking;
#[cfg(target_os = "windows")]
use std::collections::{HashMap, HashSet};
#[cfg(target_os = "linux")]
use std::collections::{HashMap, HashSet};
#[cfg(target_os = "linux")]
use std::env;
#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "windows")]
use std::path::Path;
#[cfg(target_os = "linux")]
use std::path::Path;
#[cfg(target_os = "linux")]
use std::process::Command;
#[cfg(target_os = "windows")]
use std::process::Command;
#[cfg(target_os = "linux")]
use std::time::Duration;
#[cfg(any(target_os = "linux", target_os = "windows"))]
use tauri::Emitter;
#[cfg(target_os = "windows")]
use winreg::enums::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_DWORD,
    REG_EXPAND_SZ, REG_MULTI_SZ, REG_SZ,
};
#[cfg(target_os = "windows")]
use winreg::{RegKey, RegValue, HKEY};

/// Empêche l'ouverture d'une fenêtre console pour les outils CLI lancés en arrière-plan.
#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Application {
    /// Identifiant stable côté Rust : fichier .desktop sous Linux, clé registre sous Windows.
    pub id: String,
    pub name: String,
    /// Identifiant du paquet Linux ou de l'entrée Windows correspondante.
    pub package_name: String,
    pub version: Option<String>,
    pub size: Option<u64>,
    pub source: String,
    /// `Some(false)` indique qu'aucune commande de désinstallation n'est enregistrée.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uninstall_available: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationDetails {
    pub name: String,
    pub package_name: String,
    pub version: Option<String>,
    pub size: Option<u64>,
    pub source: String,
    pub desktop_file: Option<String>,
    pub desktop_content: Option<String>,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub categories: Option<Vec<String>>,
    pub exec: Option<String>,
    /// Métadonnées Windows supplémentaires (absentes sous Linux).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install_location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_icon_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub architecture: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registry_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uninstall_available: Option<bool>,
}

#[cfg(target_os = "windows")]
#[derive(Debug, Clone, Default)]
struct WindowsApplicationMetadata {
    publisher: Option<String>,
    install_location: Option<String>,
    display_icon: Option<String>,
    comments: Option<String>,
    install_date: Option<String>,
    architecture: Option<String>,
}

#[derive(Debug, Clone)]
struct CachedApplication {
    app: Application,
    path: PathBuf,
    categories: Vec<String>,
    /// Commande de désinstallation issue de UninstallString / QuietUninstallString.
    #[cfg(target_os = "windows")]
    uninstall: Option<String>,
    #[cfg(target_os = "windows")]
    windows_details: WindowsApplicationMetadata,
}

/// Étape d'une désinstallation, transmise au frontend via un événement Tauri.
/// Le frontend s'en sert pour faire évoluer la notification globale.
#[cfg(any(target_os = "linux", target_os = "windows"))]
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum UninstallStep {
    Removing,
    #[cfg(target_os = "linux")]
    Waiting,
    #[cfg(target_os = "windows")]
    Refreshing,
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct UninstallProgress {
    desktop_id: String,
    name: String,
    step: UninstallStep,
}

/// Événement suivi par la notification globale de la page Applications.
#[cfg(any(target_os = "linux", target_os = "windows"))]
const UNINSTALL_STEP_EVENT: &str = "applications-uninstall-step";

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn emit_uninstall_step(app: &tauri::AppHandle, application: &Application, step: UninstallStep) {
    let _ = app.emit(
        UNINSTALL_STEP_EVENT,
        UninstallProgress {
            desktop_id: application.id.clone(),
            name: application.name.clone(),
            step,
        },
    );
}

/// Inventaire conservé en mémoire : il n'est régénéré que sur demande explicite.
#[derive(Default)]
pub struct ApplicationsState {
    entries: RwLock<Option<Vec<CachedApplication>>>,
}

#[tauri::command]
pub async fn list_applications(
    state: tauri::State<'_, ApplicationsState>,
) -> Result<Vec<Application>, String> {
    #[cfg(target_os = "linux")]
    {
        if let Some(entries) = cached_entries(&state)? {
            return Ok(entries.into_iter().map(|entry| entry.app).collect());
        }
        scan_and_store(&state).await
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(entries) = cached_entries(&state)? {
            return Ok(entries.into_iter().map(|entry| entry.app).collect());
        }
        scan_windows_and_store(&state).await
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = state;
        Ok(Vec::new())
    }
}

#[tauri::command]
pub async fn refresh_applications(
    state: tauri::State<'_, ApplicationsState>,
) -> Result<Vec<Application>, String> {
    #[cfg(target_os = "linux")]
    {
        scan_and_store(&state).await
    }

    #[cfg(target_os = "windows")]
    {
        scan_windows_and_store(&state).await
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = state;
        Ok(Vec::new())
    }
}

#[tauri::command]
pub async fn search_applications(
    query: String,
    state: tauri::State<'_, ApplicationsState>,
) -> Result<Vec<Application>, String> {
    // Aucun sous-processus ici : on filtre uniquement le cache mémoire.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        let entries = cached_entries(&state)?.unwrap_or_default();
        Ok(search_cached(entries, &query))
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (query, state);
        Ok(Vec::new())
    }
}

/// Filtre l'inventaire en mémoire sur le nom, l'identifiant, le paquet et les catégories.
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn search_cached(entries: Vec<CachedApplication>, query: &str) -> Vec<Application> {
    let normalized = normalize_search(query);
    let terms: Vec<&str> = normalized.split_whitespace().collect();

    entries
        .into_iter()
        .filter(|entry| {
            if terms.is_empty() {
                return true;
            }
            let haystack = normalize_search(&format!(
                "{} {} {} {}",
                entry.app.name,
                entry.app.id,
                entry.app.package_name,
                entry.categories.join(" ")
            ));
            terms.iter().all(|term| haystack.contains(*term))
        })
        .map(|entry| entry.app)
        .collect()
}

#[tauri::command]
pub async fn get_application_details(
    desktop_id: String,
    state: tauri::State<'_, ApplicationsState>,
) -> Result<ApplicationDetails, String> {
    #[cfg(target_os = "linux")]
    {
        let entry =
            find_cached(&state, &desktop_id)?.ok_or_else(|| "application_not_found".to_string())?;

        blocking(move || details_for_entry(&entry)).await
    }

    #[cfg(target_os = "windows")]
    {
        let entry =
            find_cached(&state, &desktop_id)?.ok_or_else(|| "application_not_found".to_string())?;

        blocking(move || details_for_windows(&entry)).await
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (desktop_id, state);
        Err("unsupported_platform".into())
    }
}

#[tauri::command]
pub async fn uninstall_application(
    desktop_id: String,
    app: tauri::AppHandle,
    state: tauri::State<'_, ApplicationsState>,
) -> Result<bool, String> {
    #[cfg(target_os = "linux")]
    {
        // L'identifiant vient du front : on le valide dans l'inventaire en mémoire.
        let entry =
            find_cached(&state, &desktop_id)?.ok_or_else(|| "application_not_found".to_string())?;

        if entry.app.source == "manuel" {
            return Err("manual_application".into());
        }

        blocking(move || uninstall_entry(&app, &entry)).await?;
        Ok(true)
    }

    #[cfg(target_os = "windows")]
    {
        // L'identifiant vient du front : on le valide dans l'inventaire en mémoire.
        let entry =
            find_cached(&state, &desktop_id)?.ok_or_else(|| "application_not_found".to_string())?;
        let application = entry.app.clone();
        let uninstall_app = app.clone();

        blocking(move || uninstall_windows(&uninstall_app, &entry)).await?;
        // Met à jour immédiatement la liste après la désinstallation.
        emit_uninstall_step(&app, &application, UninstallStep::Refreshing);
        scan_windows_and_store(&state).await?;
        Ok(true)
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (desktop_id, app, state);
        Err("unsupported_platform".into())
    }
}

#[tauri::command]
pub async fn launch_application(
    desktop_id: String,
    state: tauri::State<'_, ApplicationsState>,
) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        // L'identifiant vient du front : on le valide dans l'inventaire en mémoire.
        let entry =
            find_cached(&state, &desktop_id)?.ok_or_else(|| "application_not_found".to_string())?;

        blocking(move || launch_entry(&entry)).await
    }

    #[cfg(target_os = "windows")]
    {
        // L'identifiant vient du front : on le valide dans l'inventaire en mémoire.
        let entry =
            find_cached(&state, &desktop_id)?.ok_or_else(|| "application_not_found".to_string())?;

        blocking(move || launch_windows(&entry)).await
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (desktop_id, state);
        Err("unsupported_platform".into())
    }
}

fn cached_entries(state: &ApplicationsState) -> Result<Option<Vec<CachedApplication>>, String> {
    let guard = state
        .entries
        .read()
        .map_err(|_| "inventory_unavailable".to_string())?;
    Ok(guard.clone())
}

fn find_cached(
    state: &ApplicationsState,
    desktop_id: &str,
) -> Result<Option<CachedApplication>, String> {
    Ok(cached_entries(state)?
        .unwrap_or_default()
        .into_iter()
        .find(|entry| entry.app.id == desktop_id))
}

/// Scanne l'inventaire puis remplace le cache mémoire.
#[cfg(target_os = "linux")]
async fn scan_and_store(state: &ApplicationsState) -> Result<Vec<Application>, String> {
    let entries = blocking(scan_inventory).await?;
    let applications: Vec<Application> = entries.iter().map(|entry| entry.app.clone()).collect();

    {
        let mut guard = state
            .entries
            .write()
            .map_err(|_| "inventory_unavailable".to_string())?;
        *guard = Some(entries);
    }

    Ok(applications)
}

/// Scanne les applications Windows installées puis remplace le cache mémoire.
#[cfg(target_os = "windows")]
async fn scan_windows_and_store(state: &ApplicationsState) -> Result<Vec<Application>, String> {
    let entries = blocking(windows_scan_inventory).await?;
    let applications: Vec<Application> = entries.iter().map(|entry| entry.app.clone()).collect();

    {
        let mut guard = state
            .entries
            .write()
            .map_err(|_| "inventory_unavailable".to_string())?;
        *guard = Some(entries);
    }

    Ok(applications)
}

#[cfg(target_os = "linux")]
fn scan_inventory() -> Result<Vec<CachedApplication>, String> {
    let dirs = application_dirs();
    let desktops = current_desktops();
    let parsed = load_visible_entries(&dirs, &desktops);
    let manager = packages::detect_application_manager();
    let source = manager_source(manager);

    let owner_paths: Vec<PathBuf> = parsed
        .iter()
        .filter(|entry| origin_from_path(&entry.path, &entry.entry).is_none())
        .map(|entry| entry.path.clone())
        .collect();
    let owners = find_owners(&owner_paths, manager);
    // Les paquets absents des dépôts officiels viennent de l'AUR : on les
    // attribue à yay quand l'outil est disponible, sinon à pacman.
    let foreign = if manager == Manager::Pacman {
        packages::foreign_packages()
    } else {
        HashSet::new()
    };
    let yay = manager == Manager::Pacman && packages::yay_available();

    let mut entries: Vec<CachedApplication> = parsed
        .into_iter()
        .map(|parsed| {
            if let Some((origin, package_name)) = origin_from_path(&parsed.path, &parsed.entry) {
                build_cached(parsed, origin, package_name)
            } else if let Some(package_name) = owners.get(&parsed.path) {
                let app_source = if manager == Manager::Pacman {
                    packages::source_for_package(package_name, &foreign, yay)
                } else {
                    source
                };
                build_cached(parsed, app_source.to_string(), package_name.clone())
            } else {
                build_cached(parsed, "manuel".to_string(), String::new())
            }
        })
        .collect();

    enrich_entries(&mut entries);
    entries.sort_by(|a, b| {
        a.app
            .name
            .to_lowercase()
            .cmp(&b.app.name.to_lowercase())
            .then_with(|| a.app.id.cmp(&b.app.id))
    });

    Ok(entries)
}

#[cfg(target_os = "linux")]
fn build_cached(parsed: ParsedDesktop, source: String, package_name: String) -> CachedApplication {
    let name = parsed
        .entry
        .localized("Name")
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| parsed.id.trim_end_matches(".desktop").to_string());
    let categories = parsed
        .entry
        .get("Categories")
        .map(split_list)
        .unwrap_or_default();

    CachedApplication {
        app: Application {
            id: parsed.id,
            name,
            package_name,
            version: None,
            size: None,
            source,
            uninstall_available: None,
        },
        path: parsed.path,
        categories,
    }
}

#[cfg(target_os = "linux")]
fn details_for_entry(entry: &CachedApplication) -> Result<ApplicationDetails, String> {
    let content = fs::read_to_string(&entry.path).ok();
    let parsed = content
        .as_deref()
        .map(parse_desktop_entry)
        .unwrap_or_default();

    let name = parsed
        .localized("Name")
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| entry.app.name.clone());
    let categories: Vec<String> = parsed.get("Categories").map(split_list).unwrap_or_default();

    Ok(ApplicationDetails {
        name,
        package_name: entry.app.package_name.clone(),
        version: entry.app.version.clone(),
        size: entry.app.size,
        source: entry.app.source.clone(),
        desktop_file: Some(entry.path.display().to_string()),
        desktop_content: content,
        description: parsed.localized("Comment").filter(|text| !text.is_empty()),
        icon: parsed
            .get("Icon")
            .map(str::to_string)
            .filter(|icon| !icon.is_empty()),
        categories: if categories.is_empty() {
            None
        } else {
            Some(categories)
        },
        exec: parsed
            .get("Exec")
            .map(clean_exec)
            .filter(|exec| !exec.is_empty()),
        publisher: None,
        install_location: None,
        display_icon_path: None,
        install_date: None,
        architecture: None,
        registry_key: None,
        uninstall_available: None,
    })
}

/// L'identifiant a déjà été validé dans le cache ; la commande ne reçoit que des arguments sûrs.
#[cfg(target_os = "linux")]
fn uninstall_entry(app: &tauri::AppHandle, entry: &CachedApplication) -> Result<(), String> {
    let package = entry.app.package_name.as_str();
    if package.is_empty() {
        return Err("missing_package_id".into());
    }

    emit_uninstall_step(app, &entry.app, UninstallStep::Removing);

    match entry.app.source.as_str() {
        "apt" => {
            // `--auto-remove` retire aussi les dépendances devenues inutiles,
            // comme le fait `apt-get autoremove` depuis le Home. L'option évite
            // un second appel à pkexec (donc une seconde demande de mot de passe).
            apt_root(&["remove", "--auto-remove", "-y", package])?;
        }
        "dnf" => {
            run_root(&["dnf", "remove", "-y", package])?;
        }
        "pacman" | "yay" => {
            run_root(&["pacman", "-Rns", "--noconfirm", package])?;
        }
        "flatpak" => {
            run_root(&["flatpak", "uninstall", "-y", package])?;
        }
        "snap" => remove_snap(app, &entry.app, package)?,
        other => {
            eprintln!("Source d'application inconnue : {other}");
            return Err("unknown_source".into());
        }
    };
    Ok(())
}

/// Délai maximal d'attente d'une suppression de snap déjà lancée (instantané des
/// données utilisateur compris, ce qui peut prendre plusieurs minutes).
#[cfg(target_os = "linux")]
const SNAP_REMOVAL_TIMEOUT: Duration = Duration::from_secs(600);

/// Un snap ne doit être nommé qu'avec des minuscules, chiffres, `-` et `_`
/// (les instances parallèles utilisent `_`).
#[cfg(target_os = "linux")]
fn is_valid_snap_name(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == '_')
}

/// `snap remove` échoue si une suppression est déjà en cours pour ce snap
/// (tentative précédente encore active, double clic). On attend alors la fin de
/// cette suppression au lieu de signaler un faux échec.
#[cfg(target_os = "linux")]
fn remove_snap(
    app: &tauri::AppHandle,
    application: &Application,
    package: &str,
) -> Result<(), String> {
    if !is_valid_snap_name(package) {
        return Err("missing_package_id".into());
    }

    let out = exec_root(&["snap", "remove", package])?;
    if out.success {
        return Ok(());
    }

    match out.code {
        Some(126) | Some(127) => return Err("permission_denied".into()),
        _ => {}
    }

    if out.stderr.contains("\"remove-snap\" change in progress") {
        return wait_for_snap_removal(app, application, package);
    }

    out.log_failure();
    if out.stderr.contains("is not installed") {
        Err("application_not_found".into())
    } else if out.stderr.contains("is not removable") || out.stderr.contains("is being used") {
        Err("snap_in_use".into())
    } else {
        Err("command_failed".into())
    }
}

#[cfg(target_os = "linux")]
fn wait_for_snap_removal(
    app: &tauri::AppHandle,
    application: &Application,
    package: &str,
) -> Result<(), String> {
    emit_uninstall_step(app, application, UninstallStep::Waiting);

    let mut remaining = SNAP_REMOVAL_TIMEOUT.as_secs();
    while remaining > 0 {
        std::thread::sleep(Duration::from_secs(1));
        remaining -= 1;

        if !snap_is_installed(package) {
            return Ok(());
        }
        // Plus aucune opération en cours alors que le snap est toujours là :
        // la suppression existante a échoué, inutile d'attendre davantage.
        if snap_changes_finished() {
            return Err("command_failed".into());
        }
    }
    Err("snap_change_in_progress".into())
}

#[cfg(target_os = "linux")]
fn snap_is_installed(package: &str) -> bool {
    Command::new("snap")
        .args(["list", package])
        .env("LC_ALL", "C")
        .output()
        .map(|out| out.status.success())
        .unwrap_or(true)
}

/// Vrai si `snap changes` ne montre plus aucune opération active. Les statuts
/// du démon sont stables (non traduits) : Done, Error, Undone, Abort.
#[cfg(target_os = "linux")]
fn snap_changes_finished() -> bool {
    let Ok(out) = Command::new("snap")
        .arg("changes")
        .env("LC_ALL", "C")
        .output()
    else {
        return false;
    };

    changes_are_finished(&String::from_utf8_lossy(&out.stdout))
}

/// Vrai si toutes les lignes de `snap changes` sont dans un état terminal.
#[cfg(target_os = "linux")]
fn changes_are_finished(output: &str) -> bool {
    let mut saw_change = false;
    for line in output.lines().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        saw_change = true;
        let Some(status) = line.split_whitespace().nth(1) else {
            return false;
        };
        if !matches!(status, "Done" | "Error" | "Undone" | "Abort") {
            return false;
        }
    }
    saw_change
}

/// `gio launch` applique les règles XDG du fichier `.desktop` (Exec, Terminal,
/// Path). En son absence, on exécute directement la commande déclarée.
#[cfg(target_os = "linux")]
fn launch_entry(entry: &CachedApplication) -> Result<(), String> {
    if Command::new("gio")
        .arg("launch")
        .arg(&entry.path)
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
    {
        return Ok(());
    }

    let content = fs::read_to_string(&entry.path).map_err(|_| "launch_failed".to_string())?;
    let exec = parse_desktop_entry(&content)
        .get("Exec")
        .map(clean_exec)
        .filter(|exec| !exec.is_empty())
        .ok_or_else(|| "launch_failed".to_string())?;

    Command::new("sh")
        .arg("-c")
        .arg(exec)
        .spawn()
        .map(|_| ())
        .map_err(|_| "launch_failed".to_string())
}

// ---------- Applications Windows ----------

/// Clé de désinstallation, commune aux deux ruches et aux deux vues du registre.
#[cfg(target_os = "windows")]
const UNINSTALL_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";

/// Une entrée de la clé Uninstall, avant filtrage et dédoublonnage.
#[cfg(target_os = "windows")]
#[derive(Debug, Clone)]
struct WindowsRegistryEntry {
    id: String,
    name: String,
    version: Option<String>,
    size: Option<u64>,
    uninstall: Option<String>,
    install_location: Option<String>,
    publisher: Option<String>,
    display_icon: Option<String>,
    comments: Option<String>,
    install_date: Option<String>,
    architecture: String,
}

/// Lit les quatre vues du registre et construit l'inventaire Windows.
///
/// `winreg` remplace PowerShell : pas de fenêtre console, pas d'encodage OEM, pas
/// de dépendance à l'ExecutionPolicy. Chaque valeur est décodée selon son type
/// réel (`REG_SZ`, `REG_EXPAND_SZ`, `REG_DWORD`…) au lieu d'être convertie à
/// l'aveugle.
#[cfg(target_os = "windows")]
fn windows_scan_inventory() -> Result<Vec<CachedApplication>, String> {
    let mut skipped: HashMap<&'static str, usize> = HashMap::new();
    let mut raw: Vec<WindowsRegistryEntry> = Vec::new();

    // HKLM = installé pour la machine, HKCU = installé pour l'utilisateur seul.
    // Chaque ruche est lue dans la vue 64 bits puis dans la vue 32 bits.
    for (root, scope) in [(HKEY_LOCAL_MACHINE, "Machine"), (HKEY_CURRENT_USER, "User")] {
        for (view, architecture) in [(KEY_WOW64_64KEY, "64-bit"), (KEY_WOW64_32KEY, "32-bit")] {
            match read_uninstall_hive(root, view, scope, architecture, &mut skipped) {
                Ok(mut entries) => raw.append(&mut entries),
                Err(error) => {
                    eprintln!("Applications Windows : {scope} {architecture} illisible ({error})");
                }
            }
        }
    }

    for (reason, count) in &skipped {
        eprintln!("Applications Windows : {count} entrée(s) ignorée(s) — {reason}");
    }

    let mut seen: HashSet<String> = HashSet::new();
    let mut duplicates = 0usize;
    let mut entries: Vec<CachedApplication> = Vec::new();

    for entry in raw {
        // Un même programme est souvent publié dans la vue 64 bits et dans la vue
        // 32 bits (parfois pour la machine et pour l'utilisateur) : nom + version
        // suffisent à reconnaître un doublon.
        let key = format!(
            "{}\u{1}{}",
            entry.name.to_lowercase(),
            entry.version.as_deref().unwrap_or_default().to_lowercase()
        );
        if !seen.insert(key) {
            duplicates += 1;
            continue;
        }

        let id = entry.id;
        entries.push(CachedApplication {
            app: Application {
                id: id.clone(),
                name: entry.name,
                package_name: id,
                version: entry.version,
                size: entry.size,
                source: "windows".to_string(),
                uninstall_available: Some(entry.uninstall.is_some()),
            },
            // UninstallString n'est pas le chemin de lancement de l'application.
            path: PathBuf::new(),
            categories: Vec::new(),
            uninstall: entry.uninstall,
            windows_details: WindowsApplicationMetadata {
                publisher: entry.publisher,
                install_location: entry.install_location,
                display_icon: entry.display_icon,
                comments: entry.comments,
                install_date: entry.install_date,
                architecture: Some(entry.architecture),
            },
        });
    }

    eprintln!(
        "Applications Windows : {} application(s) retenue(s), {duplicates} doublon(s) ignoré(s)",
        entries.len()
    );

    // Les paquets MSIX/Store n'apparaissent pas dans la clé Uninstall.
    entries.extend(windows_store_inventory());

    entries.sort_by(|a, b| {
        a.app
            .name
            .to_lowercase()
            .cmp(&b.app.name.to_lowercase())
            .then_with(|| a.app.id.cmp(&b.app.id))
    });

    Ok(entries)
}

/// Énumère les sous-clés d'une vue du registre et garde les applications visibles.
#[cfg(target_os = "windows")]
fn read_uninstall_hive(
    root: HKEY,
    view: u32,
    scope: &str,
    architecture: &str,
    skipped: &mut HashMap<&'static str, usize>,
) -> std::io::Result<Vec<WindowsRegistryEntry>> {
    let key = match RegKey::predef(root).open_subkey_with_flags(UNINSTALL_KEY, KEY_READ | view) {
        Ok(key) => key,
        // HKCU\SOFTWARE\WOW6432Node n'existe pas sur beaucoup de machines :
        // une ruche absente n'est pas une erreur.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };

    let mut entries = Vec::new();
    let mut scanned = 0usize;
    for item in key.enum_keys() {
        let subkey_name = match item {
            Ok(name) => name,
            Err(error) => {
                eprintln!(
                    "Applications Windows : sous-clé illisible dans {scope} {architecture} ({error})"
                );
                continue;
            }
        };
        scanned += 1;

        // La vue WOW64 est héritée du handle parent : KEY_READ suffit ici.
        let subkey = match key.open_subkey_with_flags(&subkey_name, KEY_READ) {
            Ok(subkey) => subkey,
            Err(error) => {
                eprintln!(
                    "Applications Windows : {scope} {architecture}\\{subkey_name} illisible ({error})"
                );
                continue;
            }
        };

        match read_uninstall_entry(&subkey, &subkey_name, scope, architecture) {
            Ok(entry) => entries.push(entry),
            Err(reason) => *skipped.entry(reason).or_default() += 1,
        }
    }

    eprintln!(
        "Applications Windows : {scope} {architecture} → {scanned} sous-clé(s) lue(s), {} retenue(s)",
        entries.len()
    );

    Ok(entries)
}

/// Lit une entrée et applique un filtre volontairement conservateur : seuls les
/// composants système et les mises à jour Windows sont écartés.
#[cfg(target_os = "windows")]
fn read_uninstall_entry(
    subkey: &RegKey,
    subkey_name: &str,
    scope: &str,
    architecture: &str,
) -> Result<WindowsRegistryEntry, &'static str> {
    let name = read_text(subkey, "DisplayName").unwrap_or_default();
    if name.is_empty() {
        return Err("sans DisplayName");
    }

    if read_u32(subkey, "SystemComponent") == Some(1) {
        return Err("composant système (SystemComponent)");
    }

    if read_text(subkey, "ParentKeyName").is_some_and(|value| !value.is_empty()) {
        return Err("correctif rattaché à un parent (ParentKeyName)");
    }

    if let Some(release) = read_text(subkey, "ReleaseType") {
        if is_update_release_type(&release) {
            return Err("mise à jour Windows (ReleaseType)");
        }
    }

    if looks_like_kb_update(&name) {
        return Err("mise à jour Windows (KB)");
    }

    let mut uninstall =
        read_text(subkey, "UninstallString").or_else(|| read_text(subkey, "QuietUninstallString"));
    if read_u32(subkey, "WindowsInstaller") == Some(1) {
        // Certaines entrées MSI publient /I (maintenance) au lieu de /X (suppression).
        uninstall = uninstall.map(normalize_msi_uninstall);
    }

    let display_icon = read_text(subkey, "DisplayIcon");
    // InstallLocation est souvent vide : on retombe sur le dossier de l'exécutable.
    let install_location = read_text(subkey, "InstallLocation").or_else(|| {
        launch_command_from_display_icon(display_icon.as_deref()).and_then(|exe| {
            Path::new(&exe)
                .parent()
                .map(|dir| dir.display().to_string())
        })
    });

    Ok(WindowsRegistryEntry {
        id: format!("{scope}|{architecture}|{subkey_name}"),
        name,
        version: read_text(subkey, "DisplayVersion"),
        // EstimatedSize est exprimé en Kio.
        size: read_u32(subkey, "EstimatedSize").map(|kib| u64::from(kib) * 1024),
        uninstall,
        install_location,
        publisher: read_text(subkey, "Publisher"),
        display_icon,
        comments: read_text(subkey, "Comments"),
        install_date: read_text(subkey, "InstallDate").map(|value| format_install_date(&value)),
        architecture: architecture.to_string(),
    })
}

/// Décode une valeur du registre selon son type réel, sans supposer `REG_SZ`.
#[cfg(target_os = "windows")]
fn decode_reg_value(value: &RegValue) -> Option<String> {
    match value.vtype {
        REG_SZ | REG_EXPAND_SZ | REG_MULTI_SZ => {
            let mut units: Vec<u16> = Vec::with_capacity(value.bytes.len() / 2);
            let mut index = 0;
            while index + 1 < value.bytes.len() {
                units.push(u16::from_le_bytes([
                    value.bytes[index],
                    value.bytes[index + 1],
                ]));
                index += 2;
            }
            while units.last() == Some(&0) {
                units.pop();
            }
            // REG_MULTI_SZ sépare ses chaînes par des octets nuls.
            let text = String::from_utf16_lossy(&units)
                .split('\0')
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("; ");
            let text = text.trim();
            (!text.is_empty()).then(|| text.to_string())
        }
        REG_DWORD if value.bytes.len() >= 4 => Some(
            u32::from_le_bytes([
                value.bytes[0],
                value.bytes[1],
                value.bytes[2],
                value.bytes[3],
            ])
            .to_string(),
        ),
        _ => None,
    }
}

/// Lit une valeur texte ; une valeur absente n'est pas une erreur.
#[cfg(target_os = "windows")]
fn read_text(key: &RegKey, name: &str) -> Option<String> {
    match key.get_raw_value(name) {
        Ok(value) => decode_reg_value(&value),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            eprintln!("Applications Windows : valeur {name} illisible ({error})");
            None
        }
    }
}

/// Lit un nombre (`REG_DWORD`, ou une chaîne numérique écrite par un installateur).
#[cfg(target_os = "windows")]
fn read_u32(key: &RegKey, name: &str) -> Option<u32> {
    match key.get_raw_value(name) {
        Ok(value) if value.vtype == REG_DWORD && value.bytes.len() >= 4 => {
            Some(u32::from_le_bytes([
                value.bytes[0],
                value.bytes[1],
                value.bytes[2],
                value.bytes[3],
            ]))
        }
        Ok(value) if matches!(value.vtype, REG_SZ | REG_EXPAND_SZ) => {
            decode_reg_value(&value)?.trim().parse().ok()
        }
        Ok(_) => None,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            eprintln!("Applications Windows : valeur {name} illisible ({error})");
            None
        }
    }
}

/// `ReleaseType` des correctifs publiés dans la clé Uninstall.
#[cfg(any(target_os = "windows", test))]
fn is_update_release_type(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "update" | "update rollup" | "security update" | "hotfix" | "servicepack" | "service pack"
    )
}

/// Une entrée dont le nom est exactement `KB` suivi de chiffres est un correctif.
#[cfg(any(target_os = "windows", test))]
fn looks_like_kb_update(name: &str) -> bool {
    let mut chars = name.trim().chars();
    let prefix = (chars.next(), chars.next());
    let rest = chars.as_str();

    matches!(prefix, (Some(k), Some(b)) if k.eq_ignore_ascii_case(&'K') && b.eq_ignore_ascii_case(&'B'))
        && !rest.is_empty()
        && rest.chars().all(|ch| ch.is_ascii_digit())
}

/// Remplace l'option MSI `/I` (maintenance) par `/X` (désinstallation).
#[cfg(any(target_os = "windows", test))]
fn normalize_msi_uninstall(command: String) -> String {
    let chars: Vec<char> = command.chars().collect();
    let mut result = String::with_capacity(command.len());
    let mut index = 0;

    while index < chars.len() {
        let current = chars[index];
        let is_switch = matches!(current, '/' | '-');
        if is_switch && index + 1 < chars.len() && chars[index + 1].eq_ignore_ascii_case(&'i') {
            let mut next = index + 2;
            while next < chars.len() && chars[next].is_whitespace() {
                next += 1;
            }
            if next < chars.len() && chars[next] == '{' {
                result.push(current);
                result.push('X');
                index += 2;
                continue;
            }
        }
        result.push(current);
        index += 1;
    }

    result
}

/// `InstallDate` est stocké au format `AAAAMMJJ` ; l'interface attend une date lisible.
#[cfg(any(target_os = "windows", test))]
fn format_install_date(raw: &str) -> String {
    let raw = raw.trim();
    if raw.len() == 8 && raw.chars().all(|ch| ch.is_ascii_digit()) {
        let (year, rest) = raw.split_at(4);
        let (month, day) = rest.split_at(2);
        return format!("{day}/{month}/{year}");
    }
    raw.to_string()
}

/// Script minimal pour les paquets MSIX/Store, absents de la clé Uninstall.
/// La sortie est un flux TSV (jamais du JSON) : pas de cas « objet seul au lieu
/// d'un tableau » à gérer.
#[cfg(target_os = "windows")]
const WINDOWS_STORE_APPS_SCRIPT: &str = r#"
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false

function ConvertTo-SafeField([object]$Value) {
    if ($null -eq $Value) { return '' }
    return ([string]$Value -replace "[`t`r`n]", ' ').Trim()
}

Get-AppxPackage -PackageTypeFilter Main -ErrorAction SilentlyContinue |
    Where-Object { -not $_.IsFramework -and $_.SignatureKind -ne 'System' } |
    ForEach-Object {
        $name = ConvertTo-SafeField $_.DisplayName
        if ([string]::IsNullOrWhiteSpace($name) -or $name -like 'ms-resource:*') {
            $name = ConvertTo-SafeField $_.Name
        }
        if ([string]::IsNullOrWhiteSpace($name)) { return }

        $fields = @(
            (ConvertTo-SafeField $_.PackageFullName),
            $name,
            (ConvertTo-SafeField $_.Version),
            (ConvertTo-SafeField $_.PublisherDisplayName),
            (ConvertTo-SafeField $_.InstallLocation)
        )
        [Console]::Out.WriteLine(($fields -join "`t"))
    }
"#;

/// Liste les paquets Microsoft Store de l'utilisateur courant. Un échec de
/// PowerShell ne doit jamais faire échouer l'inventaire du registre.
#[cfg(target_os = "windows")]
fn windows_store_inventory() -> Vec<CachedApplication> {
    let output = match Command::new("powershell.exe")
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            WINDOWS_STORE_APPS_SCRIPT,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        Ok(output) => output,
        Err(error) => {
            eprintln!("Applications Windows : Get-AppxPackage indisponible ({error})");
            return Vec::new();
        }
    };

    if !output.status.success() {
        eprintln!(
            "Applications Windows : Get-AppxPackage a échoué ({})",
            String::from_utf8_lossy(&output.stderr).trim()
        );
        return Vec::new();
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut entries = Vec::new();

    for line in stdout.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 5 {
            continue;
        }

        let full_name = fields[0].trim();
        let name = fields[1].trim();
        if full_name.is_empty() || name.is_empty() {
            continue;
        }

        let optional = |value: &str| (!value.is_empty()).then(|| value.to_string());
        entries.push(CachedApplication {
            app: Application {
                id: format!("store|{full_name}"),
                name: name.to_string(),
                package_name: full_name.to_string(),
                version: optional(fields[2].trim()),
                size: None,
                source: "store".to_string(),
                // Remove-AppxPackage n'est pas branché sur ce chemin pour l'instant.
                uninstall_available: Some(false),
            },
            path: PathBuf::new(),
            categories: Vec::new(),
            uninstall: None,
            windows_details: WindowsApplicationMetadata {
                publisher: optional(fields[3].trim()),
                install_location: optional(fields[4].trim()),
                display_icon: None,
                comments: None,
                install_date: None,
                architecture: None,
            },
        });
    }

    eprintln!(
        "Applications Windows : {} paquet(s) Microsoft Store",
        entries.len()
    );
    entries
}

/// Le registre de désinstallation ne fournit pas un chemin de lancement fiable.
/// Ne jamais lancer par erreur l'exécutable du désinstalleur.
#[cfg(target_os = "windows")]
fn launch_windows(_entry: &CachedApplication) -> Result<(), String> {
    Err("launch_not_supported".into())
}

/// Exécute la commande enregistrée par l'installateur sans faire apparaître cmd.exe.
#[cfg(target_os = "windows")]
fn uninstall_windows(app: &tauri::AppHandle, entry: &CachedApplication) -> Result<(), String> {
    let Some(uninstall) = entry.uninstall.as_deref() else {
        return Err("missing_package_id".into());
    };
    if uninstall.trim().is_empty() {
        return Err("missing_package_id".into());
    }

    emit_uninstall_step(app, &entry.app, UninstallStep::Removing);

    let status = Command::new("cmd.exe")
        .args(["/D", "/C", uninstall])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| {
            eprintln!("Impossible de lancer le désinstalleur : {e}");
            "command_failed".to_string()
        })?;

    // 1641 et 3010 sont des codes Windows Installer indiquant une réussite
    // nécessitant (ou ayant déclenché) un redémarrage.
    match status.code() {
        Some(0 | 1641 | 3010) => Ok(()),
        _ => Err("command_failed".into()),
    }
}

#[cfg(target_os = "windows")]
fn details_for_windows(entry: &CachedApplication) -> Result<ApplicationDetails, String> {
    let details = &entry.windows_details;

    Ok(ApplicationDetails {
        name: entry.app.name.clone(),
        package_name: entry.app.package_name.clone(),
        version: entry.app.version.clone(),
        size: entry.app.size,
        source: entry.app.source.clone(),
        // Les champs .desktop / Exec ne s'appliquent pas aux entrées du registre Windows.
        desktop_file: None,
        desktop_content: None,
        description: details.comments.clone(),
        // DisplayIcon est un chemin Windows, pas une URL image utilisable directement par le WebView.
        icon: None,
        categories: None,
        exec: launch_command_from_display_icon(details.display_icon.as_deref()),
        publisher: details.publisher.clone(),
        install_location: details.install_location.clone(),
        display_icon_path: details.display_icon.clone(),
        install_date: details.install_date.clone(),
        architecture: details.architecture.clone(),
        registry_key: Some(entry.app.id.clone()),
        uninstall_available: Some(entry.uninstall.is_some()),
    })
}

/// DisplayIcon pointe souvent vers l'exécutable de l'application, parfois suivi
/// d'un index d'icône (`,0`). On ne l'expose que pour un vrai `.exe` : le
/// sélecteur d'application de la page Démarrage a besoin d'une commande.
#[cfg(any(target_os = "windows", test))]
fn launch_command_from_display_icon(icon: Option<&str>) -> Option<String> {
    let icon = icon?.trim();
    if icon.is_empty() {
        return None;
    }

    // DisplayIcon vaut « C:\...\app.exe », « C:\...\app.exe,0 » ou
    // « "C:\...\app.exe",0 ». Un chemin peut lui-même contenir une virgule :
    // on ne retire la fin que si elle ressemble vraiment à un index d'icône.
    let path = match icon.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or_default(),
        None => icon
            .rsplit_once(',')
            .filter(|(_, index)| {
                let index = index.trim();
                !index.is_empty() && index.chars().all(|ch| ch.is_ascii_digit())
            })
            .map(|(path, _)| path)
            .unwrap_or(icon),
    }
    .trim();

    path.to_ascii_lowercase()
        .ends_with(".exe")
        .then(|| path.to_string())
}

// ---------- Découverte des fichiers .desktop ----------

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, Default)]
struct DesktopEntry {
    values: HashMap<String, String>,
}

#[cfg(target_os = "linux")]
impl DesktopEntry {
    fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    fn localized(&self, key: &str) -> Option<String> {
        for locale in locale_candidates() {
            if let Some(value) = self.values.get(&format!("{key}[{locale}]")) {
                let value = value.trim();
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
        self.get(key)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    }

    fn boolean(&self, key: &str) -> bool {
        self.get(key)
            .map(|value| value.trim().eq_ignore_ascii_case("true"))
            .unwrap_or(false)
    }
}

#[cfg(target_os = "linux")]
#[derive(Debug)]
struct ParsedDesktop {
    id: String,
    path: PathBuf,
    entry: DesktopEntry,
}

#[cfg(target_os = "linux")]
fn application_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let home = dirs::home_dir();

    let data_home = env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|home| home.join(".local/share")));
    if let Some(data_home) = data_home {
        dirs.push(data_home.join("applications"));
    }

    match env::var_os("XDG_DATA_DIRS").filter(|value| !value.is_empty()) {
        Some(value) => {
            for dir in env::split_paths(&value) {
                dirs.push(dir.join("applications"));
            }
        }
        None => {
            dirs.push(PathBuf::from("/usr/share/applications"));
            dirs.push(PathBuf::from("/usr/local/share/applications"));
            dirs.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
            if let Some(home) = &home {
                dirs.push(home.join(".local/share/flatpak/exports/share/applications"));
            }
            dirs.push(PathBuf::from("/var/lib/snapd/desktop/applications"));
        }
    }

    let mut seen = HashSet::new();
    dirs.retain(|dir| seen.insert(dir.clone()));
    dirs
}

#[cfg(target_os = "linux")]
fn current_desktops() -> Vec<String> {
    env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .split(':')
        .map(str::trim)
        .filter(|desktop| !desktop.is_empty())
        .map(str::to_string)
        .collect()
}

/// Charge les entrées visibles de chaque dossier, en respectant la priorité utilisateur > système.
#[cfg(target_os = "linux")]
fn load_visible_entries(dirs: &[PathBuf], desktops: &[String]) -> Vec<ParsedDesktop> {
    let mut seen = HashSet::new();
    let mut entries = Vec::new();

    for dir in dirs {
        let mut files = Vec::new();
        collect_desktop_files(dir, &mut files);
        files.sort();

        for path in files {
            let id = desktop_id(dir, &path);
            // Un fichier utilisateur masque toujours l'entrée système de même ID.
            if !seen.insert(id.clone()) {
                continue;
            }

            let Some(entry) = read_desktop_entry(&path) else {
                continue;
            };
            if is_visible(&entry, desktops) {
                entries.push(ParsedDesktop { id, path, entry });
            }
        }
    }

    entries
}

#[cfg(target_os = "linux")]
fn collect_desktop_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };

    for item in read_dir.flatten() {
        let name = item.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }

        let path = item.path();
        if item.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            collect_desktop_files(&path, files);
        } else if path.is_file() && path.extension().and_then(|ext| ext.to_str()) == Some("desktop")
        {
            files.push(path);
        }
    }
}

#[cfg(target_os = "linux")]
fn desktop_id(dir: &Path, path: &Path) -> String {
    path.strip_prefix(dir)
        .unwrap_or(path)
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(target_os = "linux")]
fn read_desktop_entry(path: &Path) -> Option<DesktopEntry> {
    fs::read_to_string(path)
        .ok()
        .map(|content| parse_desktop_entry(&content))
}

#[cfg(target_os = "linux")]
fn parse_desktop_entry(content: &str) -> DesktopEntry {
    let mut entry = DesktopEntry::default();
    let mut in_main_group = false;

    for raw_line in content.lines() {
        let line = raw_line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if line.starts_with('[') && line.ends_with(']') {
            in_main_group = &line[1..line.len() - 1] == "Desktop Entry";
            continue;
        }

        if !in_main_group {
            continue;
        }

        if let Some((key, value)) = line.split_once('=') {
            entry
                .values
                .insert(key.trim().to_string(), value.trim().to_string());
        }
    }

    entry
}

#[cfg(target_os = "linux")]
fn is_visible(entry: &DesktopEntry, desktops: &[String]) -> bool {
    if !entry
        .get("Type")
        .map(|kind| kind.eq_ignore_ascii_case("Application"))
        .unwrap_or(false)
    {
        return false;
    }

    if entry.boolean("NoDisplay") || entry.boolean("Hidden") {
        return false;
    }

    let only_show_in = entry.get("OnlyShowIn").map(split_list).unwrap_or_default();
    if !only_show_in.is_empty()
        && !only_show_in.iter().any(|wanted| {
            desktops
                .iter()
                .any(|current| current.eq_ignore_ascii_case(wanted))
        })
    {
        return false;
    }

    let not_show_in = entry.get("NotShowIn").map(split_list).unwrap_or_default();
    if not_show_in.iter().any(|blocked| {
        desktops
            .iter()
            .any(|current| current.eq_ignore_ascii_case(blocked))
    }) {
        return false;
    }

    if let Some(try_exec) = entry.get("TryExec") {
        if !try_exec_exists(try_exec) {
            return false;
        }
    }

    true
}

#[cfg(target_os = "linux")]
fn split_list(value: &str) -> Vec<String> {
    value
        .split(';')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(target_os = "linux")]
fn try_exec_exists(value: &str) -> bool {
    let command = value.split_whitespace().next().unwrap_or_default();
    if command.is_empty() {
        return false;
    }

    let path = Path::new(command);
    if path.is_absolute() || command.contains('/') {
        return path.is_file();
    }

    env::var_os("PATH")
        .map(|paths| env::split_paths(&paths).any(|dir| dir.join(command).is_file()))
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
fn locale_candidates() -> Vec<String> {
    let mut candidates = Vec::new();
    for language in gio::glib::language_names() {
        let language = language.as_str();
        if language == "C" || language == "POSIX" {
            continue;
        }

        let without_encoding = language.split('.').next().unwrap_or(language);
        let without_modifier = without_encoding
            .split('@')
            .next()
            .unwrap_or(without_encoding);
        let short = without_modifier
            .split('_')
            .next()
            .unwrap_or(without_modifier);

        for candidate in [language, without_encoding, without_modifier, short] {
            if !candidate.is_empty()
                && !candidates
                    .iter()
                    .any(|existing: &String| existing == candidate)
            {
                candidates.push(candidate.to_string());
            }
        }
    }
    candidates
}

/// Retire les codes de champ XDG (`%U`, `%f`, `%i`, etc.) du champ Exec.
#[cfg(target_os = "linux")]
pub(crate) fn clean_exec(exec: &str) -> String {
    const FIELD_CODES: &[char] = &[
        'f', 'F', 'u', 'U', 'i', 'c', 'k', 'd', 'D', 'n', 'N', 'v', 'm',
    ];

    let mut cleaned = String::new();
    let mut chars = exec.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            cleaned.push(ch);
            continue;
        }

        match chars.peek().copied() {
            Some('%') => {
                chars.next();
                cleaned.push('%');
            }
            Some(code) if FIELD_CODES.contains(&code) => {
                chars.next();
            }
            Some(_) => cleaned.push('%'),
            None => cleaned.push('%'),
        }
    }

    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------- Origine et propriétaire des paquets ----------

#[cfg(target_os = "linux")]
fn origin_from_path(path: &Path, entry: &DesktopEntry) -> Option<(String, String)> {
    let path_text = path.to_string_lossy();

    if path_text.contains("/flatpak/exports/") {
        let app_id = path.file_stem()?.to_string_lossy().to_string();
        return Some(("flatpak".to_string(), app_id));
    }

    if path_text.starts_with("/var/lib/snapd/desktop/") {
        // `X-SnapInstanceName` est la source fiable ; le préfixe du nom de fichier
        // ne suffit pas pour les instances parallèles (nom contenant `_`).
        let snap_name = entry
            .get("X-SnapInstanceName")
            .map(str::trim)
            .filter(|name| is_valid_snap_name(name))
            .map(str::to_string)
            .or_else(|| {
                let file_stem = path.file_stem()?.to_string_lossy();
                let prefix = file_stem.split('_').next().unwrap_or(&file_stem);
                is_valid_snap_name(prefix).then(|| prefix.to_string())
            })?;
        return Some(("snap".to_string(), snap_name));
    }

    None
}

#[cfg(target_os = "linux")]
fn manager_source(manager: Manager) -> &'static str {
    match manager {
        Manager::Apt => "apt",
        Manager::Dnf => "dnf",
        Manager::Pacman => "pacman",
        Manager::None => "manuel",
    }
}

/// Une seule commande groupée par gestionnaire pour retrouver les paquets propriétaires.
#[cfg(target_os = "linux")]
fn find_owners(paths: &[PathBuf], manager: Manager) -> HashMap<PathBuf, String> {
    if paths.is_empty() {
        return HashMap::new();
    }

    match manager {
        Manager::Apt => dpkg_owners(paths),
        Manager::Pacman => pacman_owners(paths),
        Manager::Dnf => rpm_owners(paths),
        Manager::None => HashMap::new(),
    }
}

#[cfg(target_os = "linux")]
fn dpkg_owners(paths: &[PathBuf]) -> HashMap<PathBuf, String> {
    let wanted: HashSet<PathBuf> = paths.iter().cloned().collect();
    let mut owners = HashMap::new();

    let Ok(entries) = fs::read_dir("/var/lib/dpkg/info") else {
        return owners;
    };

    for item in entries.flatten() {
        let list_path = item.path();
        if list_path.extension().and_then(|ext| ext.to_str()) != Some("list") {
            continue;
        }

        let Some(file_stem) = list_path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        // Les fichiers .list peuvent être nommés « paquet:architecture.list ».
        let package = file_stem.split(':').next().unwrap_or(file_stem).to_string();

        let Ok(content) = fs::read_to_string(&list_path) else {
            continue;
        };
        for line in content.lines() {
            let candidate = PathBuf::from(line.trim());
            if wanted.contains(&candidate) {
                owners.entry(candidate).or_insert_with(|| package.clone());
            }
        }

        if owners.len() == wanted.len() {
            break;
        }
    }

    owners
}

#[cfg(target_os = "linux")]
fn pacman_owners(paths: &[PathBuf]) -> HashMap<PathBuf, String> {
    let mut command = Command::new("pacman");
    command.arg("-Qo");
    for path in paths {
        command.arg(path);
    }

    let Ok(output) = command.env("LC_ALL", "C").output() else {
        return HashMap::new();
    };

    let mut owners = HashMap::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let Some((file, rest)) = line.split_once(" is owned by ") else {
            continue;
        };
        let Some(package) = rest.split_whitespace().next() else {
            continue;
        };
        owners.insert(PathBuf::from(file.trim()), package.to_string());
    }
    owners
}

#[cfg(target_os = "linux")]
fn rpm_owners(paths: &[PathBuf]) -> HashMap<PathBuf, String> {
    let mut command = Command::new("rpm");
    command.args(["-qf", "--qf", "%{NAME}\t%{VERSION}-%{RELEASE}\n"]);
    for path in paths {
        command.arg(path);
    }

    let Ok(output) = command.env("LC_ALL", "C").output() else {
        return HashMap::new();
    };

    // rpm signale sur stderr les fichiers non possédés : on les retire de la liste,
    // puis stdout reste aligné avec les chemins restants.
    let mut rejected = HashSet::new();
    for line in String::from_utf8_lossy(&output.stderr).lines() {
        if let Some(path) = rpm_error_path(line) {
            rejected.insert(path.to_string());
        }
    }

    let remaining: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| !rejected.contains(path.to_string_lossy().as_ref()))
        .collect();

    let mut owners = HashMap::new();
    for (path, line) in remaining
        .into_iter()
        .zip(String::from_utf8_lossy(&output.stdout).lines())
    {
        let Some((package, _)) = line.split_once('\t') else {
            continue;
        };
        let package = package.trim();
        if !package.is_empty() {
            owners.insert(path.clone(), package.to_string());
        }
    }
    owners
}

#[cfg(target_os = "linux")]
fn rpm_error_path(line: &str) -> Option<&str> {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix("error: file ") {
        return rest.split(':').next().map(str::trim);
    }
    if let Some(rest) = line.strip_prefix("file ") {
        return rest
            .strip_suffix(" is not owned by any package")
            .map(str::trim);
    }
    None
}

// ---------- Enrichissement (version, taille) ----------

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, Default)]
struct PackageMeta {
    version: Option<String>,
    size: Option<u64>,
}

#[cfg(target_os = "linux")]
fn enrich_entries(entries: &mut [CachedApplication]) {
    let needs_apt = entries.iter().any(|entry| entry.app.source == "apt");
    let needs_dnf = entries.iter().any(|entry| entry.app.source == "dnf");
    let needs_pacman = entries
        .iter()
        .any(|entry| entry.app.source == "pacman" || entry.app.source == "yay");
    let needs_flatpak = entries.iter().any(|entry| entry.app.source == "flatpak");
    let needs_snap = entries.iter().any(|entry| entry.app.source == "snap");

    let apt = if needs_apt {
        apt_metadata()
    } else {
        HashMap::new()
    };
    let dnf = if needs_dnf {
        rpm_metadata()
    } else {
        HashMap::new()
    };
    let pacman = if needs_pacman {
        pacman_metadata()
    } else {
        HashMap::new()
    };
    let flatpak = if needs_flatpak {
        flatpak_metadata()
    } else {
        HashMap::new()
    };
    let snap = if needs_snap {
        snap_metadata()
    } else {
        HashMap::new()
    };

    for entry in entries {
        let meta = match entry.app.source.as_str() {
            "apt" => apt.get(&entry.app.package_name),
            "dnf" => dnf.get(&entry.app.package_name),
            "pacman" | "yay" => pacman.get(&entry.app.package_name),
            "flatpak" => flatpak.get(&entry.app.package_name),
            "snap" => snap.get(&entry.app.package_name),
            _ => None,
        };

        if let Some(meta) = meta {
            entry.app.version = meta.version.clone();
            entry.app.size = meta.size;
        }
    }
}

#[cfg(target_os = "linux")]
fn apt_metadata() -> HashMap<String, PackageMeta> {
    let output = Command::new("dpkg-query")
        .args(["-W", "-f=${Package}\t${Version}\t${Installed-Size}\n"])
        .env("LC_ALL", "C")
        .output();

    let Ok(output) = output else {
        return HashMap::new();
    };

    let mut metadata = HashMap::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let mut fields = line.splitn(3, '\t');
        let Some(package) = fields.next() else {
            continue;
        };
        let version = fields.next().unwrap_or_default().trim();
        let size = fields.next().unwrap_or_default();

        metadata.insert(
            package.trim().to_string(),
            PackageMeta {
                version: (!version.is_empty()).then(|| version.to_string()),
                size: parse_installed_size(size),
            },
        );
    }
    metadata
}

#[cfg(target_os = "linux")]
fn rpm_metadata() -> HashMap<String, PackageMeta> {
    let output = Command::new("rpm")
        .args(["-qa", "--qf", "%{NAME}\t%{VERSION}-%{RELEASE}\t%{SIZE}\n"])
        .env("LC_ALL", "C")
        .output();

    let Ok(output) = output else {
        return HashMap::new();
    };

    let mut metadata = HashMap::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let mut fields = line.splitn(3, '\t');
        let Some(package) = fields.next() else {
            continue;
        };
        let version = fields.next().unwrap_or_default().trim();
        let size = fields.next().unwrap_or_default().trim();

        metadata.insert(
            package.trim().to_string(),
            PackageMeta {
                version: (!version.is_empty()).then(|| version.to_string()),
                size: size.parse::<u64>().ok(),
            },
        );
    }
    metadata
}

#[cfg(target_os = "linux")]
fn pacman_metadata() -> HashMap<String, PackageMeta> {
    let output = Command::new("pacman")
        .arg("-Qi")
        .env("LC_ALL", "C")
        .output();

    let Ok(output) = output else {
        return HashMap::new();
    };

    let mut metadata = HashMap::new();
    let mut name: Option<String> = None;
    let mut version: Option<String> = None;
    let mut size: Option<u64> = None;

    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if line.trim().is_empty() {
            if let Some(package) = name.take() {
                metadata.insert(
                    package,
                    PackageMeta {
                        version: version.take(),
                        size: size.take(),
                    },
                );
            }
            continue;
        }

        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Name" => name = Some(value.to_string()),
            "Version" => version = (!value.is_empty()).then(|| value.to_string()),
            "Installed Size" => size = parse_human_size(value),
            _ => {}
        }
    }

    if let Some(package) = name {
        metadata.insert(package, PackageMeta { version, size });
    }
    metadata
}

#[cfg(target_os = "linux")]
fn flatpak_metadata() -> HashMap<String, PackageMeta> {
    let output = Command::new("flatpak")
        .args(["list", "--app", "--columns=application,name,version,size"])
        .env("LC_ALL", "C")
        .output();

    let Ok(output) = output else {
        return HashMap::new();
    };

    let mut metadata = HashMap::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 3 {
            continue;
        }

        let app_id = fields[0].trim();
        if app_id.is_empty() {
            continue;
        }
        let version = fields[2].trim();

        metadata.insert(
            app_id.to_string(),
            PackageMeta {
                version: (!version.is_empty()).then(|| version.to_string()),
                size: fields.get(3).and_then(|size| parse_human_size(size)),
            },
        );
    }
    metadata
}

#[cfg(target_os = "linux")]
fn snap_metadata() -> HashMap<String, PackageMeta> {
    let output = Command::new("snap").arg("list").env("LC_ALL", "C").output();

    let Ok(output) = output else {
        return HashMap::new();
    };

    let mut metadata = HashMap::new();
    for (index, line) in String::from_utf8_lossy(&output.stdout).lines().enumerate() {
        if index == 0 {
            continue;
        }

        let mut fields = line.split_whitespace();
        let Some(name) = fields.next() else {
            continue;
        };
        let version = fields.next().unwrap_or_default();
        let revision = fields.next().unwrap_or_default();

        metadata.insert(
            name.to_string(),
            PackageMeta {
                version: (!version.is_empty() && version != "—" && version != "-")
                    .then(|| version.to_string()),
                size: snap_size(name, revision),
            },
        );
    }
    metadata
}

/// Taille du fichier `.snap` installé : `snap list` n'expose pas l'espace occupé,
/// mais le fichier squashfs correspondant à la révision active donne la taille
/// réellement stockée sur le disque (identique à l'« installed » de `snap info`).
#[cfg(target_os = "linux")]
fn snap_size(name: &str, revision: &str) -> Option<u64> {
    let safe_name = !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
    // Les snaps installés hors boutique ont une révision du type « x1 ».
    let safe_revision =
        !revision.is_empty() && revision.chars().all(|ch| ch.is_ascii_alphanumeric());
    if !safe_name || !safe_revision {
        return None;
    }

    let path = Path::new("/var/lib/snapd/snaps").join(format!("{name}_{revision}.snap"));
    fs::metadata(path).ok().map(|metadata| metadata.len())
}

/// `Installed-Size` de dpkg est exprimé en Kio.
#[cfg(target_os = "linux")]
fn parse_installed_size(raw: &str) -> Option<u64> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    raw.parse::<u64>().ok().map(|kib| kib.saturating_mul(1024))
}

#[cfg(target_os = "linux")]
fn parse_human_size(raw: &str) -> Option<u64> {
    let value = raw.trim().replace(',', ".");
    if value.is_empty() {
        return None;
    }

    let split_at = value
        .find(|ch: char| !(ch.is_ascii_digit() || ch == '.'))
        .unwrap_or(value.len());
    let number = value[..split_at].parse::<f64>().ok()?;
    if !number.is_finite() || number < 0.0 {
        return None;
    }

    let unit = value[split_at..].trim().to_ascii_uppercase();
    let multiplier = match unit.as_str() {
        "" | "B" | "BYTE" | "BYTES" | "O" => 1.0,
        "K" | "KB" | "KO" => 1000.0,
        "KIB" | "KIO" => 1024.0,
        "M" | "MB" | "MO" => 1000.0 * 1000.0,
        "MIB" | "MIO" => 1024.0 * 1024.0,
        "G" | "GB" | "GO" => 1000.0 * 1000.0 * 1000.0,
        "GIB" | "GIO" => 1024.0 * 1024.0 * 1024.0,
        "T" | "TB" | "TO" => 1000.0 * 1000.0 * 1000.0 * 1000.0,
        "TIB" | "TIO" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };

    Some((number * multiplier).round() as u64)
}

// ---------- Recherche insensible à la casse et aux accents ----------

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn normalize_search(value: &str) -> String {
    let mut normalized = String::with_capacity(value.len());
    for ch in value.to_lowercase().chars() {
        match ch {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => normalized.push('a'),
            'ç' | 'ć' | 'č' => normalized.push('c'),
            'ď' | 'đ' => normalized.push('d'),
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => normalized.push('e'),
            'ğ' | 'ĝ' | 'ģ' => normalized.push('g'),
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' => normalized.push('i'),
            'ł' | 'ľ' | 'ĺ' => normalized.push('l'),
            'ñ' | 'ń' | 'ň' => normalized.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => normalized.push('o'),
            'ŕ' | 'ř' => normalized.push('r'),
            'ś' | 'š' | 'ş' => normalized.push('s'),
            'ť' | 'ţ' => normalized.push('t'),
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' | 'ų' => normalized.push('u'),
            'ý' | 'ÿ' => normalized.push('y'),
            'ź' | 'ż' | 'ž' => normalized.push('z'),
            'œ' => normalized.push_str("oe"),
            'æ' => normalized.push_str("ae"),
            'ß' => normalized.push_str("ss"),
            _ => normalized.push(ch),
        }
    }
    normalized
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default();
            let path = env::temp_dir().join(format!(
                "plume-applications-{}-{unique}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("création du dossier temporaire");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write_desktop(dir: &Path, name: &str, content: &str) {
        fs::write(dir.join(name), content).expect("écriture du fichier .desktop");
    }

    #[test]
    fn filtre_les_entrees_non_visibles() {
        let tmp = TempDir::new();

        write_desktop(
            tmp.path(),
            "visible.desktop",
            "[Desktop Entry]\nType=Application\nName=Visible\nExec=visible %U\n",
        );
        write_desktop(
            tmp.path(),
            "nodisplay.desktop",
            "[Desktop Entry]\nType=Application\nName=Cachée\nNoDisplay=true\nExec=hidden\n",
        );
        write_desktop(
            tmp.path(),
            "hidden.desktop",
            "[Desktop Entry]\nType=Application\nName=Masquée\nHidden=true\nExec=hidden\n",
        );
        write_desktop(
            tmp.path(),
            "library.desktop",
            "[Desktop Entry]\nType=Library\nName=Bibliothèque\nExec=lib\n",
        );
        write_desktop(
            tmp.path(),
            "kde.desktop",
            "[Desktop Entry]\nType=Application\nName=KDE\nOnlyShowIn=KDE;\nExec=kde\n",
        );
        write_desktop(
            tmp.path(),
            "gnome.desktop",
            "[Desktop Entry]\nType=Application\nName=GNOME\nOnlyShowIn=GNOME;\nExec=gnome\n",
        );
        write_desktop(
            tmp.path(),
            "pasgnome.desktop",
            "[Desktop Entry]\nType=Application\nName=Pas GNOME\nNotShowIn=GNOME;\nExec=autre\n",
        );
        write_desktop(
            tmp.path(),
            "tryexec-absent.desktop",
            "[Desktop Entry]\nType=Application\nName=Absent\nTryExec=/chemin/qui/n-existe-pas\nExec=absent\n",
        );
        write_desktop(
            tmp.path(),
            "tryexec-present.desktop",
            "[Desktop Entry]\nType=Application\nName=Présent\nTryExec=/bin/sh\nExec=present\n",
        );

        let entries = load_visible_entries(&[tmp.path().to_path_buf()], &["GNOME".to_string()]);
        let ids: Vec<&str> = entries.iter().map(|entry| entry.id.as_str()).collect();

        assert!(ids.contains(&"visible.desktop"));
        assert!(ids.contains(&"gnome.desktop"));
        assert!(ids.contains(&"tryexec-present.desktop"));
        assert!(!ids.contains(&"nodisplay.desktop"));
        assert!(!ids.contains(&"hidden.desktop"));
        assert!(!ids.contains(&"library.desktop"));
        assert!(!ids.contains(&"kde.desktop"));
        assert!(!ids.contains(&"pasgnome.desktop"));
        assert!(!ids.contains(&"tryexec-absent.desktop"));
    }

    #[test]
    fn la_source_utilisateur_gagne_sur_le_systeme() {
        let user = TempDir::new();
        let system = TempDir::new();

        write_desktop(
            user.path(),
            "partage.desktop",
            "[Desktop Entry]\nType=Application\nName=Utilisateur\nExec=user\n",
        );
        write_desktop(
            system.path(),
            "partage.desktop",
            "[Desktop Entry]\nType=Application\nName=Système\nExec=system\n",
        );

        let entries = load_visible_entries(
            &[user.path().to_path_buf(), system.path().to_path_buf()],
            &[],
        );

        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].entry.localized("Name").as_deref(),
            Some("Utilisateur")
        );
    }

    #[test]
    fn une_entree_utilisateur_masquee_cache_celle_du_systeme() {
        let user = TempDir::new();
        let system = TempDir::new();

        write_desktop(
            user.path(),
            "partage.desktop",
            "[Desktop Entry]\nType=Application\nName=Masquée\nHidden=true\nExec=user\n",
        );
        write_desktop(
            system.path(),
            "partage.desktop",
            "[Desktop Entry]\nType=Application\nName=Système\nExec=system\n",
        );

        let entries = load_visible_entries(
            &[user.path().to_path_buf(), system.path().to_path_buf()],
            &[],
        );

        assert!(entries.is_empty());
    }

    #[test]
    fn nettoie_les_codes_de_champ_exec() {
        assert_eq!(clean_exec("firefox %U"), "firefox");
        assert_eq!(
            clean_exec("/usr/bin/app --file=%f %i %c %k %F %u"),
            "/usr/bin/app --file="
        );
        assert_eq!(clean_exec("app %%{foo} %U"), "app %{foo}");
        assert_eq!(clean_exec("   "), "");
    }

    #[test]
    fn detecte_lorigine_par_chemin() {
        let no_entry = DesktopEntry::default();
        assert_eq!(
            origin_from_path(
                Path::new("/var/lib/flatpak/exports/share/applications/org.gimp.GIMP.desktop"),
                &no_entry
            ),
            Some(("flatpak".to_string(), "org.gimp.GIMP".to_string()))
        );
        assert_eq!(
            origin_from_path(
                Path::new(
                    "/home/alice/.local/share/flatpak/exports/share/applications/org.mozilla.firefox.desktop"
                ),
                &no_entry
            ),
            Some(("flatpak".to_string(), "org.mozilla.firefox".to_string()))
        );
        assert_eq!(
            origin_from_path(
                Path::new("/var/lib/snapd/desktop/applications/firefox_firefox.desktop"),
                &no_entry
            ),
            Some(("snap".to_string(), "firefox".to_string()))
        );
        assert_eq!(
            origin_from_path(
                Path::new("/usr/share/applications/gedit.desktop"),
                &no_entry
            ),
            None
        );
    }

    #[test]
    fn utilise_le_nom_dinstance_snap_du_fichier_desktop() {
        let entry =
            parse_desktop_entry("[Desktop Entry]\nType=Application\nX-SnapInstanceName=foo_bar\n");
        assert_eq!(
            origin_from_path(
                Path::new("/var/lib/snapd/desktop/applications/foo_bar_app.desktop"),
                &entry
            ),
            Some(("snap".to_string(), "foo_bar".to_string()))
        );

        // Nom d'instance invalide : on retombe sur le préfixe du fichier.
        let invalid =
            parse_desktop_entry("[Desktop Entry]\nType=Application\nX-SnapInstanceName=../evil\n");
        assert_eq!(
            origin_from_path(
                Path::new("/var/lib/snapd/desktop/applications/foo_app.desktop"),
                &invalid
            ),
            Some(("snap".to_string(), "foo".to_string()))
        );
    }

    #[test]
    fn parse_installed_size_en_kio() {
        assert_eq!(parse_installed_size("1234"), Some(1234 * 1024));
        assert_eq!(parse_installed_size(" 42 \n"), Some(42 * 1024));
        assert_eq!(parse_installed_size(""), None);
        assert_eq!(parse_installed_size("inconnue"), None);
    }

    #[test]
    fn parse_les_tailles_humaines_de_flatpak() {
        assert_eq!(parse_human_size("593,5 Mo"), Some(593_500_000));
        assert_eq!(parse_human_size("1.2 GB"), Some(1_200_000_000));
        assert_eq!(parse_human_size("512 Kio"), Some(512 * 1024));
        assert_eq!(parse_human_size(""), None);
        assert_eq!(parse_human_size("inconnue"), None);
    }

    #[test]
    fn rejette_les_noms_de_snap_douteux() {
        assert_eq!(snap_size("../etc", "1"), None);
        assert_eq!(snap_size("firefox", "../../etc/passwd"), None);
        assert_eq!(snap_size("firefox", ""), None);
        assert_eq!(snap_size("", "1"), None);
        assert!(!is_valid_snap_name("../evil"));
        assert!(!is_valid_snap_name("Firefox"));
        assert!(is_valid_snap_name("firefox_esr"));
    }

    #[test]
    fn detecte_la_fin_des_operations_snap() {
        let done = "Identifiant État Descendance Prêt Résumé\n\
                    299 Done hier à 15 h 43 hier à 15 h 49 Supprimer le paquet Snap \"steam\"\n";
        assert!(changes_are_finished(done));

        let in_progress = "ID Status Spawn Ready Summary\n\
                           301 Doing today at 15:43 today at 15:49 Remove snap \"foo\"\n";
        assert!(!changes_are_finished(in_progress));

        assert!(!changes_are_finished(""));
    }

    #[test]
    fn formate_la_date_du_registre_windows() {
        assert_eq!(format_install_date("20240131"), "31/01/2024");
        assert_eq!(format_install_date(" 20241205 "), "05/12/2024");
        // Valeur inattendue : on la laisse telle quelle plutôt que d'inventer une date.
        assert_eq!(format_install_date("2024"), "2024");
        assert_eq!(format_install_date("31/01/2024"), "31/01/2024");
    }

    #[test]
    fn reconnait_les_mises_a_jour_windows() {
        assert!(is_update_release_type("Security Update"));
        assert!(is_update_release_type("Update Rollup"));
        assert!(is_update_release_type("hotfix"));
        assert!(!is_update_release_type("Application"));

        assert!(looks_like_kb_update("KB5034441"));
        assert!(!looks_like_kb_update("KB"));
        assert!(!looks_like_kb_update("KBanane"));
        assert!(!looks_like_kb_update("Mise à jour KB5034441"));
    }

    #[test]
    fn reecrit_looption_msi_de_maintenance() {
        assert_eq!(
            normalize_msi_uninstall("MsiExec.exe /I{1234-5678}".to_string()),
            "MsiExec.exe /X{1234-5678}"
        );
        assert_eq!(
            normalize_msi_uninstall("MsiExec.exe /i {1234-5678}".to_string()),
            "MsiExec.exe /X {1234-5678}"
        );
        assert_eq!(
            normalize_msi_uninstall("C:\\App\\uninst.exe /S".to_string()),
            "C:\\App\\uninst.exe /S"
        );
    }

    #[test]
    fn extrait_lexecutable_de_display_icon() {
        assert_eq!(
            launch_command_from_display_icon(Some(r"C:\App\app.exe")),
            Some(r"C:\App\app.exe".to_string())
        );
        assert_eq!(
            launch_command_from_display_icon(Some(r"C:\App\app.exe,0")),
            Some(r"C:\App\app.exe".to_string())
        );
        assert_eq!(
            launch_command_from_display_icon(Some(r#""C:\App\app.exe",0"#)),
            Some(r"C:\App\app.exe".to_string())
        );
        // Une virgule dans le chemin ne doit pas être prise pour un index d'icône.
        assert_eq!(
            launch_command_from_display_icon(Some(r"C:\Program Files\Foo, Inc\app.exe")),
            Some(r"C:\Program Files\Foo, Inc\app.exe".to_string())
        );
        assert_eq!(
            launch_command_from_display_icon(Some(r"C:\App\icon.ico,0")),
            None
        );
        assert_eq!(launch_command_from_display_icon(Some("   ")), None);
    }
}
