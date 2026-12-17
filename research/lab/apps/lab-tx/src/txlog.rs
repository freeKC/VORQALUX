//! Journal d'émission JSONL horodaté (banc de mesure, jamais une entrée du protocole).
//!
//! Une ligne JSON par enregistrement ; l'écriture se fait sur un thread dédié pour que le
//! thread de présentation ne bloque jamais sur le disque. Format `vqlab-txlog-1`, décrit dans
//! `research/lab/docs/EMETTEUR.md` :
//!
//! * `{"type":"start", …}` : campagne, écran, avertissements, GPU, fréquence QPC, liste lue ;
//! * `{"type":"first_present", …}` : première image de la campagne remise à l'écran ;
//! * `{"type":"sequence_start", …}` : fin de l'amorce, premier état compté de la séquence ;
//! * `{"type":"present", …}` : une ligne par présentation (tampon remis à `present`) ;
//! * `{"type":"state", …}` : bilan d'un état à la fin de son affichage ;
//! * `{"type":"end", …}` : bilan final (même contenu que `--report`).
//!
//! Les lignes `start`, `first_present` et `sequence_start` sont VIDÉES sur disque dès leur
//! écriture ([`TxLog::record_flush`]) : un outil externe (lab-run.sh) peut attendre la première
//! image réellement présentée en relisant le fichier pendant l'émission. Les autres lignes
//! passent par un tampon de 1 Mio (visibles au plus tard à la fin).

use std::io::Write;
use std::path::Path;
use std::sync::mpsc::{self, Sender};
use std::thread::JoinHandle;

use serde::Serialize;

use crate::dxgi::FrameStats;

/// Identifiant de format du journal.
pub const TXLOG_FORMAT: &str = "vqlab-txlog-1";

/// Une présentation.
#[derive(Debug, Clone, Serialize)]
pub struct PresentRecord {
    #[serde(rename = "type")]
    pub kind: &'static str,
    /// Indice de présentation (0, 1, 2…), toutes présentations comprises.
    pub present: u64,
    /// QPC au retour de l'acquisition du tampon d'échange (libération par la VSync).
    pub qpc_acquired: i64,
    /// QPC au retour de `present`.
    pub qpc_presented: i64,
    /// Numéro d'ordre de l'état dans la lecture (0, 1, 2… sans trou).
    pub seq: u64,
    pub cond: u16,
    pub state: u32,
    /// Rang de cette présentation dans l'affichage de l'état (0..tenue ; ≥ tenue = prolongé).
    pub repeat: u32,
    /// Intervalle depuis l'acquisition précédente (ms).
    pub interval_ms: Option<f64>,
    /// Intervalle > 1,5 période nominale : l'image précédente est restée affichée plus longtemps.
    pub late: bool,
    /// Rafraîchissements manqués estimés sur cet intervalle : round(intervalle / période) − 1.
    pub missed_est: u32,
    /// État suivant non prêt : l'état courant est re-présenté (prolongation).
    pub underflow: bool,
    /// État figé par l'auto-test.
    pub frozen: bool,
    /// Amorce : premier état tenu avant le début de la séquence (hors statistiques).
    pub lead_in: bool,
    /// États prêts d'avance dans l'anneau au moment de la présentation.
    pub ready: usize,
    /// `IDXGISwapChain::GetLastPresentCount` juste après `present` : identifiant DXGI de cette
    /// présentation, à rapprocher de `dxgi.present_count` / `present_refresh_count` des lignes
    /// suivantes pour imputer sans ambiguïté un rafraîchissement répété (RESONANCE RZ-3).
    pub present_id: Option<u32>,
    /// Statistiques DXGI lues juste après `present` (dernière présentation arrivée à l'écran).
    pub dxgi: Option<FrameStats>,
    /// HRESULT de `GetFrameStatistics` en cas d'échec.
    pub dxgi_error: Option<String>,
}

/// Bilan d'un état affiché.
#[derive(Debug, Clone, Serialize)]
pub struct StateRecord {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub seq: u64,
    /// Tour de la liste de lecture (0 = premier).
    pub tour: u64,
    pub cond: u16,
    pub state: u32,
    /// Tenue demandée (rafraîchissements).
    pub hold: u32,
    /// Présentations de cet état (hors gel).
    pub presents: u32,
    /// Présentations supplémentaires faute d'état suivant prêt.
    pub underflow_presents: u32,
    /// Présentations pendant un gel (auto-test).
    pub frozen_presents: u32,
    /// Rafraîchissements manqués estimés pendant l'affichage de l'état.
    pub missed_est: u32,
    /// Durée estimée en rafraîchissements : présentations + manqués (gel compris).
    pub refreshes_est: u32,
    /// Affiché plus longtemps que sa tenue (retard ou état suivant non prêt ; hors gel).
    pub prolonged: bool,
    /// Rafraîchissements manqués détectés à la première présentation de l'état : ils peuvent
    /// appartenir à l'état précédent (file de profondeur 1).
    pub missed_at_boundary: u32,
    /// `prolonged` ne repose que sur des manqués détectés à la frontière : imputation incertaine
    /// à ±1 état, à trancher par `present_id` et les statistiques DXGI.
    pub prolonged_uncertain: bool,
    /// État coupé par l'arrêt de l'émission (`--seconds`, Échap) avant d'avoir reçu sa tenue :
    /// ni prolongé ni raccourci, à exclure des rapports de durée (`vqlab analyze --txlog`).
    pub truncated: bool,
    pub first_present: u64,
    pub last_present: u64,
    pub qpc_first: i64,
    pub qpc_last: i64,
    /// QPC à la fin de la préparation de l'état (avance = `qpc_first − qpc_ready`).
    pub qpc_ready: i64,
    /// Temps de rendu CPU de l'état (ms) et d'écriture dans la texture (ms).
    pub render_ms: f64,
    pub upload_ms: f64,
}

/// Écrivain du journal (thread dédié). Chaque message porte la ligne et l'ordre de vider le
/// tampon (et le cache du système) après l'avoir écrite.
pub struct TxLog {
    tx: Option<Sender<(String, bool)>>,
    handle: Option<JoinHandle<std::io::Result<u64>>>,
}

impl TxLog {
    /// Journal inactif (aucune écriture).
    pub fn disabled() -> TxLog {
        TxLog {
            tx: None,
            handle: None,
        }
    }

    /// Crée (ou écrase) le fichier et démarre le thread d'écriture.
    pub fn create(path: &Path) -> std::io::Result<TxLog> {
        let file = std::fs::File::create(path)?;
        let (tx, rx) = mpsc::channel::<(String, bool)>();
        let handle = std::thread::Builder::new()
            .name("vq-lab-tx-log".into())
            .spawn(move || {
                let mut w = std::io::BufWriter::with_capacity(1 << 20, file);
                let mut n = 0u64;
                for (line, flush) in rx {
                    w.write_all(line.as_bytes())?;
                    w.write_all(b"\n")?;
                    n += 1;
                    if flush {
                        // Fil d'écriture : jamais celui de présentation, qui n'attend pas le disque.
                        w.flush()?;
                        w.get_ref().sync_data()?;
                    }
                }
                w.flush()?;
                Ok(n)
            })?;
        Ok(TxLog {
            tx: Some(tx),
            handle: Some(handle),
        })
    }

    /// Ajoute un enregistrement sérialisable.
    pub fn record<T: Serialize>(&self, v: &T) {
        self.send(v, false);
    }

    /// Ajoute un enregistrement et le vide sur disque dès qu'il est écrit (lignes attendues par
    /// un outil externe pendant l'émission : `start`, `first_present`, `sequence_start`).
    pub fn record_flush<T: Serialize>(&self, v: &T) {
        self.send(v, true);
    }

    fn send<T: Serialize>(&self, v: &T, flush: bool) {
        if let Some(tx) = &self.tx {
            if let Ok(s) = serde_json::to_string(v) {
                let _ = tx.send((s, flush));
            }
        }
    }

    /// Ferme le journal ; retourne le nombre de lignes écrites.
    pub fn finish(mut self) -> std::io::Result<u64> {
        drop(self.tx.take());
        match self.handle.take() {
            Some(h) => h
                .join()
                .map_err(|_| std::io::Error::other("thread du journal interrompu"))?,
            None => Ok(0),
        }
    }
}

impl Drop for TxLog {
    fn drop(&mut self) {
        drop(self.tx.take());
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_one_json_object_per_line() {
        let dir = std::env::temp_dir().join(format!("lab-tx-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tx_log.jsonl");
        let log = TxLog::create(&path).unwrap();
        log.record(&serde_json::json!({"type": "start", "format": TXLOG_FORMAT}));
        for p in 0..3u64 {
            log.record(&PresentRecord {
                kind: "present",
                present: p,
                qpc_acquired: 100 + p as i64,
                qpc_presented: 101 + p as i64,
                seq: p / 2,
                cond: 0,
                state: (p / 2) as u32,
                repeat: (p % 2) as u32,
                interval_ms: (p > 0).then_some(8.33),
                late: false,
                missed_est: 0,
                underflow: false,
                frozen: false,
                lead_in: false,
                ready: 4,
                present_id: Some(p as u32 + 1),
                dxgi: (p == 2).then_some(FrameStats {
                    present_count: 7,
                    present_refresh_count: 9,
                    sync_refresh_count: 9,
                    sync_qpc: 12345,
                }),
                dxgi_error: None,
            });
        }
        assert_eq!(log.finish().unwrap(), 4);
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<serde_json::Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0]["format"], TXLOG_FORMAT);
        assert_eq!(lines[3]["type"], "present");
        assert_eq!(lines[3]["present"], 2);
        assert_eq!(lines[3]["dxgi"]["present_refresh_count"], 9);
        assert!(lines[1]["interval_ms"].is_null());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Séance 1 : lab-run.sh lançait la capture après un `sleep 3` et l'émetteur n'a affiché que
    /// 1,2 s plus tard. La ligne `first_present` doit être lisible par un autre lecteur PENDANT
    /// l'émission (journal encore ouvert), pas seulement à la fermeture.
    #[test]
    fn flushed_lines_are_visible_before_the_log_is_closed() {
        let dir = std::env::temp_dir().join(format!("lab-tx-log-flush-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tx_log.jsonl");
        let log = TxLog::create(&path).unwrap();
        log.record(&serde_json::json!({"type": "present", "present": 0}));
        log.record_flush(&serde_json::json!({"type": "first_present", "present": 0}));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let text = loop {
            let t = std::fs::read_to_string(&path).unwrap();
            if t.contains("first_present") || std::time::Instant::now() > deadline {
                break t;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        // Les lignes précédentes sont vidées avec elle (ordre conservé), le journal reste ouvert.
        let types: Vec<String> = text
            .lines()
            .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["type"].to_string())
            .collect();
        assert_eq!(types, ["\"present\"", "\"first_present\""]);
        log.record(&serde_json::json!({"type": "end"}));
        assert_eq!(log.finish().unwrap(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
