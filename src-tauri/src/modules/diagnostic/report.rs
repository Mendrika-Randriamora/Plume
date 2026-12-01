use std::{collections::HashMap, path::Path};

use serde::Serialize;

use super::model::DiagnosticFile;

/// Gravité d'un constat ou d'une mesure. L'ordre permet de ne garder que le
/// niveau le plus élevé quand plusieurs seuils se cumulent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

/// Bilan global affiché en tête du résumé.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Good,
    Watch,
    Critical,
}

/// Résumé exploitable par l'interface. Toutes les valeurs sont brutes : la
/// traduction et le formatage (pourcentage, octets, date) restent côté frontend.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticReport {
    pub file: String,
    pub started_at: u64,
    pub finished_at: u64,
    pub duration_secs: u64,
    pub sample_count: usize,
    pub score: u8,
    pub status: Status,
    pub metrics: Vec<ReportMetric>,
    pub findings: Vec<Finding>,
    pub top_cpu: Vec<ReportApplication>,
    pub top_memory: Vec<ReportApplication>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportMetric {
    /// Identifiant stable utilisé comme clé de traduction.
    pub id: String,
    pub value: f64,
    /// `percent`, `celsius` ou `count`.
    pub unit: String,
    pub severity: Severity,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// Identifiant stable utilisé comme clé de traduction.
    pub id: String,
    pub severity: Severity,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportApplication {
    pub name: String,
    pub process_count: usize,
    /// Somme du CPU des processus, en pourcentage d'un cœur.
    pub cpu_percent: f32,
    /// Somme de la mémoire résidente des processus.
    pub memory_bytes: u64,
}

/// Analyse déterministe du relevé, exécutée localement : aucun appel réseau ni
/// modèle externe n'est nécessaire pour produire des conseils.
pub fn build(file: &DiagnosticFile, path: &Path) -> DiagnosticReport {
    let sample_count = file.samples.len();
    let mut cpu_sum = 0.0f64;
    let mut cpu_peak = 0.0f64;
    let mut ram_peak = 0.0f64;
    let mut swap_peak = 0.0f64;
    let mut disk_peak = -1.0f32;
    let mut disk_target: Option<String> = None;
    let mut temperature_peak = f32::MIN;
    let mut temperature_target: Option<String> = None;

    for sample in &file.samples {
        let cpu = sample.cpu.global_percent as f64;
        cpu_sum += cpu;
        cpu_peak = cpu_peak.max(cpu);

        if sample.memory.ram_total > 0 {
            let used = sample.memory.ram_used as f64 / sample.memory.ram_total as f64 * 100.0;
            ram_peak = ram_peak.max(used);
        }
        if sample.memory.swap_total > 0 {
            let used = sample.memory.swap_used as f64 / sample.memory.swap_total as f64 * 100.0;
            swap_peak = swap_peak.max(used);
        }

        for disk in &sample.disks {
            if disk.usage_percent > disk_peak {
                disk_peak = disk.usage_percent;
                disk_target = Some(disk.mount_point.clone());
            }
        }

        if let Some(temperatures) = &sample.temperatures {
            for temperature in temperatures {
                if temperature.celsius > temperature_peak {
                    temperature_peak = temperature.celsius;
                    temperature_target = Some(temperature.label.clone());
                }
            }
        }
    }

    let cpu_average = if sample_count > 0 {
        cpu_sum / sample_count as f64
    } else {
        0.0
    };

    let cpu_average_severity = threshold(cpu_average, 75.0, 90.0);
    let cpu_peak_severity = threshold(cpu_peak, 90.0, 98.0);
    let ram_severity = threshold(ram_peak, 85.0, 95.0);
    let swap_severity = threshold(swap_peak, 25.0, 75.0);
    let disk_severity = threshold(disk_peak as f64, 90.0, 95.0);
    let temperature_severity = if temperature_target.is_some() {
        threshold(temperature_peak as f64, 80.0, 90.0)
    } else {
        Severity::Info
    };

    let failed_units = file.extras.failed_units.as_deref().unwrap_or_default();
    let journal_errors = file.extras.journal_errors.as_deref().unwrap_or_default();

    let mut metrics = vec![
        ReportMetric {
            id: "cpuAvg".into(),
            value: round1(cpu_average),
            unit: "percent".into(),
            severity: cpu_average_severity,
            target: None,
        },
        ReportMetric {
            id: "cpuPeak".into(),
            value: round1(cpu_peak),
            unit: "percent".into(),
            severity: cpu_peak_severity,
            target: None,
        },
        ReportMetric {
            id: "ramPeak".into(),
            value: round1(ram_peak),
            unit: "percent".into(),
            severity: ram_severity,
            target: None,
        },
        ReportMetric {
            id: "swapPeak".into(),
            value: round1(swap_peak),
            unit: "percent".into(),
            severity: swap_severity,
            target: None,
        },
    ];

    if disk_target.is_some() {
        metrics.push(ReportMetric {
            id: "diskPeak".into(),
            value: round1(disk_peak as f64),
            unit: "percent".into(),
            severity: disk_severity,
            target: disk_target.clone(),
        });
    }
    if temperature_target.is_some() {
        metrics.push(ReportMetric {
            id: "temperaturePeak".into(),
            value: round1(temperature_peak as f64),
            unit: "celsius".into(),
            severity: temperature_severity,
            target: temperature_target.clone(),
        });
    }
    if file.extras.failed_units.is_some() {
        metrics.push(ReportMetric {
            id: "failedUnits".into(),
            value: failed_units.len() as f64,
            unit: "count".into(),
            severity: if failed_units.is_empty() {
                Severity::Info
            } else {
                Severity::Warning
            },
            target: None,
        });
    }
    if file.extras.journal_errors.is_some() {
        metrics.push(ReportMetric {
            id: "journalErrors".into(),
            value: journal_errors.len() as f64,
            unit: "count".into(),
            severity: match journal_errors.len() {
                0 => Severity::Info,
                1..=19 => Severity::Info,
                _ => Severity::Warning,
            },
            target: None,
        });
    }

    let mut findings = Vec::new();

    if cpu_peak_severity >= Severity::Warning {
        findings.push(finding(
            "cpu_high",
            cpu_peak_severity,
            Some(cpu_peak),
            Some("percent"),
            None,
        ));
    } else if cpu_average_severity >= Severity::Warning {
        findings.push(finding(
            "cpu_load",
            cpu_average_severity,
            Some(cpu_average),
            Some("percent"),
            None,
        ));
    }
    if ram_severity >= Severity::Warning {
        findings.push(finding(
            "ram_high",
            ram_severity,
            Some(ram_peak),
            Some("percent"),
            None,
        ));
    }
    if swap_severity >= Severity::Warning {
        findings.push(finding(
            "swap_high",
            swap_severity,
            Some(swap_peak),
            Some("percent"),
            None,
        ));
    }
    if disk_severity >= Severity::Warning {
        findings.push(finding(
            "disk_high",
            disk_severity,
            Some(disk_peak as f64),
            Some("percent"),
            disk_target.clone(),
        ));
    }
    if temperature_severity >= Severity::Warning {
        findings.push(finding(
            "temperature_high",
            temperature_severity,
            Some(temperature_peak as f64),
            Some("celsius"),
            temperature_target.clone(),
        ));
    }
    if !failed_units.is_empty() {
        let target = if failed_units.len() <= 3 {
            Some(failed_units.join(", "))
        } else {
            None
        };
        findings.push(finding(
            "failed_units",
            Severity::Warning,
            Some(failed_units.len() as f64),
            Some("count"),
            target,
        ));
    }
    if journal_errors.len() >= 20 {
        findings.push(finding(
            "journal_errors",
            Severity::Warning,
            Some(journal_errors.len() as f64),
            Some("count"),
            None,
        ));
    }

    let (top_cpu, top_memory) = top_applications(file);

    // Une application qui concentre l'essentiel du CPU ou de la mémoire mérite
    // un conseil dédié, même si les moyennes globales restent basses.
    if let Some(application) = top_cpu.first() {
        let cores = file.system.cpu_cores.max(1) as f32;
        let share = application.cpu_percent / (cores * 100.0) * 100.0;
        if share >= 80.0 {
            findings.push(finding(
                "app_cpu",
                if share >= 95.0 {
                    Severity::Critical
                } else {
                    Severity::Warning
                },
                Some(share as f64),
                Some("percent"),
                Some(application.name.clone()),
            ));
        }
    }
    if let Some(application) = top_memory.first() {
        if file.system.ram_total > 0 {
            let share = application.memory_bytes as f64 / file.system.ram_total as f64 * 100.0;
            if share >= 60.0 {
                findings.push(finding(
                    "app_memory",
                    if share >= 80.0 {
                        Severity::Critical
                    } else {
                        Severity::Warning
                    },
                    Some(share),
                    Some("percent"),
                    Some(application.name.clone()),
                ));
            }
        }
    }

    let mut score = 100i32;
    for finding in &findings {
        score -= match finding.severity {
            Severity::Critical => 25,
            Severity::Warning => 12,
            Severity::Info => 3,
        };
    }
    let score = score.clamp(0, 100) as u8;
    let status = if findings
        .iter()
        .any(|finding| finding.severity == Severity::Critical)
    {
        Status::Critical
    } else if findings
        .iter()
        .any(|finding| finding.severity == Severity::Warning)
    {
        Status::Watch
    } else {
        Status::Good
    };

    DiagnosticReport {
        file: path.display().to_string(),
        started_at: file.meta.started_at,
        finished_at: file.meta.finished_at,
        duration_secs: file.meta.finished_at.saturating_sub(file.meta.started_at),
        sample_count,
        score,
        status,
        metrics,
        findings,
        top_cpu,
        top_memory,
    }
}

/// Regroupe les instantanés « top applications » et garde le pic de chaque
/// application, pour éviter qu'une mesure ponctuelle ne soit diluée.
fn top_applications(file: &DiagnosticFile) -> (Vec<ReportApplication>, Vec<ReportApplication>) {
    let mut applications: HashMap<String, ReportApplication> = HashMap::new();

    for snapshot in &file.top_applications {
        for application in snapshot.top_cpu.iter().chain(snapshot.top_memory.iter()) {
            let entry = applications
                .entry(application.name.clone())
                .or_insert_with(|| ReportApplication {
                    name: application.name.clone(),
                    process_count: 0,
                    cpu_percent: 0.0,
                    memory_bytes: 0,
                });

            entry.cpu_percent = entry.cpu_percent.max(application.cpu_percent);
            entry.memory_bytes = entry.memory_bytes.max(application.memory_bytes);
            entry.process_count = entry.process_count.max(application.process_count);
        }
    }

    let mut all: Vec<ReportApplication> = applications.into_values().collect();

    let mut top_cpu = all.clone();
    top_cpu.sort_by(|left, right| {
        right
            .cpu_percent
            .total_cmp(&left.cpu_percent)
            .then_with(|| left.name.cmp(&right.name))
    });
    top_cpu.truncate(5);

    all.sort_by(|left, right| {
        right
            .memory_bytes
            .cmp(&left.memory_bytes)
            .then_with(|| left.name.cmp(&right.name))
    });
    all.truncate(5);

    (top_cpu, all)
}

fn finding(
    id: &str,
    severity: Severity,
    value: Option<f64>,
    unit: Option<&str>,
    target: Option<String>,
) -> Finding {
    Finding {
        id: id.to_string(),
        severity,
        value,
        unit: unit.map(str::to_string),
        target,
    }
}

fn threshold(value: f64, warning: f64, critical: f64) -> Severity {
    if value >= critical {
        Severity::Critical
    } else if value >= warning {
        Severity::Warning
    } else {
        Severity::Info
    }
}

fn round1(value: f64) -> f64 {
    if value.is_finite() {
        (value * 10.0).round() / 10.0
    } else {
        0.0
    }
}
