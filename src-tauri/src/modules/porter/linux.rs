use std::{process::Command, sync::OnceLock};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, Signal, System};

use super::{wait_exit, PortEntry, StopStatus};

/// Processus critiques qui ne doivent jamais être arrêtés depuis Plume, même
/// lorsque leur UID n'est pas root (cas rare d'un service système non privilégié).
const CRITICAL: &[&str] = &[
    "systemd",
    "init",
    "kthreadd",
    "dbus-daemon",
    "systemd-journald",
    "systemd-logind",
    "systemd-udevd",
    "polkitd",
    "sshd",
    "cron",
    "crond",
    "rsyslogd",
    "auditd",
    "networkmanager",
    "xorg",
    "gnome-shell",
    "kwin_x11",
    "kwin_wayland",
    "pipewire",
    "wireplumber",
    "containerd",
    "dockerd",
    "avahi-daemon",
    "cupsd",
    "bluetoothd",
    "thermald",
    "irqbalance",
    "chronyd",
    "ntpd",
    "dhclient",
    "dhcpcd",
    "wpa_supplicant",
    "gdm",
    "gdm3",
    "sddm",
    "lightdm",
    "plymouthd",
    "udisksd",
    "upowerd",
    "accounts-daemon",
    "login",
    "getty",
];

/// Préfixes des threads du noyau, dont le nom varie (kworker/0:1, rcu_sched…).
/// `systemd-journal` couvre `systemd-journald`, tronqué à 15 caractères par
/// `/proc/<pid>/comm`.
const CRITICAL_PREFIXES: &[&str] = &[
    "kworker",
    "ksoftirqd",
    "migration",
    "rcu_",
    "watchdog",
    "systemd-journal",
];

/// Lit la table des ports via `ss -tulpn` et associe chaque socket à son
/// processus.
///
/// `sudo -n` est tenté d'abord pour révéler les processus des autres
/// utilisateurs, root compris. Sans autorisation sudo sans mot de passe, on
/// retombe sur `ss` non privilégié : les processus root restent alors masqués
/// et leurs ports demeurent protégés.
pub fn scan(include_outgoing: bool) -> Result<Vec<PortEntry>, String> {
    let text = ss(include_outgoing)?;
    let mut entries = Vec::new();

    for line in text.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 6 {
            continue;
        }

        let protocol = match fields[0].to_ascii_lowercase().as_str() {
            "tcp" | "tcp6" => "tcp",
            "udp" | "udp6" => "udp",
            _ => continue,
        };

        let Some(port) = parse_port(fields[4]) else {
            continue;
        };
        let state = fields[1];
        let listening = state == "LISTEN" || state == "UNCONN";

        if !listening && !include_outgoing {
            continue;
        }

        let (pid, process) = parse_process(&fields[6..]);
        let system = match (pid, process.as_deref()) {
            (None, _) => true,
            (Some(pid), Some(name)) => is_system(pid, name),
            (Some(pid), None) => is_system(pid, ""),
        };

        entries.push(PortEntry {
            port,
            protocol: protocol.to_string(),
            address: decode_address(fields[4]),
            remote: decode_address(fields[5]),
            state: state.to_ascii_lowercase(),
            listening,
            pid,
            process,
            system,
        });
    }

    entries.sort_by(|a, b| {
        a.port
            .cmp(&b.port)
            .then_with(|| a.protocol.cmp(&b.protocol))
            .then_with(|| a.address.cmp(&b.address))
    });

    Ok(entries)
}

/// Lance `ss` avec les droits courants, et via `sudo -n` quand cela est
/// possible.
fn ss(include_outgoing: bool) -> Result<String, String> {
    // `-l` n'affiche que les sockets en écoute ; `-a` ajoute les connexions
    // établies quand l'utilisateur demande à les voir.
    let args: &[&str] = if include_outgoing {
        &["-tupna"]
    } else {
        &["-tulpn"]
    };

    if let Some(text) = sudo_available().then(|| run_ss(true, args)).flatten() {
        return Ok(text);
    }

    run_ss(false, args).ok_or_else(|| "porter_scan_failed".to_string())
}

/// `sudo -n ss` n'est testé qu'une fois : sans règle NOPASSWD, inutile de
/// relancer une tentative à chaque rafraîchissement. Le test porte sur `ss`
/// lui-même pour qu'une autorisation limitée à cette commande suffise.
fn sudo_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| run_ss(true, &["-tulpn"]).is_some())
}

fn run_ss(elevated: bool, args: &[&str]) -> Option<String> {
    let mut command = if elevated {
        let mut command = Command::new("sudo");
        command.arg("-n").arg("ss");
        command
    } else {
        Command::new("ss")
    };

    let output = command.args(args).env("LC_ALL", "C").output().ok()?;

    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Envoie SIGTERM, ou demande l'élévation via pkexec si elle a été choisie.
pub fn terminate(pid: u32, elevate: bool) -> Result<StopStatus, String> {
    if elevate {
        let pid_arg = pid.to_string();
        match crate::modules::updates::exec_root(&["kill", "-TERM", &pid_arg]) {
            Ok(out) if out.success => {}
            Ok(out) => {
                return Ok(match out.code {
                    Some(126) | Some(127) => StopStatus::ElevationCancelled,
                    _ => StopStatus::PermissionDenied,
                });
            }
            Err(code) if code == "pkexec_missing" => {
                return Ok(StopStatus::ElevationUnavailable);
            }
            Err(_) => return Ok(StopStatus::Failed),
        }
    } else {
        match signal(pid) {
            SignalResult::Sent => {}
            SignalResult::Denied => return Ok(StopStatus::PermissionDenied),
            SignalResult::Missing => return Ok(StopStatus::NotFound),
            SignalResult::Unsupported => return Ok(StopStatus::Unsupported),
        }
    }

    Ok(if wait_exit(pid) {
        StopStatus::Stopped
    } else {
        StopStatus::Timeout
    })
}

pub fn open_credit() -> Result<(), String> {
    const URL: &str = "https://github.com/t21dev/porter-app";

    for (program, args) in [("xdg-open", vec![URL]), ("gio", vec!["open", URL])] {
        if Command::new(program).args(args).spawn().is_ok() {
            return Ok(());
        }
    }

    Err("open_failed".into())
}

enum SignalResult {
    Sent,
    Denied,
    Missing,
    Unsupported,
}

fn signal(pid: u32) -> SignalResult {
    let pid = Pid::from_u32(pid);
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::new(),
    );

    match sys.process(pid) {
        None => SignalResult::Missing,
        Some(process) => match process.kill_with(Signal::Term) {
            Some(true) => SignalResult::Sent,
            Some(false) => SignalResult::Denied,
            None => SignalResult::Unsupported,
        },
    }
}

/// Un processus noyau ou un service critique est considéré comme système : il
/// n'est jamais arrêté depuis Plume. Un processus root ordinaire n'est marqué
/// système que lorsque `ss` n'a pas pu révéler son appartenance (exécution sans
/// `sudo -n`) : il reste alors sans PID et donc protégé.
fn is_system(pid: u32, name: &str) -> bool {
    if pid <= 1 || pid == std::process::id() {
        return true;
    }

    let name = name.to_ascii_lowercase();
    CRITICAL.contains(&name.as_str())
        || CRITICAL_PREFIXES
            .iter()
            .any(|prefix| name.starts_with(prefix))
}

fn parse_port(local: &str) -> Option<u16> {
    let (_, port) = local.rsplit_once(':')?;
    port.parse::<u16>().ok().filter(|port| *port != 0)
}

/// Extrait le nom et le PID du champ `users:(("nom",pid=123,fd=4))` de `ss`.
fn parse_process(fields: &[&str]) -> (Option<u32>, Option<String>) {
    let text = fields.join(" ");
    let Some((_, rest)) = text.split_once("users:((") else {
        return (None, None);
    };
    let Some((name, tail)) = rest.split_once("\",pid=") else {
        return (None, None);
    };

    let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
    let pid = digits.parse::<u32>().ok().filter(|pid| *pid != 0);
    // `ss` entoure le nom de guillemets : on les retire pour l'affichage.
    let name = name.trim().trim_matches('"');
    let process = (!name.is_empty()).then(|| name.to_string());

    (pid, process)
}

/// Retire le port d'une adresse `hôte:port`, ainsi que les crochets IPv6.
fn decode_address(endpoint: &str) -> String {
    let Some((address, _)) = endpoint.rsplit_once(':') else {
        return endpoint.to_string();
    };

    match (address.strip_prefix('['), address.rsplit_once(']')) {
        (Some(inner), Some((_, suffix))) => format!("{inner}{suffix}"),
        _ => address.to_string(),
    }
}
