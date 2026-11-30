use super::model::Extras;

/// Récupère les extras Linux en fin de relevé. Toute erreur est ignorée : le
/// champ correspondant reste simplement absent du JSON.
#[cfg(target_os = "linux")]
pub fn collect_extras() -> Extras {
    Extras {
        failed_units: failed_units(),
        journal_errors: journal_errors(),
    }
}

#[cfg(not(target_os = "linux"))]
pub fn collect_extras() -> Extras {
    Extras::default()
}

#[cfg(target_os = "linux")]
fn failed_units() -> Option<Vec<String>> {
    let output = run(
        "systemctl",
        &["--failed", "--no-legend", "--plain", "--no-pager"],
    )?;

    let mut units = Vec::new();
    for line in output.lines() {
        let Some(unit) = line.split_whitespace().next() else {
            continue;
        };
        if unit.is_empty() || unit == "0" {
            continue;
        }
        if !units.iter().any(|existing| existing == unit) {
            units.push(unit.to_string());
        }
        if units.len() >= 50 {
            break;
        }
    }

    Some(units)
}

#[cfg(target_os = "linux")]
fn journal_errors() -> Option<Vec<String>> {
    let output = run(
        "journalctl",
        &[
            "--no-pager",
            "--quiet",
            "-p",
            "err",
            "-n",
            "50",
            "-o",
            "cat",
        ],
    )?;

    Some(
        output
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .take(50)
            .map(|line| line.chars().take(500).collect())
            .collect(),
    )
}

/// Lance une commande sans shell et renvoie sa sortie standard uniquement si
/// elle s'est terminée correctement. Une commande absente renvoie `None`.
#[cfg(target_os = "linux")]
fn run(program: &str, args: &[&str]) -> Option<String> {
    let output = std::process::Command::new(program)
        .args(args)
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    String::from_utf8(output.stdout).ok()
}
