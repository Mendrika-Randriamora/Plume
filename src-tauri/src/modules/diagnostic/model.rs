use serde::{Deserialize, Serialize};

/// Version du format JSON. À incrémenter si la structure change.
pub const SCHEMA_VERSION: u32 = 1;

/// Contenu complet d'un relevé, écrit dans `diag-<horodatage>.json`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticFile {
    pub meta: Meta,
    pub system: SystemInfo,
    pub samples: Vec<Sample>,
    /// Top applications relevées toutes les dix secondes, en plus des
    /// échantillons détaillés.
    pub top_applications: Vec<ApplicationSnapshot>,
    #[serde(default)]
    pub extras: Extras,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    /// Identifiant stable, également utilisé comme nom de fichier.
    pub id: String,
    /// Horodatage Unix (secondes) du début réel de la collecte.
    pub started_at: u64,
    /// Horodatage Unix (secondes) de la fin du relevé.
    pub finished_at: u64,
    /// Durée demandée par l'utilisateur, en secondes.
    pub requested_duration_secs: u64,
    /// Intervalle d'échantillonnage effectif, en secondes.
    pub interval_secs: u64,
    pub sample_count: usize,
    pub schema_version: u32,
}

/// Informations statiques, relevées une seule fois au démarrage.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub cpu_model: Option<String>,
    pub cpu_cores: usize,
    pub ram_total: u64,
    pub swap_total: u64,
    pub os_name: Option<String>,
    pub os_version: Option<String>,
    pub kernel_version: Option<String>,
    /// Durée depuis le démarrage de la machine, au début du relevé.
    pub uptime_secs: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    /// Décalage depuis le début du relevé, en secondes.
    pub offset_secs: f64,
    pub cpu: CpuSample,
    pub memory: MemorySample,
    pub disks: Vec<DiskSample>,
    pub network: NetworkSample,
    pub processes: ProcessSample,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperatures: Option<Vec<TemperatureSample>>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuSample {
    pub global_percent: f32,
    pub cores_percent: Vec<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub load_average: Option<LoadAverage>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadAverage {
    pub one: f64,
    pub five: f64,
    pub fifteen: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemorySample {
    pub ram_used: u64,
    pub ram_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskSample {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub used: u64,
    pub total: u64,
    pub usage_percent: f32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkSample {
    pub rx_bytes_per_sec: u64,
    pub tx_bytes_per_sec: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessSample {
    pub top_cpu: Vec<ProcessEntry>,
    pub top_memory: Vec<ProcessEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemperatureSample {
    pub label: String,
    pub celsius: f32,
}

/// Instantané des applications les plus gourmandes, pris toutes les dix
/// secondes. Les processus d'une même application sont regroupés par nom.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationSnapshot {
    /// Décalage depuis le début du relevé, en secondes.
    pub offset_secs: f64,
    pub top_cpu: Vec<ApplicationEntry>,
    pub top_memory: Vec<ApplicationEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationEntry {
    /// Nom de l'application (nom du processus).
    pub name: String,
    pub process_count: usize,
    /// Somme du CPU des processus de l'application, en pourcentage d'un cœur.
    pub cpu_percent: f32,
    /// Somme de la mémoire résidente des processus de l'application.
    pub memory_bytes: u64,
    pub pids: Vec<u32>,
}

/// Données Linux de fin de relevé. Chaque champ est absent si la commande a
/// échoué ou n'existe pas : un relevé ne doit jamais planter pour ces extras.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Extras {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed_units: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub journal_errors: Option<Vec<String>>,
}

/// État persistant, dans `diagnostic_state.json`.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredState {
    #[serde(default)]
    pub last_completed_at: Option<u64>,
    #[serde(default)]
    pub last_file: Option<String>,
}

/// Vue exposée à l'interface par `get_diagnostic_state`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticStateView {
    pub running: bool,
    pub running_elapsed_secs: Option<u64>,
    pub running_duration_secs: Option<u64>,
    pub last_completed_at: Option<u64>,
    pub last_file: Option<String>,
    pub cooldown_secs: u64,
    pub cooldown_remaining_secs: u64,
    pub bypass_cooldown: bool,
    pub can_start: bool,
    pub diagnostics_dir: String,
}
