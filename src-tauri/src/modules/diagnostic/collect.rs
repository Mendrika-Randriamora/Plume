use std::{
    collections::HashMap,
    sync::atomic::{AtomicBool, Ordering as AtomicOrdering},
    time::{Duration, Instant},
};
use sysinfo::{Components, Disks, Networks, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter};

use super::storage::now_secs;
use super::{
    model::{
        ApplicationEntry, ApplicationSnapshot, CpuSample, DiskSample, LoadAverage, MemorySample,
        NetworkSample, ProcessEntry, ProcessSample, Sample, SystemInfo, TemperatureSample,
    },
    ProgressPayload,
};

/// Cadence des instantanés « top applications ».
const APPLICATION_INTERVAL_SECS: f64 = 10.0;
/// Nombre d'applications conservées dans chaque classement.
const TOP_APPLICATIONS: usize = 5;

pub enum CollectionOutcome {
    Cancelled {
        elapsed_secs: u64,
    },
    Completed {
        started_at: u64,
        system: SystemInfo,
        samples: Vec<Sample>,
        top_applications: Vec<ApplicationSnapshot>,
    },
}

/// Collecte les échantillons pendant `duration_secs`. Le premier rafraîchissement
/// sert uniquement à amorcer les différences CPU/réseau ; il est donc effectué
/// avant le début officiel du relevé.
pub fn collect(
    app: &AppHandle,
    cancel: &AtomicBool,
    duration_secs: u64,
    interval_secs: u64,
) -> CollectionOutcome {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_cpu_all();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::new().with_cpu().with_memory(),
    );

    let mut disks = Disks::new_with_refreshed_list();
    let mut networks = Networks::new_with_refreshed_list();
    let mut components = Components::new_with_refreshed_list();

    let system = system_info(&sys);

    // Deux rafraîchissements CPU espacés d'au moins l'intervalle minimal de
    // sysinfo sont nécessaires pour obtenir des pourcentages fiables.
    if sleep_cancellable(cancel, sysinfo::MINIMUM_CPU_UPDATE_INTERVAL) {
        return CollectionOutcome::Cancelled { elapsed_secs: 0 };
    }

    // Le point de départ réseau est pris juste avant le début officiel pour que
    // le premier débit ne couvre pas la période d'amorçage du CPU.
    networks.refresh();
    let (mut previous_rx, mut previous_tx) = network_totals(&networks);

    let start = Instant::now();
    let started_at = now_secs();
    let mut last_network = start;
    let mut samples = Vec::with_capacity((duration_secs / interval_secs) as usize + 1);
    let mut top_applications = Vec::new();
    let mut next_application_at = APPLICATION_INTERVAL_SECS;

    loop {
        if cancel.load(AtomicOrdering::SeqCst) {
            return CollectionOutcome::Cancelled {
                elapsed_secs: start.elapsed().as_secs(),
            };
        }

        let elapsed = start.elapsed().as_secs_f64();
        if elapsed >= duration_secs as f64 {
            break;
        }

        let wait = (interval_secs as f64).min(duration_secs as f64 - elapsed);
        if sleep_cancellable(cancel, Duration::from_secs_f64(wait)) {
            return CollectionOutcome::Cancelled {
                elapsed_secs: start.elapsed().as_secs(),
            };
        }

        sys.refresh_memory();
        sys.refresh_cpu_usage();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::new().with_cpu().with_memory(),
        );
        disks.refresh();
        networks.refresh();
        components.refresh();

        let now = Instant::now();
        let network_elapsed = now.saturating_duration_since(last_network).as_secs_f64();
        last_network = now;

        let (rx_total, tx_total) = network_totals(&networks);
        let rx_bytes_per_sec = rate(rx_total, previous_rx, network_elapsed);
        let tx_bytes_per_sec = rate(tx_total, previous_tx, network_elapsed);
        previous_rx = rx_total;
        previous_tx = tx_total;

        let offset_secs = start.elapsed().as_secs_f64().min(duration_secs as f64);
        samples.push(Sample {
            offset_secs: round3(offset_secs),
            cpu: cpu_sample(&sys),
            memory: MemorySample {
                ram_used: sys.used_memory(),
                ram_total: sys.total_memory(),
                swap_used: sys.used_swap(),
                swap_total: sys.total_swap(),
            },
            disks: disk_samples(&disks),
            network: NetworkSample {
                rx_bytes_per_sec,
                tx_bytes_per_sec,
            },
            processes: process_sample(&sys),
            temperatures: temperature_samples(&components),
        });

        // Un instantané « top applications » toutes les dix secondes, quel que
        // soit l'intervalle d'échantillonnage choisi.
        if offset_secs >= next_application_at {
            top_applications.push(application_snapshot(&sys, offset_secs));
            while next_application_at <= offset_secs {
                next_application_at += APPLICATION_INTERVAL_SECS;
            }
        }

        let _ = app.emit(
            "diagnostic-progress",
            ProgressPayload {
                elapsed_secs: offset_secs.floor() as u64,
                duration_secs,
                sample_count: samples.len(),
            },
        );
    }

    if cancel.load(AtomicOrdering::SeqCst) {
        return CollectionOutcome::Cancelled {
            elapsed_secs: start.elapsed().as_secs(),
        };
    }

    // Pour un relevé plus court que la cadence, ou pour terminer sur l'état
    // final, on ajoute un dernier instantané si le précédent date de plus d'une
    // seconde.
    let final_offset = start.elapsed().as_secs_f64().min(duration_secs as f64);
    let needs_final = match top_applications.last() {
        Some(snapshot) => final_offset - snapshot.offset_secs >= 1.0,
        None => true,
    };
    if needs_final {
        top_applications.push(application_snapshot(&sys, final_offset));
    }

    CollectionOutcome::Completed {
        started_at,
        system,
        samples,
        top_applications,
    }
}

fn system_info(sys: &System) -> SystemInfo {
    SystemInfo {
        cpu_model: sys
            .cpus()
            .first()
            .map(|cpu| cpu.brand().trim().to_string())
            .filter(|brand| !brand.is_empty()),
        cpu_cores: sys.cpus().len(),
        ram_total: sys.total_memory(),
        swap_total: sys.total_swap(),
        os_name: System::name(),
        os_version: System::long_os_version().or_else(System::os_version),
        kernel_version: System::kernel_version(),
        uptime_secs: System::uptime(),
    }
}

fn cpu_sample(sys: &System) -> CpuSample {
    CpuSample {
        global_percent: round1(sys.global_cpu_usage()),
        cores_percent: sys
            .cpus()
            .iter()
            .map(|cpu| round1(cpu.cpu_usage()))
            .collect(),
        load_average: load_average(),
    }
}

#[cfg(target_os = "linux")]
fn load_average() -> Option<LoadAverage> {
    let load = System::load_average();
    Some(LoadAverage {
        one: round2(load.one),
        five: round2(load.five),
        fifteen: round2(load.fifteen),
    })
}

#[cfg(not(target_os = "linux"))]
fn load_average() -> Option<LoadAverage> {
    None
}

fn disk_samples(disks: &Disks) -> Vec<DiskSample> {
    disks
        .list()
        .iter()
        .map(|disk| {
            let total = disk.total_space();
            let used = total.saturating_sub(disk.available_space());
            DiskSample {
                name: disk.name().to_string_lossy().into_owned(),
                mount_point: disk.mount_point().display().to_string(),
                file_system: disk.file_system().to_string_lossy().into_owned(),
                used,
                total,
                usage_percent: if total == 0 {
                    0.0
                } else {
                    round1((used as f64 / total as f64 * 100.0) as f32)
                },
            }
        })
        .collect()
}

fn process_sample(sys: &System) -> ProcessSample {
    let mut processes: Vec<_> = sys
        .processes()
        .values()
        .filter(|process| process.thread_kind().is_none())
        .collect();

    processes.sort_by(|left, right| {
        right
            .cpu_usage()
            .total_cmp(&left.cpu_usage())
            .then_with(|| left.pid().as_u32().cmp(&right.pid().as_u32()))
    });
    let top_cpu = processes
        .iter()
        .take(5)
        .map(|process| process_entry(process))
        .collect();

    processes.sort_by(|left, right| {
        right
            .memory()
            .cmp(&left.memory())
            .then_with(|| left.pid().as_u32().cmp(&right.pid().as_u32()))
    });
    let top_memory = processes
        .iter()
        .take(5)
        .map(|process| process_entry(process))
        .collect();

    ProcessSample {
        top_cpu,
        top_memory,
    }
}

fn process_entry(process: &sysinfo::Process) -> ProcessEntry {
    ProcessEntry {
        pid: process.pid().as_u32(),
        name: process.name().to_string_lossy().into_owned(),
        cpu_percent: round1(process.cpu_usage()),
        memory_bytes: process.memory(),
    }
}

/// Regroupe les processus par nom d'application et renvoie les cinq plus
/// gourmands en CPU et en mémoire.
fn application_snapshot(sys: &System, offset_secs: f64) -> ApplicationSnapshot {
    let mut grouped: HashMap<String, ApplicationEntry> = HashMap::new();

    for process in sys
        .processes()
        .values()
        .filter(|process| process.thread_kind().is_none())
    {
        let name = process.name().to_string_lossy().into_owned();
        let entry = grouped
            .entry(name.clone())
            .or_insert_with(|| ApplicationEntry {
                name,
                process_count: 0,
                cpu_percent: 0.0,
                memory_bytes: 0,
                pids: Vec::new(),
            });

        entry.process_count += 1;
        entry.cpu_percent += process.cpu_usage();
        entry.memory_bytes += process.memory();
        entry.pids.push(process.pid().as_u32());
    }

    let mut applications: Vec<ApplicationEntry> = grouped.into_values().collect();
    for application in &mut applications {
        application.cpu_percent = round1(application.cpu_percent);
        application.pids.sort_unstable();
    }

    let mut by_cpu = applications.clone();
    by_cpu.sort_by(|left, right| {
        right
            .cpu_percent
            .total_cmp(&left.cpu_percent)
            .then_with(|| left.name.cmp(&right.name))
    });
    let top_cpu = by_cpu.into_iter().take(TOP_APPLICATIONS).collect();

    applications.sort_by(|left, right| {
        right
            .memory_bytes
            .cmp(&left.memory_bytes)
            .then_with(|| left.name.cmp(&right.name))
    });
    let top_memory = applications.into_iter().take(TOP_APPLICATIONS).collect();

    ApplicationSnapshot {
        offset_secs: round3(offset_secs),
        top_cpu,
        top_memory,
    }
}

fn temperature_samples(components: &Components) -> Option<Vec<TemperatureSample>> {
    let mut temperatures: Vec<TemperatureSample> = components
        .list()
        .iter()
        .filter_map(|component| {
            let label = component.label().trim();
            let celsius = component.temperature();
            if label.is_empty() || !celsius.is_finite() || !(-100.0..=200.0).contains(&celsius) {
                return None;
            }
            Some(TemperatureSample {
                label: label.to_string(),
                celsius: round1(celsius),
            })
        })
        .collect();

    if temperatures.is_empty() {
        return None;
    }

    temperatures.sort_by(|left, right| left.label.cmp(&right.label));
    Some(temperatures)
}

fn network_totals(networks: &Networks) -> (u64, u64) {
    let mut received = 0;
    let mut transmitted = 0;

    for (name, data) in networks.list() {
        if name == "lo" || name == "lo0" {
            continue;
        }
        received += data.total_received();
        transmitted += data.total_transmitted();
    }

    (received, transmitted)
}

/// Débit entre deux relevés. Un compteur qui recule (interface réinitialisée)
/// ou un intervalle nul renvoie zéro.
fn rate(current: u64, previous: u64, elapsed_secs: f64) -> u64 {
    if elapsed_secs <= 0.0 || current < previous {
        return 0;
    }
    ((current - previous) as f64 / elapsed_secs) as u64
}

/// Attend en petites tranches pour que l'annulation reste réactive.
fn sleep_cancellable(cancel: &AtomicBool, duration: Duration) -> bool {
    let deadline = Instant::now() + duration;
    loop {
        if cancel.load(AtomicOrdering::SeqCst) {
            return true;
        }

        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return cancel.load(AtomicOrdering::SeqCst);
        }

        std::thread::sleep(remaining.min(Duration::from_millis(100)));
    }
}

fn round1(value: f32) -> f32 {
    if value.is_finite() {
        (value * 10.0).round() / 10.0
    } else {
        0.0
    }
}

fn round2(value: f64) -> f64 {
    if value.is_finite() {
        (value * 100.0).round() / 100.0
    } else {
        0.0
    }
}

fn round3(value: f64) -> f64 {
    if value.is_finite() {
        (value * 1000.0).round() / 1000.0
    } else {
        0.0
    }
}
