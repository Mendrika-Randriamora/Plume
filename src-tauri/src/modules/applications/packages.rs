use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::process::Command;

use crate::modules::updates::{detect, run_root, Manager};
use crate::shared::blocking;

const OS_RELEASE: &str = "/etc/os-release";

/// Informations minimales dont l'interface a besoin pour n'afficher les outils
/// Arch que sur un système réellement compatible.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageManagerInfo {
    pub manager: Manager,
    pub arch: bool,
    pub aur: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageOrigin {
    Official,
    Aur,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageSearchResult {
    pub name: String,
    pub version: String,
    pub description: String,
    pub repository: String,
    pub origin: PackageOrigin,
}

fn os_release() -> String {
    fs::read_to_string(OS_RELEASE).unwrap_or_default()
}

fn os_release_field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let (candidate, value) = line.split_once('=')?;
        (candidate.trim() == key).then(|| value.trim().trim_matches('"').trim_matches('\'').trim())
    })
}

/// `ID=arch`, `ID=omarchy` ou un `ID_LIKE` contenant le mot `arch`.
fn arch_from_os_release(text: &str) -> bool {
    let id = os_release_field(text, "ID").unwrap_or_default();
    if id.eq_ignore_ascii_case("arch") || id.eq_ignore_ascii_case("omarchy") {
        return true;
    }

    os_release_field(text, "ID_LIKE")
        .unwrap_or_default()
        .split_whitespace()
        .any(|token| token.eq_ignore_ascii_case("arch"))
}

fn is_arch_like() -> bool {
    arch_from_os_release(&os_release())
}

/// Recherche un exécutable dans `PATH` sans passer par un shell.
fn command_exists(name: &str) -> bool {
    env::var_os("PATH")
        .map(|paths| env::split_paths(&paths).any(|dir| dir.join(name).is_file()))
        .unwrap_or(false)
}

/// Sélectionne pacman en priorité sur un système Arch, puis retombe sur la
/// détection historique pour ne rien changer sur les autres distributions.
pub(super) fn detect_application_manager() -> Manager {
    if is_arch_like() && command_exists("pacman") {
        Manager::Pacman
    } else {
        detect()
    }
}

fn package_manager_info_sync() -> PackageManagerInfo {
    let text = os_release();
    let arch = arch_from_os_release(&text);
    let pacman = command_exists("pacman");
    let manager = if arch && pacman {
        Manager::Pacman
    } else {
        detect()
    };

    PackageManagerInfo {
        manager,
        arch,
        aur: manager == Manager::Pacman && command_exists("yay"),
    }
}

#[tauri::command]
pub async fn package_manager_info() -> Result<PackageManagerInfo, String> {
    blocking(|| Ok(package_manager_info_sync())).await
}

fn is_valid_query(query: &str) -> bool {
    !query.is_empty()
        && query.len() <= 200
        && !query.starts_with('-')
        && !query.chars().any(|ch| ch == '\n' || ch == '\r')
}

/// Les noms de paquets Arch acceptent lettres, chiffres et `@ . _ + -`.
fn is_valid_package_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.starts_with('-')
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '@' | '.' | '_' | '+' | '-'))
}

/// Convertit la sortie de `pacman -Ss` / `yay -Ss` :
/// `repo/paquet version` suivi d'une ou plusieurs lignes de description indentées.
pub(crate) fn parse_search_output(output: &str) -> Vec<PackageSearchResult> {
    let mut results = Vec::new();
    let mut current: Option<(String, String, String, PackageOrigin)> = None;
    let mut description: Vec<String> = Vec::new();

    fn flush(
        results: &mut Vec<PackageSearchResult>,
        current: &mut Option<(String, String, String, PackageOrigin)>,
        description: &mut Vec<String>,
    ) {
        if let Some((repository, name, version, origin)) = current.take() {
            results.push(PackageSearchResult {
                name,
                version,
                description: description.join(" "),
                repository,
                origin,
            });
        }
        description.clear();
    }

    for line in output.lines() {
        if line.trim().is_empty() {
            continue;
        }

        if line.starts_with(' ') || line.starts_with('\t') {
            if current.is_some() {
                description.push(line.trim().to_string());
            }
            continue;
        }

        // Toute ligne non indentée termine l'entrée précédente.
        flush(&mut results, &mut current, &mut description);

        let mut fields = line.split_whitespace();
        let Some(path) = fields.next() else {
            continue;
        };
        let Some(version) = fields.next() else {
            continue;
        };
        let Some((repository, name)) = path.split_once('/') else {
            continue;
        };
        if repository.is_empty() || name.is_empty() {
            continue;
        }

        let origin = if repository.eq_ignore_ascii_case("aur") {
            PackageOrigin::Aur
        } else {
            PackageOrigin::Official
        };
        current = Some((
            repository.to_string(),
            name.to_string(),
            version.to_string(),
            origin,
        ));
    }

    flush(&mut results, &mut current, &mut description);
    results
}

fn search_packages_sync(query: &str) -> Result<Vec<PackageSearchResult>, String> {
    let query = query.trim();
    if !is_valid_query(query) {
        return Err("invalid_query".into());
    }

    if detect_application_manager() != Manager::Pacman {
        return Err("unsupported_package_manager".into());
    }

    // yay ajoute les résultats AUR aux dépôts officiels ; sans lui, pacman seul.
    let command = if command_exists("yay") {
        "yay"
    } else {
        "pacman"
    };
    let output = Command::new(command)
        .args(["-Ss", query])
        .env("LC_ALL", "C")
        .output()
        .map_err(|error| {
            eprintln!("Impossible de lancer {command} : {error}");
            "command_failed".to_string()
        })?;

    // pacman renvoie un code non nul quand aucun paquet ne correspond.
    if !output.status.success() && output.stdout.is_empty() {
        return Ok(Vec::new());
    }

    Ok(parse_search_output(&String::from_utf8_lossy(
        &output.stdout,
    )))
}

#[tauri::command]
pub async fn search_packages(query: String) -> Result<Vec<PackageSearchResult>, String> {
    blocking(move || search_packages_sync(&query)).await
}

/// Lance yay avec l'utilisateur courant : yay ne doit jamais tourner en root.
fn run_user(command: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(command)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map_err(|error| {
            eprintln!("Impossible de lancer {command} : {error}");
            "command_failed".to_string()
        })?;

    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }

    eprintln!(
        "Commande {command} échouée : {}",
        stderr.lines().last().unwrap_or("erreur inconnue")
    );

    Err(match output.status.code() {
        Some(126) | Some(127) => "permission_denied".into(),
        _ if stderr.contains("target not found") => "package_not_found".into(),
        _ => "command_failed".into(),
    })
}

fn install_package_sync(name: &str, origin: PackageOrigin) -> Result<(), String> {
    let name = name.trim();
    if !is_valid_package_name(name) {
        return Err("invalid_package_name".into());
    }

    if detect_application_manager() != Manager::Pacman {
        return Err("unsupported_package_manager".into());
    }

    match origin {
        PackageOrigin::Aur => {
            if !command_exists("yay") {
                return Err("yay_missing".into());
            }
            // yay élève ses propres privilèges via l'utilisateur, jamais root.
            run_user("yay", &["-S", "--noconfirm", name])?;
        }
        PackageOrigin::Official => {
            run_root(&["pacman", "-S", "--noconfirm", name])?;
        }
    }

    Ok(())
}

#[tauri::command]
pub async fn install_package(name: String, origin: PackageOrigin) -> Result<(), String> {
    blocking(move || install_package_sync(&name, origin)).await
}

fn update_all_packages_sync() -> Result<(), String> {
    if detect_application_manager() != Manager::Pacman {
        return Err("unsupported_package_manager".into());
    }

    if command_exists("yay") {
        run_user("yay", &["-Syu", "--noconfirm"])?;
    } else {
        run_root(&["pacman", "-Syu", "--noconfirm"])?;
    }

    Ok(())
}

#[tauri::command]
pub async fn update_all_packages() -> Result<(), String> {
    blocking(update_all_packages_sync).await
}

fn clean_packages_sync() -> Result<Vec<String>, String> {
    if detect_application_manager() != Manager::Pacman {
        return Err("unsupported_package_manager".into());
    }

    let output = Command::new("pacman")
        .arg("-Qdtq")
        .env("LC_ALL", "C")
        .output()
        .map_err(|error| {
            eprintln!("Impossible de lancer pacman : {error}");
            "command_failed".to_string()
        })?;

    let names: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|name| is_valid_package_name(name))
        .map(str::to_string)
        .collect();

    // Aucun orphelin : ne surtout pas lancer `pacman -Rns` sans cible.
    if names.is_empty() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !output.status.success() && stderr.to_ascii_lowercase().contains("error") {
            eprintln!("pacman -Qdtq a échoué : {}", stderr.trim());
            return Err("command_failed".into());
        }
        return Ok(Vec::new());
    }

    let mut args = vec!["pacman", "-Rns", "--noconfirm"];
    args.extend(names.iter().map(String::as_str));
    run_root(&args)?;

    Ok(names)
}

#[tauri::command]
pub async fn clean_packages() -> Result<Vec<String>, String> {
    blocking(clean_packages_sync).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detecte_arch_depuis_os_release() {
        assert!(arch_from_os_release("ID=arch\n"));
        assert!(arch_from_os_release("ID=omarchy\n"));
        assert!(arch_from_os_release("ID=endeavouros\nID_LIKE=\"arch\"\n"));
        assert!(arch_from_os_release("ID=custom\nID_LIKE=\"arch linux\"\n"));
        assert!(!arch_from_os_release("ID=ubuntu\nID_LIKE=debian\n"));
        assert!(!arch_from_os_release("ID=archlinux\n"));
        assert!(!arch_from_os_release(""));
    }

    #[test]
    fn parse_les_resultats_officiels_et_aur() {
        let output = concat!(
            "extra/firefox 121.0-1 [installed]\n",
            "    Fast, Private & Safe Web Browser\n",
            "aur/spotify 1:1.2.3-1 (+12 0.00)\n",
            "    A proprietary music streaming service\n",
            "    with a second line\n",
        );

        let results = parse_search_output(output);
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].name, "firefox");
        assert_eq!(results[0].version, "121.0-1");
        assert_eq!(results[0].repository, "extra");
        assert_eq!(results[0].origin, PackageOrigin::Official);
        assert_eq!(results[0].description, "Fast, Private & Safe Web Browser");

        assert_eq!(results[1].name, "spotify");
        assert_eq!(results[1].repository, "aur");
        assert_eq!(results[1].origin, PackageOrigin::Aur);
        assert_eq!(
            results[1].description,
            "A proprietary music streaming service with a second line"
        );
    }

    #[test]
    fn ignore_les_lignes_malformees() {
        let output = "ligne invalide\n\nextra/valide 1.0-1\n    Description\n";
        let results = parse_search_output(output);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "valide");
    }

    #[test]
    fn valide_les_noms_de_paquets() {
        assert!(is_valid_package_name("firefox"));
        assert!(is_valid_package_name("lib32-glibc"));
        assert!(is_valid_package_name("python-requests"));
        assert!(is_valid_package_name("c++"));
        assert!(!is_valid_package_name(""));
        assert!(!is_valid_package_name("-rf"));
        assert!(!is_valid_package_name("../etc/passwd"));
        assert!(!is_valid_package_name("paquet;rm"));
    }

    #[test]
    fn valide_les_requetes_de_recherche() {
        assert!(is_valid_query("firefox"));
        assert!(is_valid_query("python requests"));
        assert!(!is_valid_query(""));
        assert!(!is_valid_query("-Syu"));
        assert!(!is_valid_query("ligne\nsuivante"));
    }
}
