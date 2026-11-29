//! Couche logique : réseau, configuration, persistance, mises à jour.
//!
//! Aucun de ces modules ne touche à l'UI : ils sont testables et appelés
//! exclusivement depuis des tâches asynchrones.

pub mod api;
pub mod config_manager;
pub mod log;
pub mod store;
pub mod updater;

use std::time::{SystemTime, UNIX_EPOCH};

/// Horodatage Unix courant (secondes).
pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Conversion date civile depuis les jours Unix (algorithme de Howard Hinnant).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `YYYY-MM-DD HH:MM` (heure UTC, aucun crate de date).
pub fn stamp(ts: u64) -> String {
    let days = (ts / 86_400) as i64;
    let secs = ts % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60
    )
}

/// `HH:MM:SS` pour les logs.
pub fn hms(ts: u64) -> String {
    let secs = ts % 86_400;
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

/// `MM:SS` pour les chronomètres.
pub fn mmss(total: u64) -> String {
    format!("{:02}:{:02}", total / 60, total % 60)
}

/// Exécute une opération bloquante (disque, SQLite) hors du runtime async :
/// aucune I/O ne doit immobiliser un worker Tokio.
pub async fn blocking<T, F>(work: F) -> Result<T, String>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| format!("tâche bloquante: {e}"))
}

/// Mémoire résidente du processus en Mo (Linux : `/proc/self/status`).
pub fn resident_mb() -> u64 {
    #[cfg(target_os = "linux")]
    {
        if let Ok(raw) = std::fs::read_to_string("/proc/self/status") {
            for line in raw.lines() {
                if let Some(rest) = line.strip_prefix("VmRSS:") {
                    if let Some(kb) = rest.split_whitespace().next() {
                        return kb.parse::<u64>().unwrap_or(0) / 1024;
                    }
                }
            }
        }
        0
    }
    #[cfg(not(target_os = "linux"))]
    {
        0
    }
}
