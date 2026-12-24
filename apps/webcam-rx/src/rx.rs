//! Réception temps réel : images de la source vers la session rapide native de la façade
//! (`vorqalux_rx::runtime::fast::FastSession`, la même que celle du téléphone : pipeline FF1
//! temps réel, ingestion, magasin persistant, reprise, SHA-256 relu), ligne de progression chaque
//! seconde, arrêt propre, bilan.
//!
//! ```text
//! fil principal (capture) : source.next_frame → horodatage retenu (TsPolicy) → pertes
//!     (LossCounter) → FastSession::submit (n'attend jamais) → enregistrement et journal confiés
//!     au fil d'écriture (file bornée, jamais d'attente)
//! fil de relevé (1 Hz)   : instantané de la session → ligne de progression ; fin du fichier,
//!     durée maximale → arrêt demandé
//! ```

use std::fs::File;
use std::io::{BufWriter, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use vorqalux_rx::runtime::fast::{sha256_file, FastFinal, FastFrame, FastSession, FastSubmit};
use vorqalux_rx::runtime::list_sessions;

use crate::args::Args;
use crate::console::say;
use crate::luma;
use crate::record::{DiskWriter, RecordFields};
use crate::source::FrameSource;
use crate::timing::{IntervalStats, LossCounter, TsPolicy};

/// Configuration de base : réglages par défaut de la session (ceux du produit), consentement
/// au premier manifeste valide (aucune information de l'émission n'est donnée au récepteur) et
/// empreintes de décodage (comparaison avec le rejeu de la session native ; sans effet sur le
/// décodage).
pub const BASE_CONFIG: &str = r#"{"accept":"first","fingerprint":true}"#;

/// Codes de sortie.
pub mod exit {
    /// Fichier reconstruit (et conforme à `--expect-sha256` s'il est donné).
    pub const OK: u8 = 0;
    /// Erreur.
    pub const ERROR: u8 = 1;
    /// Arrêt sans fichier complet.
    pub const INCOMPLETE: u8 = 3;
    /// Fichier reconstruit, SHA-256 différent de l'attendu.
    pub const MISMATCH: u8 = 4;
}

/// Fusionne `--config` (objet JSON) aux réglages de base.
pub fn merged_config(user: Option<&str>) -> Result<String, String> {
    let mut base: serde_json::Value = serde_json::from_str(BASE_CONFIG).expect("JSON de base");
    if let Some(u) = user.filter(|u| !u.trim().is_empty()) {
        let v: serde_json::Value =
            serde_json::from_str(u).map_err(|e| format!("--config : JSON illisible : {e}"))?;
        let serde_json::Value::Object(m) = v else {
            return Err("--config : objet JSON attendu".into());
        };
        let o = base.as_object_mut().expect("objet");
        for (k, v) in m {
            o.insert(k, v);
        }
    }
    Ok(base.to_string())
}

/// Verrou tenu pendant une réception.
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
type StoreLock = crate::linux::FileLock;
/// Verrou tenu pendant une réception.
#[cfg(not(all(target_os = "linux", target_pointer_width = "64")))]
type StoreLock = File;

/// Verrou du magasin entre processus, libéré par le système à la mort du processus, même brutale
/// (Windows : fichier ouvert sans partage ; Linux : verrou consultatif du fichier, que cet outil
/// seul respecte). Ailleurs : aucun (bail du seul processus).
fn lock_store(store: &Path) -> Result<Option<StoreLock>, String> {
    std::fs::create_dir_all(store).map_err(|e| format!("{} : {e}", store.display()))?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let p = store.join(".verrou-vq-webcam-rx");
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(&p)
        {
            Ok(f) => Ok(Some(f)),
            Err(e) if e.raw_os_error() == Some(32) => Err(format!(
                "{} : magasin déjà ouvert par un autre processus vq-webcam-rx",
                store.display()
            )),
            Err(e) => Err(format!("{} : {e}", p.display())),
        }
    }
    #[cfg(all(target_os = "linux", target_pointer_width = "64"))]
    {
        let p = store.join(".verrou-vq-webcam-rx");
        let f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&p)
            .map_err(|e| format!("{} : {e}", p.display()))?;
        match crate::linux::try_lock(f) {
            Ok(Some(held)) => Ok(Some(held)),
            Ok(None) => Err(format!(
                "{} : magasin déjà ouvert par un autre processus vq-webcam-rx",
                store.display()
            )),
            Err(e) => Err(format!(
                "{} : ce système de fichiers ne permet pas de verrouiller le magasin ({e}) ; \
                 choisir un dossier local",
                p.display()
            )),
        }
    }
    #[cfg(not(any(windows, all(target_os = "linux", target_pointer_width = "64"))))]
    {
        Ok(None)
    }
}

/// Lève l'arrêt à sa destruction : si le fil de capture panique, le fil de relevé finit, la portée des
/// fils rend la main et la source est détruite (caméra remise en état).
struct StopAtEnd<'a>(&'a AtomicBool);

impl Drop for StopAtEnd<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// Compteurs de la capture lus par le fil de relevé.
#[derive(Default)]
struct Live {
    received: AtomicU64,
    lost: AtomicU64,
    refused: AtomicU64,
    mean_x100: AtomicU64,
}

/// Quantiles d'une série (ms).
fn quantiles_ms(v: &mut [i64]) -> serde_json::Value {
    if v.is_empty() {
        return serde_json::Value::Null;
    }
    v.sort_unstable();
    let q = |x: f64| v[((v.len() - 1) as f64 * x).round() as usize] as f64 * 1e-6;
    serde_json::json!({"n": v.len(), "mediane_ms": q(0.5), "p95_ms": q(0.95), "max_ms": q(1.0)})
}

fn kio(v: f64) -> String {
    format!("{:.1}", v / 1024.0)
}

fn fmt_s(s: f64) -> String {
    if s >= 90.0 {
        format!("{:.0} min {:02.0} s", (s / 60.0).floor(), s % 60.0)
    } else {
        format!("{s:.0} s")
    }
}

/// Totaux de l'instantané précédent (pour les grandeurs par seconde).
#[derive(Default, Clone, Copy)]
struct Prev {
    received: u64,
    processed: u64,
    locked: u64,
    banner: u64,
    states: u64,
}

/// Blocs d'un type de la session (montrés et décodés).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeBlocks {
    /// Type (`c8:0`…).
    pub kind: String,
    /// Blocs décodés.
    pub decoded: u64,
    /// Blocs montrés.
    pub shown: u64,
}

/// Relevé d'une seconde de réception, tiré des compteurs réels de la capture et de l'instantané
/// de la session : la ligne de progression de la console ([`ProgressSample::line`]) et les
/// indicateurs de l'écran Recevoir de l'application de bureau en sont deux présentations.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressSample {
    /// Secondes depuis le début de la capture (horloge de l'hôte).
    pub t_s: f64,
    /// Images reçues de la source (cumul).
    pub images: u64,
    /// Images reçues pendant la dernière seconde.
    pub images_last_s: u64,
    /// Images perdues passées à la session (cumul).
    pub lost: u64,
    /// Images que la session n'a pas prises (cumul).
    pub refused: u64,
    /// Images traitées par la session pendant la dernière seconde.
    pub processed_last_s: u64,
    /// Dont trame vue (marqueurs verrouillés).
    pub locked_last_s: u64,
    /// Dont bandeau lu.
    pub banner_last_s: u64,
    /// États décodés (cumul).
    pub states: u64,
    /// États décodés pendant la dernière seconde.
    pub states_last_s: u64,
    /// Blocs par type (source 0) ; vide si la session ne les détaille pas encore.
    pub types: Vec<TypeBlocks>,
    /// Blocs décodés (tous types).
    pub blocks_decoded: u64,
    /// Blocs montrés (tous types).
    pub blocks_shown: u64,
    /// Octets prouvés (vérifiés), si un manifeste est accepté.
    pub verified_bytes: Option<u64>,
    /// Taille du fichier, si un manifeste est accepté.
    pub file_size: Option<u64>,
    /// Nom (assaini) du fichier de la session active, si un manifeste est accepté : affiché
    /// par l'écran Recevoir de l'application de bureau ; absent de la ligne de la console.
    pub file_name: Option<String>,
    /// Symboles (chunk, ESI) nouveaux écrits dans le magasin (cumul, compteur `symbols_unique`
    /// du récepteur) : progression de la collecte avant toute vérification de chunk.
    pub symbols_unique: u64,
    /// Symboles remis au récepteur (cumul, doublons compris) : présence du signal.
    pub symbols_received: u64,
    /// Symboles à réunir pour le fichier (champ `progress.symbols_needed` de l'instantané, ABI 2.5 :
    /// K par chunk, moins le bourrage connu du dernier, ADR 0022), si un manifeste est accepté.
    pub symbols_needed: Option<u64>,
    /// Symboles utiles détenus (Σ min(symboles complets du chunk, besoin du chunk), reprise
    /// comprise : `progress.symbols_useful`), si un manifeste est accepté. Leur égalité ne veut pas
    /// dire fichier reçu.
    pub symbols_useful: Option<u64>,
    /// Fraction prouvée.
    pub fraction: Option<f64>,
    /// Débit utile moyen (octets prouvés par seconde), s'il est positif.
    pub rate_bytes_per_s: Option<f64>,
    /// Luminance moyenne de la dernière image mesurée (0 à 255).
    pub y_mean: f64,
    /// Fichier publié par la session.
    pub complete: bool,
    /// Fichier annoncé qui attend l'accord de l'utilisateur (session en mode d'acceptation
    /// `manual`, état `AWAIT_CONFIRMATION`) ; absent de la ligne de la console.
    pub pending_file: Option<PendingFile>,
}

/// Fichier annoncé par l'émetteur, en attente de l'accord de l'utilisateur (manifeste en attente
/// de l'instantané de la session).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingFile {
    /// Identifiant du manifeste (64 chiffres hexadécimaux), à rendre à [`Report::take_confirm`].
    pub manifest_id: String,
    /// Nom assaini du fichier.
    pub name: String,
    /// Taille (octets).
    pub size: u64,
}

impl ProgressSample {
    /// Part (0 à 1) des images traitées dans la dernière seconde comptées dans `x`.
    pub fn share(&self, x: u64) -> Option<f64> {
        (self.processed_last_s > 0).then(|| x as f64 / self.processed_last_s as f64)
    }

    /// Temps restant estimé au débit utile moyen (s).
    pub fn remaining_s(&self) -> Option<f64> {
        match (self.verified_bytes, self.file_size, self.rate_bytes_per_s) {
            (Some(v), Some(n), Some(r)) if v < n => Some(n.saturating_sub(v) as f64 / r),
            _ => None,
        }
    }

    /// Ligne de progression de la console (une par seconde).
    pub fn line(&self) -> String {
        let pct = |x: u64| {
            if self.processed_last_s == 0 {
                "-".to_string()
            } else {
                format!("{:.0} %", 100.0 * x as f64 / self.processed_last_s as f64)
            }
        };
        let t = self.t_s;
        let rec = self.images;
        let mut line = format!(
            "[{t:>5.0} s] images {rec} ({} i/s) perdues {} refusées {} | trame vue {} bandeau lu {} \
             | états {} (+{}/s)",
            self.images_last_s,
            self.lost,
            self.refused,
            pct(self.locked_last_s),
            pct(self.banner_last_s),
            self.states,
            self.states_last_s,
        );
        let types: Vec<String> = self
            .types
            .iter()
            .map(|t| format!("{} {}/{}", t.kind, t.decoded, t.shown))
            .collect();
        if types.is_empty() {
            line.push_str(&format!(
                " | blocs {}/{}",
                self.blocks_decoded, self.blocks_shown
            ));
        } else {
            line.push_str(&format!(" | blocs {}", types.join(" ")));
        }
        match (self.verified_bytes, self.file_size, self.fraction) {
            (Some(v), Some(n), Some(f)) => {
                line.push_str(&format!(" | prouvés {v} / {n} o ({:.1} %)", 100.0 * f));
                if let Some(r) = self.rate_bytes_per_s {
                    line.push_str(&format!(" | débit {} Kio/s", kio(r)));
                    if let Some(rest) = self.remaining_s() {
                        line.push_str(&format!(" | reste ≈ {}", fmt_s(rest)));
                    }
                }
            }
            _ => line.push_str(" | aucun manifeste"),
        }
        line.push_str(&format!(" | Y moy {:.0}", self.y_mean));
        line
    }
}

/// Relevé d'une seconde (met à jour les totaux précédents).
fn sample(
    t: f64,
    s: &vorqalux_rx::runtime::fast::FastSnapshot,
    live: &Live,
    prev: &mut Prev,
) -> ProgressSample {
    let rec = live.received.load(Ordering::Relaxed);
    let f = &s.frames;
    let d = |a: u64, b: u64| a.saturating_sub(b);
    let types = s
        .sources
        .first()
        .map(|src| {
            src.types
                .iter()
                .map(|t| TypeBlocks {
                    kind: t.kind.to_string(),
                    decoded: t.blocks_decoded,
                    shown: t.blocks_shown,
                })
                .collect()
        })
        .unwrap_or_default();
    let out = ProgressSample {
        t_s: t,
        images: rec,
        images_last_s: d(rec, prev.received),
        lost: live.lost.load(Ordering::Relaxed),
        refused: live.refused.load(Ordering::Relaxed),
        processed_last_s: d(f.processed, prev.processed),
        locked_last_s: d(f.locked, prev.locked),
        banner_last_s: d(f.with_banner, prev.banner),
        states: s.states.decoded,
        states_last_s: d(s.states.decoded, prev.states),
        types,
        blocks_decoded: s.blocks.decoded,
        blocks_shown: s.blocks.shown,
        verified_bytes: s.progress.as_ref().map(|p| p.verified_bytes),
        file_size: s.progress.as_ref().map(|p| p.file_size),
        file_name: s
            .progress
            .as_ref()
            .and(s.manifest.as_ref())
            .map(|m| m.safe_name.clone()),
        symbols_unique: s.rx_counters.symbols_unique,
        symbols_received: s.ingest.symbols,
        symbols_needed: s.progress.as_ref().map(|p| p.symbols_needed),
        symbols_useful: s.progress.as_ref().map(|p| p.symbols_useful),
        fraction: s.progress.as_ref().map(|p| p.fraction),
        rate_bytes_per_s: s.throughput.verified_bytes_per_s_avg.filter(|r| *r > 0.0),
        y_mean: live.mean_x100.load(Ordering::Relaxed) as f64 / 100.0,
        complete: s.final_file.is_some(),
        pending_file: s
            .pending_manifest
            .as_ref()
            .filter(|_| s.state == "AWAIT_CONFIRMATION")
            .map(|m| PendingFile {
                manifest_id: m.manifest_id.clone(),
                name: m.safe_name.clone(),
                size: m.file_size,
            }),
    };
    *prev = Prev {
        received: rec,
        processed: f.processed,
        locked: f.locked,
        banner: f.with_banner,
        states: s.states.decoded,
    };
    out
}

/// Destinataire des messages de la réception : la console pour le binaire ([`Console`]),
/// l'écran Recevoir pour l'application de bureau. Appelé depuis le fil de capture et le fil de
/// relevé (d'où `Sync`).
pub trait Report: Sync {
    /// Ligne d'information (sortie standard de la console).
    fn out(&self, line: &str);
    /// Ligne d'erreur ou d'essai (sortie d'erreur de la console).
    fn err(&self, line: &str);
    /// Source ouverte et configuration de la session, avant la première image.
    fn started(&self, _desc: &crate::source::SourceDesc, _config: &str) {}
    /// Relevé de chaque seconde (même sans ligne de progression, `--quiet`).
    fn progress(&self, _sample: &ProgressSample) {}
    /// Aperçu de la caméra (écran Recevoir) : si présent, le fil de capture y propose chaque
    /// image APRÈS sa remise à la session ([`crate::preview`] : copie réduite, en mémoire, jamais
    /// d'attente). Absent pour la console.
    fn preview(&self) -> Option<&crate::preview::PreviewTap> {
        None
    }
    /// Accord de l'utilisateur à transmettre à la session (identifiant d'un manifeste en
    /// attente, [`PendingFile::manifest_id`]) : relevé toutes les 50 ms par le fil de relevé.
    /// Toujours `None` pour la console (acceptation `first` de la ligne de commande).
    fn take_confirm(&self) -> Option<String> {
        None
    }
    /// Issue de l'accord transmis (`Err` : refus de la session, par exemple place insuffisante).
    fn confirmed(&self, _manifest_id: &str, _result: Result<(), String>) {}
}

/// Console du binaire : sorties standard et d'erreur ; une sortie fermée ne gêne pas la réception
/// ([`crate::console`]).
pub struct Console;

impl Report for Console {
    fn out(&self, line: &str) {
        say!("{line}");
    }
    fn err(&self, line: &str) {
        crate::console::err(format_args!("{line}"));
    }
}

/// Fichier reconstruit et livré dans le dossier de sortie.
#[derive(Debug, Clone, PartialEq)]
pub struct Delivered {
    /// Copie écrite dans le dossier de sortie (jamais un fichier existant écrasé).
    pub path: PathBuf,
    /// Nom assaini donné par la session (manifeste). La copie porte ce nom, ou `nom (1).ext`,
    /// `nom (2).ext`… si ce nom était déjà pris dans le dossier de sortie : c'est ce nom-ci,
    /// pas celui de la copie, que la reconnaissance du contenu livré examine (ADR 0019).
    pub safe_name: String,
    /// Taille (octets).
    pub size: u64,
    /// SHA-256 relu sur la copie.
    pub sha256: String,
    /// SHA-256 annoncé par le manifeste.
    pub manifest_sha256: String,
    /// Copie conforme au manifeste.
    pub manifest_ok: bool,
    /// Copie conforme au SHA-256 attendu, s'il est donné.
    pub expected_ok: Option<bool>,
}

/// Issue d'une réception.
#[derive(Debug, Clone, PartialEq)]
pub struct RunOutcome {
    /// Code de sortie ([`exit`]).
    pub code: u8,
    /// Verdict lisible (première ligne du résumé).
    pub verdict: String,
    /// Cause de l'arrêt de la capture.
    pub stop_reason: String,
    /// Fichier livré.
    pub file: Option<Delivered>,
    /// Bilan JSON écrit.
    pub bilan: PathBuf,
    /// Erreur de capture.
    pub capture_error: Option<String>,
    /// Temps jusqu'au fichier (horloge de la session, s).
    pub time_to_file_s: Option<f64>,
    /// Seuil de pureté effectif de la session.
    pub ruler_purity: f32,
    /// Images reçues de la source.
    pub images: u64,
    /// Images perdues passées à la session.
    pub lost: u64,
    /// Cadence mesurée sur les horodatages retenus (i/s).
    pub fps_measured: Option<f64>,
    /// Statut final de la session (`PASS`, `INCOMPLETE`…).
    pub status: String,
}

/// Numéro le plus grand essayé pour un nom déjà pris (`nom (9999).ext`) ; au-delà, la livraison
/// échoue avec un message et le fichier reste dans le magasin. Le nom assaini tient en 128 octets
/// (`sanitize_name`) : avec ce suffixe de 7 octets au plus, la copie reste loin des 255 unités
/// admises pour un nom de fichier, et rien n'est tronqué.
const MAX_COPY_NUMBER: u32 = 9_999;

/// Nom de la copie numéro `k` : le numéro va avant la dernière extension, qui est gardée
/// (`partage.txt` → `partage (1).txt`, `archive.tar.gz` → `archive.tar (1).gz`). Sans extension
/// (aucun point, seul point en tête comme `.profile`, rien après le point, ou espace après le
/// point comme `1. Introduction`), le numéro va à la fin.
fn numbered_name(name: &str, k: u32) -> String {
    let (stem, ext) = match name.rfind('.') {
        Some(dot)
            if dot > 0 && dot + 1 < name.len() && !name[dot..].contains(char::is_whitespace) =>
        {
            name.split_at(dot)
        }
        _ => (name, ""),
    };
    format!("{stem} ({k}){ext}")
}

/// Crée dans `out` le premier nom libre parmi `name`, puis ses copies numérotées 1 à `max`. La
/// création est exclusive (`File::create_new`) : un nom pris, même entre deux essais par une autre
/// réception, est passé et jamais ouvert ni écrasé. Sous Windows, un dossier à ce nom répond « Accès
/// refusé » et non « existe déjà » : tout refus sur un nom occupé fait passer au suivant.
fn create_free(out: &Path, name: &str, max: u32) -> Result<(PathBuf, File), String> {
    for k in 0..=max {
        let dst = out.join(match k {
            0 => name.to_string(),
            k => numbered_name(name, k),
        });
        match File::create_new(&dst) {
            Ok(f) => return Ok((dst, f)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists || dst.symlink_metadata().is_ok() => {}
            Err(e) => return Err(format!("création de {} : {e}", dst.display())),
        }
    }
    Err(format!(
        "{} : « {name} » et ses copies numérotées jusqu'à {max} existent déjà ; ranger ce dossier",
        out.display()
    ))
}

/// Recopie tout `src` dans `dst`, fermé au retour. Le dernier bloc est écrit ici, pas à la
/// destruction du tampon, qui tairait son échec (disque plein).
fn copy_into(src: &mut impl Read, dst: impl Write) -> std::io::Result<()> {
    let mut w = BufWriter::with_capacity(1 << 20, dst);
    std::io::copy(src, &mut w)?;
    w.flush()
}

/// Écrit `src` dans `out` sous le premier nom libre ([`create_free`]) et rend le chemin. Une copie
/// interrompue (disque plein) est retirée : ce fichier vient d'être créé ici, c'est le nôtre.
fn copy_to_free(src: &mut impl Read, out: &Path, name: &str) -> Result<PathBuf, String> {
    let (dst, file) = create_free(out, name, MAX_COPY_NUMBER)?;
    copy_into(src, file).map_err(|e| {
        let _ = std::fs::remove_file(&dst);
        format!("copie vers {} : {e}", dst.display())
    })?;
    Ok(dst)
}

/// Copie le fichier publié dans `out` sans jamais écraser ([`copy_to_free`]) ; rend le chemin et
/// son SHA-256 relu.
fn deliver(src: &Path, out: &Path, name: &str) -> Result<(PathBuf, String), String> {
    deliver_with(src, out, name, |_| ())
}

/// [`deliver`] ; `between` reçoit le chemin de la copie entre son écriture et sa relecture
/// (essais : copie abîmée à ce moment).
fn deliver_with(
    src: &Path,
    out: &Path,
    name: &str,
    between: impl FnOnce(&Path),
) -> Result<(PathBuf, String), String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{} : {e}", out.display()))?;
    let mut from = File::open(src).map_err(|e| format!("{} : {e}", src.display()))?;
    let dst = copy_to_free(&mut from, out, name)?;
    between(&dst);
    let sha = sha256_file(&dst).map_err(|e| format!("relecture de {} : {e}", dst.display()))?;
    Ok((dst, sha))
}

/// Réception complète sur la console ; rend le code de sortie.
pub fn run(a: &Args, src: &mut dyn FrameSource, stop: &AtomicBool) -> Result<u8, String> {
    run_with(a, src, stop, &Console, std::env::args().skip(1).collect()).map(|o| o.code)
}

/// Réception complète : messages vers `report`, issue détaillée. `command_line` est recopiée
/// dans le bilan (`ligne_de_commande`). `stop` : arrêt demandé de l'extérieur (Ctrl+C, bouton
/// d'arrêt) ; la réception le lève aussi à la reconstruction du fichier et à la durée maximale.
pub fn run_with(
    a: &Args,
    src: &mut dyn FrameSource,
    stop: &AtomicBool,
    report: &dyn Report,
    command_line: Vec<String>,
) -> Result<RunOutcome, String> {
    let config = merged_config(a.config.as_deref())?;
    let _lock = lock_store(&a.store)?;
    let before = list_sessions(&a.store).map_err(|e| e.to_string())?;
    for s in &before {
        report.out(&format!(
            "magasin : session {} « {} » {} / {} octets prouvés{} : reprise si son manifeste \
             réapparaît",
            &s.manifest_id[..16.min(s.manifest_id.len())],
            s.safe_name,
            s.verified_bytes,
            s.file_size,
            if s.finalized {
                " (déjà publiée)"
            } else {
                ""
            }
        ));
    }
    let session = FastSession::create(&a.store, &config).map_err(|e| e.to_string())?;
    if let Some(t) = &a.trace {
        session.start_trace(t).map_err(|e| e.to_string())?;
    }
    let desc = src.desc().clone();
    let (w, h) = (desc.width, desc.height);
    let rec_meta = serde_json::json!({
        "format": "vqlab-capture-1",
        "device": desc.device,
        "camera_id": desc.camera_id,
        "width": w,
        "height": h,
        "chroma": false,
        "fps_target": desc.fps_nominal,
        "exposure_ns_requested": match a.capture.exposure {
            crate::args::Ctl::Manual(v) if desc.kind == "webcam" =>
                serde_json::json!((2f64.powi(v) * 1e9).round() as i64),
            _ => serde_json::Value::Null,
        },
        "iso_requested": null,
        "focus_mode": a.capture.focus.label(),
        "notes": format!("vq-webcam-rx {} ; source {} ; natif {} ; sortie {} ; conversion {}",
                         env!("CARGO_PKG_VERSION"), desc.kind, desc.native_subtype,
                         desc.output_subtype, desc.conversion),
        "source_subtype": desc.native_subtype,
        "output_subtype": desc.output_subtype,
        "timestamp_source": "horodatage retenu (passé à la session) ou null ; brut dans \
                             frames_webcam.jsonl",
        "capture_api": desc.capture_api,
    });
    let mut disk = DiskWriter::start(
        a.record.as_deref().map(|d| (d, w, h)),
        a.journal.as_deref(),
        rec_meta,
    )?;
    report.started(&desc, &config);
    report.out(&format!(
        "source : {} « {} » {}x{} ; natif {} ; sortie {} ; conversion : {} ; configuration {}",
        desc.kind,
        desc.device,
        w,
        h,
        desc.native_subtype,
        desc.output_subtype,
        desc.conversion,
        config
    ));
    let live = Live::default();
    let complete = AtomicBool::new(false);
    let t0 = Instant::now();
    let mut ts_policy = TsPolicy::default();
    let mut losses = LossCounter::new(desc.fps_nominal.map(|f| (1e9 / f) as i64));
    let mut cadence = IntervalStats::default();
    let mut latencies: Vec<i64> = Vec::new();
    let mut submits = [0u64; 6];
    let mut luma_buf: Vec<u8> = Vec::new();
    let mut lumas = (0f64, 0u64);
    let mut capture_error: Option<String> = None;
    let mut stop_reason = "fin du flux de la source";
    let mut complete_wall_s: Option<f64> = None;

    std::thread::scope(|sc| {
        // Fil de relevé.
        let session_ref = &session;
        let live_ref = &live;
        let complete_ref = &complete;
        let report_ref = report;
        let monitor = sc.spawn(move || {
            let mut prev = Prev::default();
            let mut done_at: Option<f64> = None;
            let mut next = Instant::now() + Duration::from_secs(1);
            loop {
                while Instant::now() < next {
                    if stop.load(Ordering::Acquire) {
                        return done_at;
                    }
                    if let Some(id) = report_ref.take_confirm() {
                        let r = session_ref.confirm(&id).map_err(|e| e.to_string());
                        report_ref.confirmed(&id, r);
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                next += Duration::from_secs(1);
                let t = t0.elapsed().as_secs_f64();
                let Ok(s) = session_ref.snapshot() else {
                    continue;
                };
                let sm = sample(t, &s, live_ref, &mut prev);
                report_ref.progress(&sm);
                if !a.quiet {
                    report_ref.out(&sm.line());
                }
                if let (Some(f), Some(p)) = (a.test_abort_at, s.progress.as_ref()) {
                    if p.fraction >= f && p.verified_bytes < p.file_size {
                        report_ref.err(&format!(
                            "ESSAI : arrêt brutal du processus à {:.1} % prouvés ({} octets)",
                            100.0 * p.fraction,
                            p.verified_bytes
                        ));
                        std::process::abort();
                    }
                }
                if s.final_file.is_some() && done_at.is_none() {
                    done_at = Some(t);
                    complete_ref.store(true, Ordering::Release);
                    report_ref.out(&format!(
                        "fichier reconstruit et publié par la session à {t:.1} s"
                    ));
                    if !a.keep_running {
                        stop.store(true, Ordering::Release);
                        return done_at;
                    }
                }
                if s.finished && !a.keep_running {
                    stop.store(true, Ordering::Release);
                    return done_at;
                }
                if a.seconds.is_some_and(|m| t >= m) {
                    stop.store(true, Ordering::Release);
                    return done_at;
                }
            }
        });

        // Fil de capture (ce fil).
        let _stop_at_end = StopAtEnd(stop);
        let mut rank = 0u64;
        loop {
            if stop.load(Ordering::Acquire) {
                stop_reason = if complete.load(Ordering::Acquire) {
                    "fichier reconstruit"
                } else if a.seconds.is_some_and(|m| t0.elapsed().as_secs_f64() >= m) {
                    "durée maximale (--seconds)"
                } else {
                    "arrêt demandé (Ctrl+C)"
                };
                break;
            }
            let meta = match src.next_frame(&mut luma_buf, stop) {
                Ok(Some(m)) => m,
                Ok(None) => {
                    if stop.load(Ordering::Acquire) {
                        continue;
                    }
                    break;
                }
                Err(e) => {
                    capture_error = Some(e);
                    stop_reason = "erreur de capture";
                    break;
                }
            };
            if luma_buf.len() != (w as usize) * (h as usize) {
                capture_error = Some(format!(
                    "plan de {} octets, {} attendus",
                    luma_buf.len(),
                    w * h
                ));
                stop_reason = "erreur de capture";
                break;
            }
            let ts = ts_policy.retain(meta.source_ts_ns);
            if let Some(t) = ts {
                cadence.add(t);
            }
            for _ in 0..meta.signalled_gaps {
                losses.note_signalled();
            }
            let deduced = losses.on_frame(ts, meta.signalled_gaps);
            let dropped = meta.declared_dropped.unwrap_or(deduced);
            if let Some(l) = meta.host_latency_ns {
                if latencies.len() < 1 << 20 {
                    latencies.push(l);
                }
            }
            let r = session.submit(&FastFrame {
                luma: &luma_buf,
                width: w,
                height: h,
                row_stride: w,
                pixel_stride: 1,
                timestamp_ns: ts,
                frame_number: meta.frame_number,
                dropped_before: Some(dropped),
            });
            let k = match r {
                FastSubmit::Accepted => 0,
                FastSubmit::RefusedQueueFull => 1,
                FastSubmit::Paused | FastSubmit::Closed => 2,
                FastSubmit::SkippedStandby => 3,
                FastSubmit::InvalidArgument | FastSubmit::BufferTooSmall => 4,
                _ => 5,
            };
            submits[k] += 1;
            // Aperçu (écran Recevoir seulement) : après la remise à la session, sans attente.
            if let Some(p) = report.preview() {
                p.offer(&luma_buf, w, h);
            }
            if rank % 4 == 0 {
                let m = luma::mean(&luma_buf, 8);
                lumas.0 += m;
                lumas.1 += 1;
                live.mean_x100.store((m * 100.0) as u64, Ordering::Relaxed);
            }
            live.received.fetch_add(1, Ordering::Relaxed);
            live.lost.fetch_add(dropped, Ordering::Relaxed);
            if k != 0 && k != 3 {
                live.refused.fetch_add(1, Ordering::Relaxed);
            }
            if disk.records() {
                disk.record(
                    &luma_buf,
                    RecordFields {
                        ts_ns: ts,
                        raw_ts_ns: meta.source_ts_ns,
                        sample_time_ns: meta.sample_time_ns,
                        arrival_ns: meta.arrival_ns,
                        dropped_source: dropped,
                        signalled_gaps: meta.signalled_gaps,
                        capture_rank: rank,
                    },
                );
            }
            if a.journal.is_some() {
                disk.journal(
                    serde_json::json!({
                        "rang": rank,
                        "arrivee_ns": meta.arrival_ns,
                        "ts_source_ns": meta.source_ts_ns,
                        "ts_retenu_ns": ts,
                        "temps_echantillon_ns": meta.sample_time_ns,
                        "latence_hote_ns": meta.host_latency_ns,
                        "trous_signales": meta.signalled_gaps,
                        "pertes_avant": dropped,
                        "soumission": format!("{r:?}"),
                    })
                    .to_string(),
                );
            }
            rank += 1;
        }
        stop.store(true, Ordering::Release);
        complete_wall_s = monitor.join().unwrap_or(None);
    });

    let capture_s = t0.elapsed().as_secs_f64();
    report.out(&format!(
        "arrêt : {stop_reason} ; finalisation de la session…"
    ));
    let fin: FastFinal = session.finalize().map_err(|e| e.to_string())?;
    let _ = session.stop_trace();
    let effective_purity = session.config().ruler_purity;
    drop(session);
    let source_end = src.finish();
    let desc = src.desc().clone();
    let (rec_dropped, journal_dropped) = (disk.record_dropped, disk.journal_dropped);
    let disk_rep = disk.finish();

    // Fichier : copie dans --out et SHA-256 relu sur la copie.
    let s = &fin.snapshot;
    let mut delivered = serde_json::Value::Null;
    let mut delivered_file: Option<Delivered> = None;
    let mut code = exit::INCOMPLETE;
    let mut verdict = format!("{} : pas de fichier complet ({})", fin.status, fin.reason);
    if let Some(ff) = fin.final_file.as_ref().or(s.final_file.as_ref()) {
        match deliver(Path::new(&ff.path), &a.out, &ff.safe_name) {
            Ok((p, sha)) => {
                let manifest_ok = sha == ff.manifest_sha256;
                let expected = a.expect_sha256.as_ref().map(|e| *e == sha);
                code = match (manifest_ok, expected) {
                    (true, None | Some(true)) => exit::OK,
                    (true, Some(false)) => exit::MISMATCH,
                    (false, _) => exit::MISMATCH,
                };
                verdict = format!(
                    "FICHIER RECONSTRUIT : {} ({} octets), SHA-256 relu {} ; manifeste : {}{}",
                    p.display(),
                    ff.size,
                    sha,
                    if manifest_ok {
                        "CONFORME"
                    } else {
                        "DIFFÉRENT"
                    },
                    match expected {
                        None => String::new(),
                        Some(true) => " ; attendu : CONFORME".into(),
                        Some(false) => " ; attendu : DIFFÉRENT".into(),
                    }
                );
                delivered = serde_json::json!({
                    "copie": p.display().to_string(),
                    "taille": ff.size,
                    "sha256_relu_copie": sha,
                    "sha256_manifeste": ff.manifest_sha256,
                    "sha256_relu_session": ff.sha256_reread,
                    "sha256_attendu": a.expect_sha256,
                    "conforme_manifeste": manifest_ok,
                    "conforme_attendu": expected,
                });
                delivered_file = Some(Delivered {
                    path: p.clone(),
                    safe_name: ff.safe_name.clone(),
                    size: ff.size,
                    sha256: sha.clone(),
                    manifest_sha256: ff.manifest_sha256.clone(),
                    manifest_ok,
                    expected_ok: expected,
                });
            }
            Err(e) => {
                code = exit::ERROR;
                verdict = format!("fichier publié par la session mais non livré : {e}");
            }
        }
    }
    if capture_error.is_some() && code == exit::INCOMPLETE {
        code = exit::ERROR;
    }
    let time_to_file_s = match (s.time.complete_ms, s.time.first_frame_ms) {
        (Some(c), Some(f)) => Some(c.saturating_sub(f) as f64 / 1e3),
        _ => None,
    };
    let lum_mean = (lumas.1 > 0).then(|| lumas.0 / lumas.1 as f64);
    let bilan = serde_json::json!({
        "format": "vq-webcam-rx-bilan-1",
        "outil": format!("vq-webcam-rx {}", env!("CARGO_PKG_VERSION")),
        "nature": if desc.kind == "webcam" {
            "RÉCEPTION TEMPS RÉEL par webcam (session rapide native de la façade vorqalux-rx)"
        } else {
            "REJEU d'un jeu enregistré par la source simulée, même chemin que la webcam \
             (jeu de fast-synth : SIMULATION) ; pas une capture"
        },
        "ligne_de_commande": command_line,
        "source": {
            "type": desc.kind,
            "appareil": desc.device,
            "identifiant": desc.camera_id,
            "largeur": desc.width,
            "hauteur": desc.height,
            "cadence_nominale_i_s": desc.fps_nominal,
            "sous_type_natif": desc.native_subtype,
            "sous_type_livre": desc.output_subtype,
            "conversion_systeme": desc.conversion,
            "origine_horodatage": desc.timestamp_origin,
            "details": desc.extra,
            "fin": source_end,
        },
        "capture": {
            "duree_s": capture_s,
            "images_recues": live.received.load(Ordering::Relaxed),
            "cadence": cadence.json(),
            "horodatages": ts_policy.json(),
            "pertes": losses.json(),
            "pertes_passees_a_la_session": live.lost.load(Ordering::Relaxed),
            "latence_hote_arrivee_moins_pilote": quantiles_ms(&mut latencies),
            "luminance_moyenne": lum_mean,
            "soumissions": {
                "acceptees": submits[0], "refusees_file_pleine": submits[1],
                "refusees_arret_ou_pause": submits[2], "ignorees_veille": submits[3],
                "refusees_invalides": submits[4], "autres": submits[5],
            },
            "erreur": capture_error,
            "arret": stop_reason,
        },
        "configuration_demandee": serde_json::from_str::<serde_json::Value>(&config)
            .unwrap_or_default(),
        "configuration_effective": s.config,
        "ruler_purity_effective": effective_purity,
        "verdict": verdict,
        "temps_jusqu_au_fichier_s": time_to_file_s,
        "temps_jusqu_au_fichier_s_releve_outil": complete_wall_s,
        "debit_utile_moyen_kio_s": s.throughput.verified_bytes_per_s_avg.map(|v| v / 1024.0),
        "debit_utile_kio_s_horloge_source": s.throughput.useful_kio_s_sensor,
        "secondes_utiles_horloge_source": s.throughput.seconds_useful_to_complete,
        "octets_deja_prouves_a_la_reprise": s.throughput.resumed_verified_bytes,
        "fichier": delivered,
        "ecritures": match &disk_rep {
            Ok(r) => serde_json::json!({
                "images_enregistrees": r.recorded,
                "images_non_enregistrees_file_pleine": rec_dropped,
                "lignes_de_journal_perdues_file_pleine": journal_dropped,
                "jeu": r.record_dir.as_ref().map(|d| d.display().to_string()),
                "lignes_de_journal": r.journal_lines,
            }),
            Err(e) => serde_json::json!({"erreur": e}),
        },
        "session_finale": fin,
    });
    let bilan_path = a
        .bilan
        .clone()
        .unwrap_or_else(|| a.out.join("bilan-vq-webcam-rx.json"));
    if let Some(d) = bilan_path.parent().filter(|d| !d.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(d);
    }
    let txt = serde_json::to_string_pretty(&bilan).map_err(|e| e.to_string())?;
    std::fs::write(&bilan_path, txt).map_err(|e| format!("{} : {e}", bilan_path.display()))?;

    // Résumé lisible.
    let c = &s.pipeline.counters;
    report.out(&format!("== vq-webcam-rx : {verdict}"));
    report.out(&format!(
        "source : {} « {} » {}x{} ; natif {} ; livré {} ; conversion : {} ; horodatage : {}",
        desc.kind,
        desc.device,
        desc.width,
        desc.height,
        desc.native_subtype,
        desc.output_subtype,
        desc.conversion,
        desc.timestamp_origin
    ));
    report.out(&format!(
        "capture : {} images en {:.1} s ; cadence mesurée {} i/s (nominale {}) ; perdues {} \
         (déduites {}, trous signalés {}) ; horodatages absents {}, reculs {}, égalités {}",
        live.received.load(Ordering::Relaxed),
        capture_s,
        cadence.fps().map_or("-".into(), |f| format!("{f:.2}")),
        desc.fps_nominal.map_or("-".into(), |f| format!("{f:.2}")),
        live.lost.load(Ordering::Relaxed),
        losses.deduced,
        losses.signalled,
        ts_policy.absent,
        ts_policy.backwards,
        ts_policy.equal
    ));
    report.out(&format!(
        "session : soumises {} (acceptées {}, file pleine {}) ; états {} décodés ; blocs {} / {} ; \
         temps réel {} ; ruler_purity {:.2}",
        s.frames.submitted,
        submits[0],
        submits[1],
        s.states.decoded,
        s.blocks.decoded,
        s.blocks.shown,
        if s.pipeline.realtime_held {
            "TENU"
        } else {
            "NON TENU"
        },
        effective_purity
    ));
    report.out(&format!(
        "pipeline : {} traitées, {} retirées, états {} clos, {} non décodables, jamais vus {}",
        c.frames_processed,
        c.evicted_predicted_covered,
        c.states_closed,
        c.states_undecodable,
        c.states_never_seen
    ));
    report.out(&format!(
        "fichier : temps jusqu'au fichier {} ; débit utile moyen {} Kio/s (horloge de la \
         source {} Kio/s) ; déjà prouvés à la reprise {} octets",
        time_to_file_s.map_or("-".into(), |v| format!("{v:.1} s")),
        s.throughput
            .verified_bytes_per_s_avg
            .map_or("-".into(), kio),
        s.throughput
            .useful_kio_s_sensor
            .map_or("-".into(), |v| format!("{v:.1}")),
        s.throughput.resumed_verified_bytes.unwrap_or(0)
    ));
    if let Some(fp) = &s.fingerprint {
        report.out(&format!(
            "empreintes : {} états, {} / {} blocs ; empreinte_decodage {} ; empreinte_blocs {} ; \
             empreinte_etats {}",
            fp.states,
            fp.blocks_decoded,
            fp.blocks_shown,
            fp.decode_sha256,
            fp.blocks_sha256,
            fp.states_sha256
        ));
    }
    report.out(&format!("bilan : {}", bilan_path.display()));
    if let Some(e) = &capture_error {
        report.err(&format!("erreur de capture : {e}"));
    }
    Ok(RunOutcome {
        code,
        verdict,
        stop_reason: stop_reason.to_string(),
        file: delivered_file,
        bilan: bilan_path,
        capture_error,
        time_to_file_s,
        ruler_purity: effective_purity,
        images: live.received.load(Ordering::Relaxed),
        lost: live.lost.load(Ordering::Relaxed),
        fps_measured: cadence.fps(),
        status: fin.status.clone(),
    })
}

/// `--probe` : capture pendant `seconds` sans session ni écriture d'image ; statistiques
/// seulement (mode, cadence mesurée, horodatages, trous, luminance moyenne).
pub fn probe(src: &mut dyn FrameSource, seconds: f64, stop: &AtomicBool) -> Result<u8, String> {
    let desc = src.desc().clone();
    say!(
        "essai de capture {seconds:.0} s : {} « {} » {}x{} ; natif {} ; livré {} ; conversion : \
         {} (aucune image enregistrée ni affichée)",
        desc.kind,
        desc.device,
        desc.width,
        desc.height,
        desc.native_subtype,
        desc.output_subtype,
        desc.conversion
    );
    let mut ts_policy = TsPolicy::default();
    let mut losses = LossCounter::new(desc.fps_nominal.map(|f| (1e9 / f) as i64));
    let mut cadence = IntervalStats::default();
    let mut arrivals = IntervalStats::default();
    let mut latencies = Vec::new();
    let (mut n, mut lum, mut lum_min, mut lum_max) = (0u64, 0f64, f64::MAX, 0f64);
    let mut buf = Vec::new();
    let t0 = Instant::now();
    let mut first: Option<Instant> = None;
    // La durée compte à partir de la première image : le démarrage d'une caméra peut prendre
    // plusieurs secondes.
    while first.is_none_or(|f| f.elapsed().as_secs_f64() < seconds) && !stop.load(Ordering::Acquire)
    {
        let Some(m) = src.next_frame(&mut buf, stop)? else {
            break;
        };
        first.get_or_insert_with(Instant::now);
        let ts = ts_policy.retain(m.source_ts_ns);
        if let Some(t) = ts {
            cadence.add(t);
        }
        arrivals.add(m.arrival_ns);
        for _ in 0..m.signalled_gaps {
            losses.note_signalled();
        }
        losses.on_frame(ts, m.signalled_gaps);
        if let Some(l) = m.host_latency_ns {
            latencies.push(l);
        }
        let y = luma::mean(&buf, 8);
        lum += y;
        lum_min = lum_min.min(y);
        lum_max = lum_max.max(y);
        n += 1;
    }
    // Le plan n'est gardé nulle part : le tampon est effacé avant la fin.
    buf.iter_mut().for_each(|b| *b = 0);
    let end = src.finish();
    let j = serde_json::json!({
        "source": {"type": desc.kind, "appareil": desc.device, "largeur": desc.width,
                   "hauteur": desc.height, "cadence_nominale_i_s": desc.fps_nominal,
                   "sous_type_natif": desc.native_subtype, "sous_type_livre": desc.output_subtype,
                   "conversion_systeme": desc.conversion, "details": desc.extra},
        "fin": end,
        "images": n,
        "premiere_image_apres_ms": first.map(|f| f.duration_since(t0).as_secs_f64() * 1e3),
        "cadence_horloge_source": cadence.json(),
        "cadence_horloge_arrivee": arrivals.json(),
        "horodatages": ts_policy.json(),
        "pertes": losses.json(),
        "latence_hote_arrivee_moins_pilote": quantiles_ms(&mut latencies),
        "luminance_moyenne": (n > 0).then(|| lum / n as f64),
        "luminance_moyenne_min": (n > 0).then_some(lum_min),
        "luminance_moyenne_max": (n > 0).then_some(lum_max),
    });
    say!(
        "{}",
        serde_json::to_string_pretty(&j).map_err(|e| e.to_string())?
    );
    Ok(if n > 0 { exit::OK } else { exit::ERROR })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_config_overrides_the_base_and_bad_json_is_refused() {
        let c = merged_config(Some(r#"{"ruler_purity":0.70,"fingerprint":false}"#)).unwrap();
        let v: serde_json::Value = serde_json::from_str(&c).unwrap();
        assert_eq!(v["accept"], "first");
        assert_eq!(v["fingerprint"], false);
        assert_eq!(v["ruler_purity"], 0.70);
        assert_eq!(
            merged_config(None).unwrap(),
            merged_config(Some(" ")).unwrap()
        );
        assert!(merged_config(Some("[1]")).is_err());
        assert!(merged_config(Some("{")).is_err());
    }

    /// Magasin tenu (Windows et Linux) : une seconde ouverture est refusée, puis admise une fois la
    /// première rendue.
    #[test]
    fn a_store_is_held_by_one_reception_at_a_time() {
        let d = crate::sim::tests::tmp("verrou");
        let first = lock_store(&d).unwrap();
        let held = cfg!(any(
            windows,
            all(target_os = "linux", target_pointer_width = "64")
        ));
        assert_eq!(first.is_some(), held);
        if held {
            let e = lock_store(&d).unwrap_err();
            assert!(e.contains("magasin déjà ouvert"), "{e}");
        }
        drop(first);
        lock_store(&d).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// La capture panique pendant une réception que rien d'autre n'arrête : la panique ressort de
    /// `run_with` et la source est détruite. Dans un fil à part : un retour du défaut (réception qui
    /// attend un arrêt que personne ne demande) échoue au délai au lieu de bloquer le banc.
    #[test]
    fn a_panic_of_the_capture_ends_the_reception_and_drops_the_source() {
        use crate::source::{FrameMeta, SourceDesc};
        struct Silent;
        impl Report for Silent {
            fn out(&self, _: &str) {}
            fn err(&self, _: &str) {}
        }
        struct Panics(crate::sim::SimSource, std::sync::mpsc::Sender<&'static str>);
        impl FrameSource for Panics {
            fn desc(&self) -> &SourceDesc {
                self.0.desc()
            }
            fn next_frame(
                &mut self,
                _: &mut Vec<u8>,
                _: &AtomicBool,
            ) -> Result<Option<FrameMeta>, String> {
                panic!("panique simulée de la capture");
            }
        }
        impl Drop for Panics {
            fn drop(&mut self) {
                let _ = self.1.send("source détruite");
            }
        }
        let d = crate::sim::tests::tmp("panique");
        crate::sim::tests::write_set(&d.join("jeu"), 64, 48, 1, &[]);
        let sim = crate::sim::SimSource::open(&d.join("jeu"), None).unwrap();
        let a = Args {
            store: d.join("magasin"),
            out: d.join("recus"),
            ..Args::default()
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let t = std::thread::spawn(move || {
            let mut src = Panics(sim, tx);
            let stop = AtomicBool::new(false);
            run_with(&a, &mut src, &stop, &Silent, Vec::new()).map(|o| o.code)
        });
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(30)),
            Ok("source détruite")
        );
        assert!(t.join().is_err(), "la panique n'est pas cachée");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn durations_print_readably() {
        assert_eq!(fmt_s(42.4), "42 s");
        assert_eq!(fmt_s(125.0), "2 min 05 s");
    }

    /// Dossier d'essai neuf : `src` (fichier publié) à la racine, `recus` pour les copies.
    fn delivery(name: &str, data: &[u8]) -> (PathBuf, PathBuf, PathBuf) {
        let d = crate::sim::tests::tmp(name);
        std::fs::create_dir_all(&d).unwrap();
        let (src, out) = (d.join("publie.bin"), d.join("recus"));
        std::fs::write(&src, data).unwrap();
        (d, src, out)
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn the_copy_number_goes_before_the_last_extension() {
        for (name, first, second) in [
            ("partage.txt", "partage (1).txt", "partage (2).txt"),
            ("archive.tar.gz", "archive.tar (1).gz", "archive.tar (2).gz"),
            ("LISEZMOI", "LISEZMOI (1)", "LISEZMOI (2)"),
            (".profile", ".profile (1)", ".profile (2)"),
            // Nom déjà numéroté chez l'émetteur : un nom comme un autre.
            (
                "partage (1).txt",
                "partage (1) (1).txt",
                "partage (1) (2).txt",
            ),
            // Un point suivi d'un texte avec espace n'est pas une extension (règle de Windows).
            (
                "1. Introduction",
                "1. Introduction (1)",
                "1. Introduction (2)",
            ),
            (
                "1.\u{A0}Introduction",
                "1.\u{A0}Introduction (1)",
                "1.\u{A0}Introduction (2)",
            ),
            // Sans espace, ce qui suit le dernier point est une extension, même ici.
            ("rapport v1.2", "rapport v1 (1).2", "rapport v1 (2).2"),
            ("été 1.5.é", "été 1.5 (1).é", "été 1.5 (2).é"),
            ("_CON.txt", "_CON (1).txt", "_CON (2).txt"),
            // Jamais rendu par l'assainissement ; le résultat ne finit pas par un point.
            ("fin.", "fin. (1)", "fin. (2)"),
        ] {
            assert_eq!(numbered_name(name, 1), first);
            assert_eq!(numbered_name(name, 2), second);
        }
    }

    /// Tout nom assaini reste valide une fois numéroté : l'assainissement n'y change rien (ni nom
    /// réservé, ni point ou espace final, ni caractère interdit), et le plus long nom possible
    /// reste loin des 255 unités d'un nom de fichier.
    #[test]
    fn a_numbered_name_is_still_a_valid_file_name() {
        use vorqalux_rx::sanitize_name;
        for raw in [
            "partage.txt",
            "CON",
            "con.txt",
            "nul .tar.gz",
            "COM1.",
            " espace .txt ",
            "a . b",
            "...",
            ".profile",
            "..\\dossier\\x.txt",
            "a<b>c?.t*t",
            "1. Introduction.",
        ] {
            let name = sanitize_name(raw);
            for k in [1, 10, MAX_COPY_NUMBER] {
                let n = numbered_name(&name, k);
                assert_eq!(sanitize_name(&n), n, "{raw:?} numéro {k}");
            }
        }
        for raw in [
            format!("{}.txt", "x".repeat(400)),
            "x".repeat(400),
            format!("{}.txt", "é".repeat(400)),
        ] {
            let n = numbered_name(&sanitize_name(&raw), MAX_COPY_NUMBER);
            assert!(n.len() <= 135, "{} octets", n.len());
            assert!(n.ends_with(if raw.ends_with(".txt") {
                " (9999).txt"
            } else {
                " (9999)"
            }));
        }
    }

    #[test]
    fn repeated_deliveries_are_numbered_and_never_overwrite() {
        let (d, src, out) = delivery("livraisons", b"un");
        let deliver_as = |data: &[u8], name: &str| {
            std::fs::write(&src, data).unwrap();
            let (p, sha) = deliver(&src, &out, name).unwrap();
            assert_eq!(std::fs::read(&p).unwrap(), data);
            assert_eq!(sha, sha256_file(&src).unwrap());
            p.file_name().unwrap().to_str().unwrap().to_string()
        };
        assert_eq!(deliver_as(b"un", "partage.txt"), "partage.txt");
        assert_eq!(deliver_as(b"deux", "partage.txt"), "partage (1).txt");
        assert_eq!(deliver_as(b"trois", "partage.txt"), "partage (2).txt");
        // `partage (1).txt` reçu de l'extérieur : pris lui aussi.
        assert_eq!(
            deliver_as(b"quatre", "partage (1).txt"),
            "partage (1) (1).txt"
        );
        for name in ["archive.tar.gz", "LISEZMOI"] {
            assert_eq!(deliver_as(b"a", name), name);
        }
        assert_eq!(deliver_as(b"b", "archive.tar.gz"), "archive.tar (1).gz");
        assert_eq!(deliver_as(b"c", "LISEZMOI"), "LISEZMOI (1)");
        // Nom le plus long que rend l'assainissement (128 octets).
        let long = vorqalux_rx::sanitize_name(&format!("{}.txt", "x".repeat(400)));
        assert_eq!(deliver_as(b"d", &long), long);
        assert_eq!(deliver_as(b"e", &long), numbered_name(&long, 1));
        for (name, data) in [
            ("partage.txt", &b"un"[..]),
            ("partage (1).txt", b"deux"),
            ("partage (2).txt", b"trois"),
            ("partage (1) (1).txt", b"quatre"),
        ] {
            assert_eq!(std::fs::read(out.join(name)).unwrap(), data, "{name}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Fichiers de l'utilisateur (vide, déjà numéroté, en lecture seule) et dossier au nom pris :
    /// gardés à l'octet, la copie prend le premier nom libre.
    #[test]
    fn files_already_there_are_kept_and_skipped() {
        let (d, src, out) = delivery("existants", b"nouveau");
        std::fs::create_dir_all(out.join("partage (2).txt")).unwrap();
        std::fs::write(out.join("partage.txt"), b"").unwrap();
        std::fs::write(out.join("partage (1).txt"), b"ancien").unwrap();
        let locked = out.join("partage (3).txt");
        std::fs::write(&locked, b"lecture seule").unwrap();
        let writable = std::fs::metadata(&locked).unwrap().permissions();
        let mut read_only = writable.clone();
        read_only.set_readonly(true);
        std::fs::set_permissions(&locked, read_only).unwrap();
        let (p, _) = deliver(&src, &out, "partage.txt").unwrap();
        assert_eq!(p, out.join("partage (4).txt"));
        assert_eq!(std::fs::read(&p).unwrap(), b"nouveau");
        assert_eq!(std::fs::read(out.join("partage.txt")).unwrap(), b"");
        assert_eq!(
            std::fs::read(out.join("partage (1).txt")).unwrap(),
            b"ancien"
        );
        assert!(out.join("partage (2).txt").is_dir());
        assert_eq!(std::fs::read(&locked).unwrap(), b"lecture seule");
        std::fs::set_permissions(&locked, writable).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Livraisons simultanées dans le même dossier (deux récepteurs, magasins différents) :
    /// chacune a son fichier, entier.
    #[test]
    fn simultaneous_deliveries_never_share_a_name() {
        const THREADS: usize = 8;
        const ROUNDS: usize = 25;
        let (d, _, out) = delivery("course", b"");
        let start = std::sync::Barrier::new(THREADS);
        let paths: Vec<PathBuf> = std::thread::scope(|s| {
            let threads: Vec<_> = (0..THREADS)
                .map(|t| {
                    let (d, out, start) = (&d, &out, &start);
                    s.spawn(move || {
                        let mut got = Vec::new();
                        for r in 0..ROUNDS {
                            let src = d.join(format!("source-{t}-{r}"));
                            let data = format!("fil {t} tour {r}").repeat(200);
                            std::fs::write(&src, &data).unwrap();
                            start.wait();
                            // Pas de panique avant la fin des tours : la barrière attendrait.
                            got.push((deliver(&src, out, &format!("tour{r}.txt")), data));
                        }
                        got
                    })
                })
                .collect();
            threads
                .into_iter()
                .flat_map(|t| t.join().unwrap())
                .map(|(res, data)| {
                    let (p, _) = res.unwrap();
                    assert_eq!(std::fs::read_to_string(&p).unwrap(), data, "{p:?}");
                    p
                })
                .collect()
        });
        let mut unique = paths.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), THREADS * ROUNDS);
        assert_eq!(names(&out).len(), THREADS * ROUNDS);
        assert!(out.join("tour0 (7).txt").exists() && !out.join("tour0 (8).txt").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Une livraison va jusqu'au numéro 9 999, puis échoue sans rien écrire : 10 000 vrais
    /// fichiers vides.
    #[test]
    fn a_delivery_uses_every_number_up_to_the_bound() {
        let (d, src, out) = delivery("borne-reelle", b"x");
        std::fs::create_dir_all(&out).unwrap();
        File::create_new(out.join("a.txt")).unwrap();
        for k in 1..MAX_COPY_NUMBER {
            File::create_new(out.join(numbered_name("a.txt", k))).unwrap();
        }
        let (p, _) = deliver(&src, &out, "a.txt").unwrap();
        assert_eq!(p, out.join("a (9999).txt"));
        assert_eq!(std::fs::read(&p).unwrap(), b"x");
        let e = deliver(&src, &out, "a.txt").unwrap_err();
        assert!(e.contains("jusqu'à 9999"), "{e}");
        assert_eq!(names(&out).len(), 10_000);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Le SHA-256 rendu est celui des octets de la COPIE relus sur le disque, pas celui de la
    /// source : une copie abîmée après son écriture se voit.
    #[test]
    fn the_digest_is_read_back_from_the_copy() {
        let (d, src, out) = delivery("relecture", b"original");
        let (p, sha) = deliver_with(&src, &out, "a.bin", |copy| {
            std::fs::write(copy, b"abimee").unwrap();
        })
        .unwrap();
        assert_eq!(sha, sha256_file(&p).unwrap());
        assert_ne!(sha, sha256_file(&src).unwrap());
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Disque plein sur le dernier bloc, encore dans le tampon à la fin de la lecture : l'échec
    /// est rendu.
    #[test]
    fn a_failure_on_the_last_block_is_reported() {
        struct Full;
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("disque plein simulé"))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let e = copy_into(&mut &b"quelques octets"[..], Full).unwrap_err();
        assert_eq!(e.to_string(), "disque plein simulé");
    }

    #[test]
    fn numbering_stops_at_its_bound_and_failures_leave_nothing_behind() {
        let (d, src, out) = delivery("borne", b"x");
        for _ in 0..2 {
            deliver(&src, &out, "a.txt").unwrap();
        }
        // Le dernier numéro admis sert.
        let (p, _) = create_free(&out, "a.txt", 2).unwrap();
        assert_eq!(p, out.join("a (2).txt"));
        let before = names(&out);
        assert_eq!(before, ["a (1).txt", "a (2).txt", "a.txt"]);
        let e = create_free(&out, "a.txt", 2).unwrap_err();
        assert!(e.contains("« a.txt »") && e.contains("jusqu'à 2"), "{e}");
        assert_eq!(names(&out), before);
        // Source illisible : aucun fichier vide créé.
        assert!(deliver(&d.join("absent"), &out, "b.txt").is_err());
        assert_eq!(names(&out), before);
        // Lecture qui échoue en cours de copie : la copie tronquée est retirée, elle seule.
        struct Failing(bool);
        impl Read for Failing {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                if std::mem::replace(&mut self.0, true) {
                    return Err(std::io::Error::other("panne simulée"));
                }
                buf[..4].copy_from_slice(b"tron");
                Ok(4)
            }
        }
        let e = copy_to_free(&mut Failing(false), &out, "a.txt").unwrap_err();
        assert!(
            e.contains("a (3).txt") && e.contains("panne simulée"),
            "{e}"
        );
        assert_eq!(names(&out), before);
        // Une autre erreur que « existe déjà » n'est pas prise pour un nom occupé.
        let e = create_free(&d.join("dossier absent"), "a.txt", 2).unwrap_err();
        assert!(e.starts_with("création de "), "{e}");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
