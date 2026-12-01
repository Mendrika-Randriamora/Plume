use std::collections::HashSet;
use std::env;
use std::fs;
use std::process::Command;

use crate::modules::updates::{detect, Manager};

const OS_RELEASE: &str = "/etc/os-release";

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

pub(super) fn yay_available() -> bool {
    command_exists("yay")
}

fn parse_foreign_packages(output: &str) -> HashSet<String> {
    output
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

/// Paquets installés absents des dépôts officiels : AUR ou construits à la main.
pub(super) fn foreign_packages() -> HashSet<String> {
    let output = match Command::new("pacman")
        .arg("-Qmq")
        .env("LC_ALL", "C")
        .output()
    {
        Ok(output) => output,
        Err(_) => return HashSet::new(),
    };

    if !output.status.success() {
        return HashSet::new();
    }

    parse_foreign_packages(&String::from_utf8_lossy(&output.stdout))
}

/// Source affichée dans la liste : `yay` pour un paquet AUR quand yay est
/// disponible, `pacman` pour un paquet des dépôts officiels.
pub(super) fn source_for_package(
    package: &str,
    foreign: &HashSet<String>,
    yay: bool,
) -> &'static str {
    if yay && foreign.contains(package) {
        "yay"
    } else {
        "pacman"
    }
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
    fn parse_les_paquets_etrangers() {
        let packages = parse_foreign_packages("spotify\nvisual-studio-code-bin\n\n");
        assert_eq!(packages.len(), 2);
        assert!(packages.contains("spotify"));
        assert!(packages.contains("visual-studio-code-bin"));
    }

    #[test]
    fn choisit_la_source_du_paquet() {
        let foreign = parse_foreign_packages("spotify\n");
        assert_eq!(source_for_package("spotify", &foreign, true), "yay");
        assert_eq!(source_for_package("spotify", &foreign, false), "pacman");
        assert_eq!(source_for_package("firefox", &foreign, true), "pacman");
    }
}
