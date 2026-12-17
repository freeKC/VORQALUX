//! `fast-logical` : SIMULATION LOGIQUE du transport du profil rapide FF1 (ADR 0012 D5, lot L4),
//! sans rendu optique : fichier → `vq-sched::Ff1StateProducer` (`FastCarousel`) → pertes de blocs
//! ou d'états (indépendantes, ou motif réel rejoué) → `vq-rx::ff1::Ff1Ingest` → `vq-rx` →
//! fichier final (SHA-256 comparé).
//!
//! Deux récepteurs :
//! - `vq-rx` (défaut) : les charges de blocs produites par l'émetteur sont remises telles quelles
//!   au consommateur d'états du produit (aucun LDPC, aucun rendu : un bloc « reçu » est un bloc
//!   dont le décodeur aurait rendu la charge) ; magasin de symboles sur disque, RaptorQ,
//!   Merkle, SHA-256 réels ;
//! - `count` : MODÈLE DE COMPTAGE, sans fichier ni RaptorQ : un chunk est réputé décodé dès
//!   qu'il a reçu `K + h` symboles distincts (`--count-overhead h`, 2 par défaut : hypothèse de
//!   la règle D5). Sert aux balayages (ε, motifs) à grand nombre de tirages ; ses conclusions sont
//!   recoupées par le récepteur `vq-rx`.
//!
//! Rien de ce que cette commande imprime n'est une mesure optique ou physique : c'est une
//! SIMULATION (pertes tirées) ou un REJEU de motif de pertes (motif mesuré en rejeu coset,
//! répété cycliquement). Les durées murales viennent d'une machine partagée.
//!
//! Sessions à types mêlés (ADR 0012, révision FF1-H § 5, lot A5) : `--program` (même grammaire
//! que `vorqalux send --program`, validé sur l'écran simulé) ; `--rx-types` émule un
//! récepteur qui ne décode que ces types (`robust`, `exclude-densest` ou une liste : les blocs
//! des autres types ne lui parviennent pas) ; `--type-block-loss` ajoute des pertes de blocs
//! propres à un type ; `--rx-gap-states` interrompt le récepteur à chaque redémarrage
//! (`--rx-restart-at`) pendant N états émis, puis le rouvre sur le même magasin ;
//! `--tx-relaunch-after` relance l'émetteur SANS état de reprise, avec un nouveau compteur initial
//! (en session mêlée, le tour de départ en dépend : symboles neufs pour un magasin repris).
//! Le rapport donne, par type, états, blocs, pertes et symboles reçus, et la durée idéale du
//! récepteur limité `C · (K + 2) / (symboles de données par état reçus en moyenne)`.
//!
//! Format d'un motif de pertes (`--loss-pattern`, produit par
//! `research/reports/data/ff1_L4/motifs.py`) : CSV à en-tête `rang,blocs,perdus,liste`, une ligne par
//! état AFFICHÉ dans l'ordre d'affichage ; `blocs` = blocs de l'état (doit égaler celui du
//! format simulé), `perdus` = nombre de blocs perdus, `liste` = rangs des blocs perdus séparés
//! par `;` (vide si aucun, `*` si tous : état jamais vu). L'état `s` de la simulation subit les
//! pertes de la ligne `(s + décalage) mod lignes`.

use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use serde::Serialize;
use vq_fast::ff1::geometry::Capacity;
use vq_fast::ff1::packet::{payload_len, BlockKind, MAX_ESI};
use vq_fast::ff1::types::densest_of;
use vq_fast::ff1::{Ff1CodeSet, Ff1Format, Ff1Header, Ff1Program, Ff1Type};
use vq_rx::ff1::{ff1_limits, Ff1Ingest, Ff1IngestStats};
use vq_rx::Receiver;
use vq_sched::{
    BlockSpec, FastCarousel, FastConfig, FastParams, FastProgram, Ff1StateProducer, PolicyChoice,
    TxConfig, TxSession, TypeShape,
};
use vq_wire::ManifestV1;

use crate::common::{hex, peak_rss, sha256_file, CliError, IoCtx, SplitMix64};
use crate::fasttypes::TypesArg;

/// Récepteur simulé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum RxModel {
    /// Récepteur du produit (`vq-rx`, disque, RaptorQ, Merkle, SHA-256).
    VqRx,
    /// Modèle de comptage (`K + h` symboles distincts par chunk).
    Count,
}

impl RxModel {
    /// Analyse `vq-rx` ou `count`.
    pub fn parse(s: &str) -> Result<RxModel, String> {
        match s {
            "vq-rx" => Ok(RxModel::VqRx),
            "count" => Ok(RxModel::Count),
            o => Err(format!("récepteur « {o} » inconnu (vq-rx, count)")),
        }
    }

    fn name(self) -> &'static str {
        match self {
            RxModel::VqRx => "vq-rx",
            RxModel::Count => "count",
        }
    }
}

/// Paramètres de la simulation.
#[derive(Debug, Clone)]
pub struct FastLogicalOptions {
    /// Fichier d'entrée ; `None` : fichier pseudo-aléatoire de `size` octets (graine
    /// `gen_seed`), écrit dans `work` (récepteur `vq-rx`) ou seulement compté (`count`).
    pub file: Option<PathBuf>,
    pub size: Option<u64>,
    pub gen_seed: u64,
    /// Répertoire de travail (fichier généré, magasin du récepteur), vidé à la fin sauf `keep`.
    pub work: PathBuf,
    pub keep: bool,
    pub receiver: RxModel,
    pub count_overhead: u32,
    /// Format FF1 simulé (écran, module, cellule, code).
    pub format: Ff1Format,
    pub experimental_codes: bool,
    pub epsilon: f64,
    pub window: u32,
    pub rho: f64,
    pub max_tours: Option<u32>,
    /// Taux de blocs perdus indépendants.
    pub block_loss: f64,
    /// Taux d'états entièrement perdus (indépendants).
    pub state_loss: f64,
    pub loss_pattern: Option<PathBuf>,
    pub pattern_offset: u64,
    /// États émis avant l'arrivée du récepteur.
    pub start_state: u64,
    pub seed: u64,
    /// Budget d'états observés (au-delà : INCOMPLETE).
    pub max_states: Option<u64>,
    /// Cadences d'états pour convertir en durée et en débit (états/s).
    pub states_per_s: Vec<f64>,
    /// Redémarrages du récepteur (fermeture propre puis réouverture du magasin) à ces
    /// pourcentages de chunks vérifiés.
    pub rx_restart_at: Vec<f64>,
    /// Redémarrages de l'émetteur (sauvegarde, nouvelle session, reprise, nouveau compteur).
    pub tx_restart_at: Vec<f64>,
    /// Probabilité qu'un bloc reçu soit remis deux fois.
    pub duplicate: f64,
    /// Probabilité d'insérer un bloc hostile après un bloc reçu.
    pub hostile: f64,
    /// Compteur d'état initial ; `None` : tiré de la graine.
    pub initial_counter: Option<u32>,
    /// Ligne ajoutée à ce CSV (en-tête si le fichier est neuf).
    pub csv: Option<PathBuf>,
    /// Une ligne par état observé dans ce CSV (progression).
    pub trace_csv: Option<PathBuf>,
    /// Étiquette libre recopiée dans le CSV.
    pub label: String,
    /// Programme de types (`c2:3x10,c2:0x6`, révision FF1-H) sur l'écran de `format` ; la
    /// cellule et le code de `format` sont alors sans objet.
    pub program: Option<String>,
    /// Récepteur limité à ces types (les blocs des autres types ne lui parviennent pas).
    pub rx_types: TypesArg,
    /// Pertes de blocs indépendantes propres à un type, en plus de `block_loss`.
    pub type_block_loss: Vec<(Ff1Type, f64)>,
    /// États émis pendant lesquels le récepteur reste fermé à chaque redémarrage
    /// (`rx_restart_at`) : interruption, puis reprise sur le même magasin.
    pub rx_gap_states: u64,
    /// Relances de l'émetteur SANS état de reprise (nouveau compteur initial) après ces
    /// nombres d'états observés.
    pub tx_relaunch_after: Vec<u64>,
}

impl FastLogicalOptions {
    pub fn new(work: PathBuf) -> FastLogicalOptions {
        FastLogicalOptions {
            file: None,
            size: None,
            gen_seed: 1,
            work,
            keep: false,
            receiver: RxModel::VqRx,
            count_overhead: 2,
            format: Ff1Format {
                width: 3200,
                height: 2000,
                module: 20,
                cell_px: 2,
                code: 1,
            },
            experimental_codes: false,
            epsilon: 0.10,
            window: 64,
            rho: 0.0,
            max_tours: None,
            block_loss: 0.0,
            state_loss: 0.0,
            loss_pattern: None,
            pattern_offset: 0,
            start_state: 0,
            seed: 1,
            max_states: None,
            states_per_s: vec![14.946, 19.958],
            rx_restart_at: Vec::new(),
            tx_restart_at: Vec::new(),
            duplicate: 0.0,
            hostile: 0.0,
            initial_counter: None,
            csv: None,
            trace_csv: None,
            label: String::new(),
            program: None,
            rx_types: TypesArg::All,
            type_block_loss: Vec::new(),
            rx_gap_states: 0,
            tx_relaunch_after: Vec::new(),
        }
    }
}

/// Valeur de `--type-block-loss` : pertes de blocs propres à des types.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeLosses(pub Vec<(Ff1Type, f64)>);

impl TypeLosses {
    /// Analyse `c2:3=0.05,c2:0=0.01`.
    pub fn parse(s: &str) -> Result<TypeLosses, String> {
        parse_type_losses(s).map(TypeLosses)
    }
}

/// Analyse `--type-block-loss` : `c2:3=0.05,c2:0=0.01`.
pub fn parse_type_losses(s: &str) -> Result<Vec<(Ff1Type, f64)>, String> {
    let mut v: Vec<(Ff1Type, f64)> = Vec::new();
    for part in s.split(',').filter(|p| !p.trim().is_empty()) {
        let (t, p) = part
            .split_once('=')
            .ok_or_else(|| format!("« {part} » : forme c<cellule>:<code>=<taux> attendue"))?;
        let kind = match TypesArg::parse(t)? {
            TypesArg::List(l) if l.len() == 1 => l[0],
            _ => return Err(format!("« {t} » : un type c<cellule>:<code> attendu")),
        };
        let rate = crate::common::parse_probability(p.trim())?;
        if v.iter().any(|(k, _)| *k == kind) || v.len() >= vq_fast::ff1::MAX_TYPES {
            return Err(format!("« {part} » : type répété ou trop de types"));
        }
        v.push((kind, rate));
    }
    Ok(v)
}

/// Types de la simulation : le format unique, ou ceux du programme (ordre de déclaration).
#[derive(Debug, Clone)]
struct TypePlan {
    program: Option<Ff1Program>,
    kinds: Vec<Ff1Type>,
    /// États du type par période (`k_t` ; 1 pour le format unique).
    counts: Vec<u32>,
    caps: Vec<Capacity>,
    /// Le récepteur décode ce type (`--rx-types`).
    received: Vec<bool>,
    /// Pertes de blocs propres au type.
    extra_loss: Vec<f64>,
}

impl TypePlan {
    fn new(o: &FastLogicalOptions, codes: Ff1CodeSet) -> Result<TypePlan, CliError> {
        let f = o.format;
        let (program, kinds, counts, caps) = match &o.program {
            Some(text) => {
                let p = Ff1Program::parse(text, codes)
                    .map_err(|e| CliError::Usage(format!("--program : {e}")))?;
                let caps = p
                    .capacities(f.width, f.height, f.module)
                    .map_err(|e| CliError::Usage(format!("--program : {e}")))?;
                let kinds: Vec<Ff1Type> = p.types().collect();
                let counts = p.entries().iter().map(|e| e.count).collect();
                (Some(p), kinds, counts, caps)
            }
            None => {
                let cap = f
                    .capacity_in(codes)
                    .map_err(|e| CliError::Usage(format!("format FF1 refusé : {e}")))?;
                (None, vec![Ff1Type::of(&f)], vec![1], vec![cap])
            }
        };
        let n = kinds.len();
        let received = match &o.rx_types {
            TypesArg::All => vec![true; n],
            TypesArg::Robust => {
                let r = program.as_ref().map_or(0, Ff1Program::most_robust);
                (0..n).map(|i| i == r).collect()
            }
            TypesArg::ExcludeDensest => {
                let d = (n > 1)
                    .then(|| densest_of(&kinds, (f.width, f.height, f.module), codes))
                    .flatten();
                kinds.iter().map(|k| Some(*k) != d).collect()
            }
            TypesArg::List(l) => {
                if let Some(k) = l.iter().find(|k| !kinds.contains(k)) {
                    return Err(CliError::Usage(format!(
                        "--rx-types : type {k} absent du programme"
                    )));
                }
                kinds.iter().map(|k| l.contains(k)).collect()
            }
        };
        let mut extra_loss = vec![0.0; n];
        for (k, r) in &o.type_block_loss {
            let i = kinds.iter().position(|x| x == k).ok_or_else(|| {
                CliError::Usage(format!("--type-block-loss : type {k} absent du programme"))
            })?;
            extra_loss[i] = *r;
        }
        Ok(TypePlan {
            program,
            kinds,
            counts,
            caps,
            received,
            extra_loss,
        })
    }

    fn mixed(&self) -> bool {
        self.program.as_ref().is_some_and(Ff1Program::is_mixed)
    }

    fn period(&self) -> u32 {
        self.counts.iter().sum::<u32>().max(1)
    }

    /// Programme vu du carrousel (session mêlée seulement).
    fn fast_program(&self) -> Option<FastProgram> {
        let p = self.program.as_ref().filter(|p| p.is_mixed())?;
        Some(FastProgram {
            types: self
                .caps
                .iter()
                .map(|c| TypeShape {
                    m: c.symbols_per_block as u32,
                    blocks_per_state: c.blocks as u32,
                })
                .collect(),
            slots: p.slots().to_vec(),
        })
    }

    /// Symboles de données par état reçus en moyenne par le récepteur (types reçus).
    fn received_symbols_per_state(&self) -> f64 {
        let p = f64::from(self.period());
        (0..self.kinds.len())
            .filter(|&i| self.received[i])
            .map(|i| self.caps[i].data_symbols as f64 * f64::from(self.counts[i]) / p)
            .sum()
    }

    fn blocks_max(&self) -> usize {
        self.caps.iter().map(|c| c.blocks).max().unwrap_or(1)
    }
}

/// Bilan d'un type (révision FF1-H).
#[derive(Debug, Clone, Serialize)]
pub struct LogicalTypeStats {
    /// Type (`c2:3`).
    #[serde(rename = "type")]
    pub label: String,
    pub cell_px: u8,
    pub code: u8,
    /// États par période `k_t`.
    pub count: u32,
    pub m: usize,
    pub blocks_per_state: usize,
    pub data_symbols_per_state: usize,
    /// Décodé par le récepteur émulé (`--rx-types`).
    pub received: bool,
    /// Pertes propres au type (`--type-block-loss`).
    pub extra_block_loss: f64,
    /// États observés (récepteur présent).
    pub states: u64,
    /// Blocs observés.
    pub blocks: u64,
    /// Blocs perdus (tirage).
    pub blocks_lost: u64,
    /// Blocs remis au récepteur.
    pub blocks_delivered: u64,
}

/// Motif de pertes rejoué : blocs perdus de chaque état affiché.
#[derive(Debug, Clone)]
pub struct LossPattern {
    pub name: String,
    pub blocks: usize,
    lost: Vec<Vec<bool>>,
}

impl LossPattern {
    /// Lit un motif (voir la documentation du module).
    pub fn load(path: &Path) -> Result<LossPattern, CliError> {
        let f = File::open(path).ctx(format!("ouverture de {}", path.display()))?;
        let mut lost = Vec::new();
        let mut blocks = None;
        for (i, line) in BufReader::new(f).lines().enumerate() {
            let line = line.ctx("lecture du motif")?;
            let line = line.trim_end_matches('\r');
            if i == 0 {
                if !line.starts_with("rang,blocs,perdus") {
                    return Err(CliError::Usage(
                        "motif : en-tête « rang,blocs,perdus,liste » attendu".into(),
                    ));
                }
                continue;
            }
            if line.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = line.splitn(4, ',').collect();
            let bad = || CliError::Usage(format!("motif : ligne {} illisible", i + 1));
            if f.len() < 3 {
                return Err(bad());
            }
            let b: usize = f[1].trim().parse().map_err(|_| bad())?;
            let n: usize = f[2].trim().parse().map_err(|_| bad())?;
            if b == 0 || b > 65_536 || n > b || blocks.is_some_and(|x| x != b) {
                return Err(bad());
            }
            blocks = Some(b);
            let mut row = vec![false; b];
            let list = f.get(3).map_or("", |s| s.trim());
            if list == "*" {
                row.fill(true);
            } else if !list.is_empty() {
                for t in list.split(';') {
                    let j: usize = t.trim().parse().map_err(|_| bad())?;
                    if j >= b {
                        return Err(bad());
                    }
                    row[j] = true;
                }
            }
            if row.iter().filter(|&&x| x).count() != n {
                return Err(bad());
            }
            lost.push(row);
        }
        let blocks = blocks.ok_or_else(|| CliError::Usage("motif vide".into()))?;
        Ok(LossPattern {
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            blocks,
            lost,
        })
    }

    /// États du motif.
    pub fn len(&self) -> usize {
        self.lost.len()
    }

    /// Vrai si le motif est vide.
    pub fn is_empty(&self) -> bool {
        self.lost.is_empty()
    }

    fn lost(&self, rank: u64, block: usize) -> bool {
        let row = &self.lost[(rank % self.lost.len() as u64) as usize];
        row.get(block).copied().unwrap_or(false)
    }

    /// Taux de blocs perdus du motif.
    pub fn loss_rate(&self) -> f64 {
        let lost: usize = self
            .lost
            .iter()
            .map(|r| r.iter().filter(|&&x| x).count())
            .sum();
        lost as f64 / (self.lost.len() * self.blocks) as f64
    }
}

/// Débit à une cadence d'états.
#[derive(Debug, Clone, Serialize)]
pub struct RateLine {
    pub states_per_s: f64,
    /// Durée d'émission du premier état observé jusqu'à l'état qui complète le fichier.
    pub seconds: f64,
    /// Débit UTILE de fichier : octets du fichier ÷ cette durée (Kio/s).
    pub useful_kib_s: f64,
    /// Débit NET du format à l'ε simulé (CALCUL, métrique de l'ADR, 0,998).
    pub net_kib_s: f64,
}

/// Rapport d'une exécution.
#[derive(Debug, Clone, Serialize)]
pub struct FastLogicalReport {
    pub label: String,
    pub status: String,
    pub receiver: String,
    pub file_size: u64,
    pub chunk_count: u32,
    pub k: u32,
    pub code: u8,
    pub m: u32,
    pub blocks_per_state: u32,
    pub data_symbols_per_state: u32,
    pub epsilon: f64,
    pub window: u32,
    pub windows: u32,
    pub rho: f64,
    pub quota_blocks_per_chunk_pass: u32,
    pub block_loss: f64,
    pub state_loss: f64,
    pub loss_pattern: Option<String>,
    pub pattern_offset: u64,
    pub pattern_states: usize,
    pub pattern_loss_rate: Option<f64>,
    pub start_state: u64,
    pub seed: u64,
    pub manifest_id: String,
    pub sha256_in: String,
    pub sha256_out: Option<String>,
    pub sha_match: Option<bool>,
    /// États émis au total (avant l'arrivée compris).
    pub states_emitted: u64,
    /// États émis de l'arrivée du récepteur à l'état qui complète le fichier (compris).
    pub states_to_complete: Option<u64>,
    /// États observés quand 50 % et 95 % des chunks sont vérifiés.
    pub states_to_50pct: Option<u64>,
    pub states_to_95pct: Option<u64>,
    /// Queue : états entre 95 % des chunks vérifiés et la fin.
    pub tail_states: Option<u64>,
    /// Premier état observé portant un manifeste reçu.
    pub manifest_state: Option<u64>,
    pub rates: Vec<RateLine>,
    /// Symboles de données émis pendant les états observés.
    pub data_symbols_emitted: u64,
    /// Surcoût effectif : symboles émis ÷ (C·K) − 1.
    pub overhead_vs_ck: Option<f64>,
    /// Surcoût effectif rapporté aux octets du fichier : symboles émis × 256 ÷ taille − 1.
    pub overhead_vs_bytes: Option<f64>,
    pub blocks_observed: u64,
    pub blocks_lost: u64,
    pub states_lost: u64,
    pub observed_block_loss: f64,
    /// Blocs ouverts (chunks reçus non vérifiés) au plus.
    pub max_open_blocks: u64,
    /// Pic de l'estimation mémoire des structures bornées de vq-rx (`MemoryReport`).
    pub rx_peak_memory_bytes: u64,
    /// Pic du disque temporaire de vq-rx.
    pub rx_peak_temp_disk_bytes: u64,
    pub peak_rss_bytes: Option<u64>,
    pub symbols_ingested: u64,
    /// Durée murale de l'ingestion et des décodages (machine chargée).
    pub rx_wall_s: f64,
    /// Symboles remis par seconde murale de réception.
    pub rx_symbols_per_s: f64,
    /// Durée murale de production des états (machine chargée).
    pub tx_wall_s: f64,
    pub tx_symbols_per_s: f64,
    pub rx_restarts: u32,
    pub tx_restarts: u32,
    pub duplicates_sent: u64,
    pub hostile_sent: u64,
    pub ingest: Ff1IngestStats,
    pub decode_failures: u64,
    /// Programme de types (forme canonique) ; `None` : format unique. `code`, `m`,
    /// `blocks_per_state`, `data_symbols_per_state` sont alors ceux du premier type déclaré.
    pub program: Option<String>,
    /// Période du programme (1 : format unique).
    pub period: u32,
    /// Types décodés par le récepteur émulé (`--rx-types`).
    pub rx_types: String,
    /// Par type.
    pub types: Vec<LogicalTypeStats>,
    /// Blocs des types que le récepteur ne décode pas (non remis).
    pub blocks_other_types: u64,
    /// Symboles de données par état reçus en moyenne (types reçus, programme).
    pub received_symbols_per_state: f64,
    /// États idéaux : `C · (K + 2) / received_symbols_per_state` (critère (e) du § 6 bis).
    pub ideal_states: Option<f64>,
    /// `states_to_complete / ideal_states`.
    pub ratio_to_ideal: Option<f64>,
    /// États émis pendant les interruptions du récepteur (`--rx-gap-states`).
    pub states_unobserved_gap: u64,
    /// Relances de l'émetteur sans état de reprise.
    pub tx_relaunches: u32,
    /// Symboles remis après la première relance, et ceux d'entre eux déjà reçus (doublons).
    pub symbols_after_relaunch: u64,
    pub duplicates_after_relaunch: u64,
}

fn k_for(size: u64) -> Result<(u32, u32), CliError> {
    let m = ManifestV1::new(size, [0; 32], [0; 32], "x")?;
    Ok((m.chunk_count, m.symbols_per_block()))
}

fn generate(path: &Path, size: u64, seed: u64) -> Result<(), CliError> {
    let f = File::create(path).ctx(format!("création de {}", path.display()))?;
    let mut w = BufWriter::new(f);
    let mut rng = SplitMix64(seed ^ 0x4C34_4649_4C45_0001);
    let mut buf = vec![0u8; 1 << 20];
    let mut left = size;
    while left > 0 {
        let n = left.min(buf.len() as u64) as usize;
        rng.fill(&mut buf[..n]);
        w.write_all(&buf[..n]).ctx("écriture du fichier généré")?;
        left -= n as u64;
    }
    w.flush().ctx("écriture du fichier généré")?;
    Ok(())
}

/// Pertes d'un état : `None` si l'état est entièrement perdu, sinon les blocs perdus.
struct Losses {
    rng: SplitMix64,
    block: f64,
    state: f64,
    pattern: Option<LossPattern>,
    offset: u64,
}

impl Losses {
    #[cfg(test)]
    fn draw(&mut self, rank: u64, blocks: usize, out: &mut [bool]) -> bool {
        self.draw_typed(rank, blocks, out, 0.0)
    }

    /// Pertes d'un état de `blocks` blocs ; `extra` : pertes de blocs propres à son type (aucun
    /// tirage de plus si nulles : suite identique à celle d'avant le lot A5).
    fn draw_typed(&mut self, rank: u64, blocks: usize, out: &mut [bool], extra: f64) -> bool {
        let state_lost = self.state > 0.0 && self.rng.unit() < self.state;
        for (j, o) in out.iter_mut().enumerate().take(blocks) {
            let p = self
                .pattern
                .as_ref()
                .is_some_and(|p| p.lost(rank + self.offset, j));
            let i = self.block > 0.0 && self.rng.unit() < self.block;
            let e = extra > 0.0 && self.rng.unit() < extra;
            *o = state_lost || p || i || e;
        }
        state_lost
    }
}

/// Bloc hostile. `esi_shift` : premier ESI émis par le carrousel (`tour de départ · E`), 0 à
/// un type ; en session mêlée, le tour de départ est tiré du compteur initial et peut tomber
/// n'importe où dans [0, 2²⁴) : les ESI « hauts jamais émis » sont donc comptés à partir de lui
/// (relecture A5), sinon ils pourraient tomber sur des ESI légitimes encore à venir.
fn hostile_payload(rng: &mut SplitMix64, m: usize, chunk_count: u32, esi_shift: u32) -> Vec<u8> {
    let len = payload_len(m);
    let mut p = vec![0u8; len];
    rng.fill(&mut p);
    match rng.next_u64() % 6 {
        // Octets aléatoires.
        0 => {}
        // Longueur fausse.
        1 => p.truncate(len - 1 - (rng.next_u64() % 64) as usize),
        // Type réservé.
        2 => p[0] = 3 + (rng.next_u64() % 253) as u8,
        // ESI au-delà de 2²⁴ − 1.
        3 => {
            p[0] = BlockKind::Data.byte();
            p[1..4].copy_from_slice(&MAX_ESI.to_be_bytes()[1..]);
        }
        // Chunk hors fichier.
        4 => {
            p[0] = BlockKind::Data.byte();
            p[4..8].copy_from_slice(&(chunk_count + (rng.next_u64() % 1000) as u32).to_be_bytes());
        }
        // En-tête forgé dans le fichier, symboles faux, ESI haut jamais émis (à ≥ 0xF00000 −
        // E symboles du premier ESI émis, modulo 2²⁴).
        _ => {
            p[0] = BlockKind::Data.byte();
            let esi = (0x00F0_0000 + (rng.next_u64() % 0x000E_0000) as u32).wrapping_add(esi_shift)
                & MAX_ESI;
            p[1..4].copy_from_slice(&esi.to_be_bytes()[1..]);
            let c = (rng.next_u64() % u64::from(chunk_count)) as u32;
            p[4..8].copy_from_slice(&c.to_be_bytes());
        }
    }
    p
}

struct RxSide {
    ingest: Option<Ff1Ingest>,
    root: PathBuf,
    window: u32,
    codes: Ff1CodeSet,
    acc: Ff1IngestStats,
}

impl RxSide {
    fn open(&mut self) -> Result<(), CliError> {
        let rx = Receiver::open(&self.root, ff1_limits(self.window))?;
        self.ingest = Some(Ff1Ingest::new(rx, self.codes));
        Ok(())
    }

    fn get(&mut self) -> &mut Ff1Ingest {
        self.ingest.as_mut().expect("récepteur ouvert")
    }

    fn close(&mut self) {
        if let Some(i) = self.ingest.take() {
            add_stats(&mut self.acc, i.stats());
        }
    }

    fn stats(&self) -> Ff1IngestStats {
        let mut s = self.acc;
        if let Some(i) = &self.ingest {
            add_stats(&mut s, i.stats());
        }
        s
    }
}

fn add_stats(a: &mut Ff1IngestStats, b: &Ff1IngestStats) {
    a.states += b.states;
    a.states_mire += b.states_mire;
    a.state_blocks += b.state_blocks;
    a.state_blocks_decoded += b.state_blocks_decoded;
    a.blocks += b.blocks;
    a.padding += b.padding;
    a.refused_mire += b.refused_mire;
    a.refused_no_tag += b.refused_no_tag;
    a.refused_code += b.refused_code;
    a.refused_length += b.refused_length;
    a.refused_kind += b.refused_kind;
    a.refused_esi += b.refused_esi;
    a.refused_chunk += b.refused_chunk;
    a.manifest_only += b.manifest_only;
    a.manifests += b.manifests;
    a.manifests_rejected += b.manifests_rejected;
    a.symbols += b.symbols;
    a.symbols_stored += b.symbols_stored;
    a.symbols_buffered += b.symbols_buffered;
    a.symbols_duplicate += b.symbols_duplicate;
    a.symbols_for_verified += b.symbols_for_verified;
    a.symbols_other += b.symbols_other;
}

/// Progression observée (communs aux deux récepteurs).
#[derive(Default)]
struct Progress {
    at50: Option<u64>,
    at95: Option<u64>,
    done: Option<u64>,
    manifest: Option<u64>,
    max_open: u64,
}

impl Progress {
    fn update(&mut self, observed: u64, verified: u32, open: u64, chunks: u32) {
        self.max_open = self.max_open.max(open);
        let c = u64::from(chunks);
        let v = u64::from(verified);
        if self.at50.is_none() && 2 * v >= c {
            self.at50 = Some(observed);
        }
        if self.at95.is_none() && 100 * v >= 95 * c {
            self.at95 = Some(observed);
        }
        if self.done.is_none() && v == c {
            self.done = Some(observed);
        }
    }
}

/// Exécute la simulation.
pub fn run(o: &FastLogicalOptions) -> Result<FastLogicalReport, CliError> {
    let codes = if o.experimental_codes {
        Ff1CodeSet::WithExperimental
    } else {
        Ff1CodeSet::Decided
    };
    let plan = TypePlan::new(o, codes)?;
    let cap = plan.caps[0];
    if plan.mixed() && o.loss_pattern.is_some() {
        return Err(CliError::Usage(
            "--loss-pattern suppose un seul format (B blocs par état) : sans --program mêlé".into(),
        ));
    }
    let pattern = match &o.loss_pattern {
        Some(p) => {
            let lp = LossPattern::load(p)?;
            if lp.blocks != cap.blocks {
                return Err(CliError::Usage(format!(
                    "motif à {} blocs par état, format simulé à {} (même code et même écran exigés)",
                    lp.blocks, cap.blocks
                )));
            }
            Some(lp)
        }
        None => None,
    };
    let mut config = FastConfig::with_epsilon(o.epsilon);
    config.window = o.window;
    config.catchup_permille = (o.rho.clamp(0.0, 0.5) * 1000.0).round() as u32;
    config.max_tours = o.max_tours;
    fs::create_dir_all(&o.work).ctx(format!("création de {}", o.work.display()))?;
    let (pattern_name, pattern_states, pattern_rate) = match &pattern {
        Some(p) => (Some(p.name.clone()), p.len(), Some(p.loss_rate())),
        None => (None, 0, None),
    };
    let mut losses = Losses {
        rng: SplitMix64(o.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x10F7),
        block: o.block_loss,
        state: o.state_loss,
        pattern,
        offset: o.pattern_offset,
    };
    let counter0 = o
        .initial_counter
        .unwrap_or_else(|| SplitMix64(o.seed ^ 0x00C0_17E2).next_u64() as u32);
    let m = cap.symbols_per_block as u32;
    let b = cap.blocks;
    let mut report = FastLogicalReport {
        label: o.label.clone(),
        status: "INCOMPLETE".into(),
        receiver: o.receiver.name().into(),
        file_size: 0,
        chunk_count: 0,
        k: 0,
        code: plan.kinds[0].code,
        m,
        blocks_per_state: b as u32,
        data_symbols_per_state: cap.data_symbols as u32,
        epsilon: config.epsilon(),
        window: o.window,
        windows: 0,
        rho: f64::from(config.catchup_permille) / 1000.0,
        quota_blocks_per_chunk_pass: 0,
        block_loss: o.block_loss,
        state_loss: o.state_loss,
        loss_pattern: pattern_name,
        pattern_offset: o.pattern_offset,
        pattern_states,
        pattern_loss_rate: pattern_rate,
        start_state: o.start_state,
        seed: o.seed,
        manifest_id: String::new(),
        sha256_in: String::new(),
        sha256_out: None,
        sha_match: None,
        states_emitted: 0,
        states_to_complete: None,
        states_to_50pct: None,
        states_to_95pct: None,
        tail_states: None,
        manifest_state: None,
        rates: Vec::new(),
        data_symbols_emitted: 0,
        overhead_vs_ck: None,
        overhead_vs_bytes: None,
        blocks_observed: 0,
        blocks_lost: 0,
        states_lost: 0,
        observed_block_loss: 0.0,
        max_open_blocks: 0,
        rx_peak_memory_bytes: 0,
        rx_peak_temp_disk_bytes: 0,
        peak_rss_bytes: None,
        symbols_ingested: 0,
        rx_wall_s: 0.0,
        rx_symbols_per_s: 0.0,
        tx_wall_s: 0.0,
        tx_symbols_per_s: 0.0,
        rx_restarts: 0,
        tx_restarts: 0,
        duplicates_sent: 0,
        hostile_sent: 0,
        ingest: Ff1IngestStats::default(),
        decode_failures: 0,
        program: plan.program.as_ref().map(ToString::to_string),
        period: plan.period(),
        rx_types: o.rx_types.label(),
        types: plan
            .kinds
            .iter()
            .enumerate()
            .map(|(i, k)| LogicalTypeStats {
                label: k.to_string(),
                cell_px: k.cell_px,
                code: k.code,
                count: plan.counts[i],
                m: plan.caps[i].symbols_per_block,
                blocks_per_state: plan.caps[i].blocks,
                data_symbols_per_state: plan.caps[i].data_symbols,
                received: plan.received[i],
                extra_block_loss: plan.extra_loss[i],
                states: 0,
                blocks: 0,
                blocks_lost: 0,
                blocks_delivered: 0,
            })
            .collect(),
        blocks_other_types: 0,
        received_symbols_per_state: plan.received_symbols_per_state(),
        ideal_states: None,
        ratio_to_ideal: None,
        states_unobserved_gap: 0,
        tx_relaunches: 0,
        symbols_after_relaunch: 0,
        duplicates_after_relaunch: 0,
    };
    let mut prog = Progress::default();
    let mut trace = match &o.trace_csv {
        Some(p) => {
            let mut w = BufWriter::new(File::create(p).ctx("création de la trace")?);
            writeln!(w, "etat_observe,verifies,ouverts,symboles_recus").ctx("trace")?;
            Some(w)
        }
        None => None,
    };
    match o.receiver {
        RxModel::Count => run_count(
            o,
            &plan,
            config,
            counter0,
            &mut losses,
            &mut report,
            &mut prog,
            &mut trace,
        )?,
        RxModel::VqRx => run_vqrx(
            o,
            &plan,
            codes,
            config,
            counter0,
            &mut losses,
            &mut report,
            &mut prog,
            &mut trace,
        )?,
    }
    if report.received_symbols_per_state > 0.0 {
        let ideal = f64::from(report.chunk_count) * (f64::from(report.k) + 2.0)
            / report.received_symbols_per_state;
        report.ideal_states = Some(ideal);
        report.ratio_to_ideal = prog.done.map(|d| d as f64 / ideal);
    }
    if let Some(w) = trace.as_mut() {
        w.flush().ctx("trace")?;
    }
    report.states_to_50pct = prog.at50;
    report.states_to_95pct = prog.at95;
    report.states_to_complete = prog.done;
    report.tail_states = prog.done.zip(prog.at95).map(|(d, a)| d - a);
    report.manifest_state = prog.manifest;
    report.max_open_blocks = prog.max_open;
    report.observed_block_loss = if report.blocks_observed > 0 {
        report.blocks_lost as f64 / report.blocks_observed as f64
    } else {
        0.0
    };
    let ck = f64::from(report.chunk_count) * f64::from(report.k);
    if report.states_to_complete.is_some() && ck > 0.0 {
        report.overhead_vs_ck = Some(report.data_symbols_emitted as f64 / ck - 1.0);
        if report.file_size > 0 {
            report.overhead_vs_bytes =
                Some(report.data_symbols_emitted as f64 * 256.0 / report.file_size as f64 - 1.0);
        }
    }
    // Symboles de données par état en moyenne sur la période (format unique : S).
    let symbols_per_state = if plan.mixed() {
        let p = f64::from(plan.period());
        plan.caps
            .iter()
            .zip(&plan.counts)
            .map(|(c, &k)| c.data_symbols as f64 * f64::from(k) / p)
            .sum()
    } else {
        f64::from(report.data_symbols_per_state)
    };
    for &r in &o.states_per_s {
        let net = symbols_per_state * 256.0 * r / (1.0 + report.epsilon) * 0.998 / 1024.0;
        let (seconds, useful) = match report.states_to_complete {
            Some(s) if r > 0.0 => {
                let sec = s as f64 / r;
                (sec, report.file_size as f64 / 1024.0 / sec)
            }
            _ => (f64::NAN, f64::NAN),
        };
        report.rates.push(RateLine {
            states_per_s: r,
            seconds,
            useful_kib_s: useful,
            net_kib_s: net,
        });
    }
    if !o.keep {
        // Seuls les fichiers créés par cette commande sont supprimés (répertoire de travail).
        let _ = fs::remove_dir_all(o.work.join("rx"));
        let _ = fs::remove_file(o.work.join("input.bin"));
    }
    if let Some(p) = &o.csv {
        append_csv(p, &report)?;
    }
    Ok(report)
}

#[allow(clippy::too_many_arguments)]
fn run_count(
    o: &FastLogicalOptions,
    plan: &TypePlan,
    config: FastConfig,
    counter0: u32,
    losses: &mut Losses,
    report: &mut FastLogicalReport,
    prog: &mut Progress,
    trace: &mut Option<BufWriter<File>>,
) -> Result<(), CliError> {
    let size = match (&o.file, o.size) {
        (Some(f), _) => fs::metadata(f).ctx("taille du fichier d'entrée")?.len(),
        (None, Some(s)) => s,
        (None, None) => return Err(CliError::Usage("--size ou un fichier exigé".into())),
    };
    let (c, k) = k_for(size)?;
    // Session mêlée : carrousel à N types, type de l'état par `T[compteur mod p]` ; sinon le
    // carrousel d'avant le lot A5, inchangé.
    let mut fc = match plan.fast_program() {
        Some(fp) => FastCarousel::new_mixed(c, k, config, fp, counter0),
        None => FastCarousel::new(FastParams {
            chunk_count: c,
            k,
            m: plan.caps[0].symbols_per_block as u32,
            blocks_per_state: plan.caps[0].blocks as u32,
            config,
        }),
    }
    .map_err(|e| CliError::Usage(format!("carrousel : {e}")))?;
    let mixed = plan.mixed();
    let mut counter = counter0;
    report.file_size = size;
    report.chunk_count = c;
    report.k = k;
    report.windows = fc.windows();
    report.quota_blocks_per_chunk_pass = fc.blocks_per_chunk_pass();
    report.sha256_in = "(modèle de comptage : aucun fichier)".into();
    let need = k + o.count_overhead;
    let mut got = vec![0u32; c as usize];
    let mut open = 0u64;
    let mut verified = 0u32;
    let b_max = plan.blocks_max();
    let mut lost = vec![false; b_max];
    let mut specs = Vec::with_capacity(b_max);
    let budget = o.max_states.unwrap_or(u64::MAX);
    let t0 = Instant::now();
    let mut s = 0u64;
    loop {
        let t = if mixed {
            fc.next_state_at(counter, &mut specs)
        } else {
            fc.next_state_into(&mut specs);
            0
        };
        counter = counter.wrapping_add(1);
        report.states_emitted += 1;
        if s >= o.start_state {
            let observed = s - o.start_state + 1;
            let rank = s;
            let b = specs.len();
            if losses.draw_typed(rank, b, &mut lost, plan.extra_loss[t]) {
                report.states_lost += 1;
            }
            let ts = &mut report.types[t];
            ts.states += 1;
            ts.blocks += b as u64;
            for (j, spec) in specs.iter().enumerate() {
                report.blocks_observed += 1;
                if let Some(g) = spec.group() {
                    report.data_symbols_emitted += u64::from(g.count);
                }
                if lost[j] {
                    report.blocks_lost += 1;
                    report.types[t].blocks_lost += 1;
                    continue;
                }
                if !plan.received[t] {
                    report.blocks_other_types += 1;
                    continue;
                }
                report.types[t].blocks_delivered += 1;
                if matches!(spec, BlockSpec::ManifestAndData(_)) && prog.manifest.is_none() {
                    prog.manifest = Some(observed);
                }
                let Some(g) = spec.group() else { continue };
                let n = &mut got[g.chunk as usize];
                if *n >= need {
                    continue;
                }
                if *n == 0 {
                    open += 1;
                }
                *n += g.count;
                report.symbols_ingested += u64::from(g.count);
                if *n >= need {
                    open -= 1;
                    verified += 1;
                }
            }
            // Le récepteur n'attache rien avant d'avoir vu un manifeste (tampon avant
            // manifeste : 32 Mio, assez pour plusieurs secondes) : comptage inchangé.
            prog.update(observed, verified, open, c);
            if let Some(w) = trace.as_mut() {
                writeln!(
                    w,
                    "{observed},{verified},{open},{}",
                    report.symbols_ingested
                )
                .ctx("trace")?;
            }
            if verified == c {
                report.status = "PASS".into();
                break;
            }
            // Émission bornée terminée (--max-tours) : plus rien d'utile ne viendra.
            if observed >= budget || fc.finished() {
                break;
            }
        }
        s += 1;
    }
    report.rx_wall_s = t0.elapsed().as_secs_f64();
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn run_vqrx(
    o: &FastLogicalOptions,
    plan: &TypePlan,
    codes: Ff1CodeSet,
    config: FastConfig,
    counter0: u32,
    losses: &mut Losses,
    report: &mut FastLogicalReport,
    prog: &mut Progress,
    trace: &mut Option<BufWriter<File>>,
) -> Result<(), CliError> {
    let input = match (&o.file, o.size) {
        (Some(f), _) => f.clone(),
        (None, Some(s)) => {
            let p = o.work.join("input.bin");
            generate(&p, s, o.gen_seed)?;
            p
        }
        (None, None) => return Err(CliError::Usage("--size ou un fichier exigé".into())),
    };
    let sha_in = sha256_file(&input)?;
    report.sha256_in = hex(&sha_in);
    let open_tx = |path: &Path| -> Result<TxSession, CliError> {
        let cfg = TxConfig {
            policy: PolicyChoice::P0Carousel,
            ..TxConfig::default()
        };
        Ok(TxSession::open(
            path,
            &cfg,
            &mut |_, _| {},
            &AtomicBool::new(false),
        )?)
    };
    // Producteur du format unique (chemin d'avant le lot A5) ou du programme de types.
    let make = |session: TxSession, counter: u32| -> Result<Ff1StateProducer, CliError> {
        Ok(match &plan.program {
            Some(p) => Ff1StateProducer::with_program(
                session,
                p,
                o.format.width,
                o.format.height,
                o.format.module,
                config,
                counter,
            )?,
            None => Ff1StateProducer::new(session, o.format, codes, config, counter)?,
        })
    };
    let mut producer = make(open_tx(&input)?, counter0)?;
    let flags = producer.flags();
    let manifest = producer.session().manifest().clone();
    report.file_size = manifest.file_size;
    report.chunk_count = manifest.chunk_count;
    report.k = manifest.symbols_per_block();
    report.windows = producer.carousel().windows();
    report.quota_blocks_per_chunk_pass = producer.carousel().blocks_per_chunk_pass();
    report.manifest_id = hex(producer.session().manifest_id());
    let tag = producer.tag();
    let c = manifest.chunk_count;
    let root = o.work.join("rx");
    let _ = fs::remove_dir_all(&root);
    let mut rx = RxSide {
        ingest: None,
        root,
        window: o.window,
        codes,
        acc: Ff1IngestStats::default(),
    };
    rx.open()?;
    let mut lost = vec![false; plan.blocks_max()];
    let mut hrng = SplitMix64(o.seed ^ 0x4057_11E5);
    let mut drng = SplitMix64(o.seed ^ 0x00D0_B1E5);
    let mut rx_restarts: Vec<f64> = o.rx_restart_at.clone();
    let mut tx_restarts: Vec<f64> = o.tx_restart_at.clone();
    let mut tx_relaunches: Vec<u64> = o.tx_relaunch_after.clone();
    let budget = o.max_states.unwrap_or(u64::MAX);
    let ms_per_state = 1000.0 / o.states_per_s.first().copied().unwrap_or(15.0).max(0.1);
    let (mut rx_wall, mut tx_wall) = (0.0f64, 0.0f64);
    let mut tx_symbols = 0u64;
    let mut counter_rng = SplitMix64(o.seed ^ 0x07E5_7A27);
    let mut relaunch_rng = SplitMix64(o.seed ^ 0x2E1A_0C4E);
    // Récepteur fermé (interruption) pendant ces états encore.
    let mut gap_left = 0u64;
    // Symboles et doublons reçus avant la première relance de l'émetteur.
    let mut before_relaunch: Option<(u64, u64)> = None;
    let mut s = 0u64;
    loop {
        // Premier ESI émis par le carrousel courant (0 à un type ; relance : nouveau compteur).
        let esi_shift = {
            let fc = producer.carousel();
            ((fc.tour_offset() * u64::from(fc.stride())) & u64::from(MAX_ESI)) as u32
        };
        let t = Instant::now();
        let st = producer.next_state()?;
        tx_wall += t.elapsed().as_secs_f64();
        report.states_emitted += 1;
        let counter = st.counter;
        let kind = st.kind;
        let state_symbols: u64 = st
            .specs
            .iter()
            .filter_map(|x| x.group())
            .map(|g| u64::from(g.count))
            .sum();
        tx_symbols += state_symbols;
        if s < o.start_state {
            s += 1;
            continue;
        }
        let observed = s - o.start_state + 1;
        if gap_left > 0 {
            // Interruption : l'état est émis, personne ne le filme ; le magasin est rouvert
            // après le dernier état manqué.
            gap_left -= 1;
            report.states_unobserved_gap += 1;
            if gap_left == 0 {
                rx.open()?;
            }
            if observed >= budget || producer.carousel().finished() {
                break;
            }
            s += 1;
            continue;
        }
        report.data_symbols_emitted += state_symbols;
        let b = st.payloads.len();
        let m = plan.caps[kind].symbols_per_block;
        if losses.draw_typed(s, b, &mut lost, plan.extra_loss[kind]) {
            report.states_lost += 1;
        }
        report.types[kind].states += 1;
        report.types[kind].blocks += b as u64;
        let header = Ff1Header {
            format: st.format,
            flags,
            counter,
            tag,
        };
        let t = Instant::now();
        let ing = rx.get();
        ing.receiver_mut()
            .set_time((observed as f64 * ms_per_state) as u64);
        for (j, payload) in st.payloads.iter().enumerate() {
            report.blocks_observed += 1;
            if lost[j] {
                report.blocks_lost += 1;
                report.types[kind].blocks_lost += 1;
                continue;
            }
            if !plan.received[kind] {
                // Récepteur limité (`--rx-types`) : ce type ne lui parvient pas.
                report.blocks_other_types += 1;
                continue;
            }
            report.types[kind].blocks_delivered += 1;
            let out = ing.ingest_block(&header, payload);
            if j == 0
                && prog.manifest.is_none()
                && matches!(
                    out,
                    vq_rx::ff1::BlockOutcome::Accepted {
                        manifest: Some(_),
                        ..
                    }
                )
            {
                prog.manifest = Some(observed);
            }
            if o.duplicate > 0.0 && drng.unit() < o.duplicate {
                ing.ingest_block(&header, payload);
                report.duplicates_sent += 1;
            }
            if o.hostile > 0.0 && hrng.unit() < o.hostile {
                let h = hostile_payload(&mut hrng, m, c, esi_shift);
                ing.ingest_block(&header, &h);
                report.hostile_sent += 1;
            }
        }
        let r = ing.receiver_mut();
        if let Some(pm) = r.pending_manifest() {
            // Accord simulé de l'utilisateur dès que le manifeste est présenté.
            if pm.tag == tag {
                r.confirm(pm.manifest_id)?;
            }
        }
        r.run_until_idle()?;
        rx_wall += t.elapsed().as_secs_f64();
        let counts = r.chunk_counts();
        let open = u64::from(counts.partial + counts.decoding + counts.quarantined);
        let mem = r.memory_report();
        report.rx_peak_memory_bytes = report.rx_peak_memory_bytes.max(mem.estimated_bytes);
        report.rx_peak_temp_disk_bytes = report.rx_peak_temp_disk_bytes.max(r.temp_disk_bytes());
        report.decode_failures = r.counters().decode_fec_failures;
        let verified = counts.verified;
        prog.update(observed, verified, open, c);
        if let Some(w) = trace.as_mut() {
            writeln!(w, "{observed},{verified},{open},{}", ing_symbols(&rx)).ctx("trace")?;
        }
        let pct = 100.0 * f64::from(verified) / f64::from(c);
        if verified == c {
            let r = rx.get().receiver_mut();
            let f = r.finalize()?;
            let sha_out = sha256_file(&f.path)?;
            report.sha256_out = Some(hex(&sha_out));
            report.sha_match = Some(sha_out == sha_in);
            report.status = if sha_out == sha_in { "PASS" } else { "FAIL" }.into();
            break;
        }
        // Redémarrage du récepteur : fermeture propre, réouverture du magasin (aussitôt, ou
        // après une interruption de `rx_gap_states` états).
        if let Some(i) = rx_restarts.iter().position(|&x| pct >= x) {
            rx_restarts.remove(i);
            rx.close();
            if o.rx_gap_states > 0 {
                gap_left = o.rx_gap_states;
            } else {
                rx.open()?;
            }
            report.rx_restarts += 1;
        }
        // Redémarrage de l'émetteur : état sauvegardé, nouvelle session, nouveau compteur.
        if let Some(i) = tx_restarts.iter().position(|&x| pct >= x) {
            tx_restarts.remove(i);
            let saved = producer.save_state();
            drop(producer);
            let mut p = make(open_tx(&input)?, 0)?;
            p.restore_state(&saved, counter_rng.next_u64() as u32)?;
            producer = p;
            report.tx_restarts += 1;
        }
        // Relance de l'émetteur SANS état de reprise : carrousel neuf, nouveau compteur
        // initial (révision FF1-H § 3 : en session mêlée, le tour de départ en dépend).
        if let Some(i) = tx_relaunches.iter().position(|&x| observed >= x) {
            tx_relaunches.remove(i);
            if before_relaunch.is_none() {
                let st = rx.stats();
                before_relaunch = Some((st.symbols, st.symbols_duplicate));
            }
            drop(producer);
            producer = make(open_tx(&input)?, relaunch_rng.next_u64() as u32)?;
            report.tx_relaunches += 1;
        }
        if observed >= budget || producer.carousel().finished() {
            break;
        }
        s += 1;
    }
    if let Some((sym, dup)) = before_relaunch {
        let st = rx.stats();
        report.symbols_after_relaunch = st.symbols.saturating_sub(sym);
        report.duplicates_after_relaunch = st.symbols_duplicate.saturating_sub(dup);
    }
    report.ingest = rx.stats();
    report.symbols_ingested = report.ingest.symbols;
    report.rx_wall_s = rx_wall;
    report.rx_symbols_per_s = if rx_wall > 0.0 {
        report.symbols_ingested as f64 / rx_wall
    } else {
        0.0
    };
    report.tx_wall_s = tx_wall;
    report.tx_symbols_per_s = if tx_wall > 0.0 {
        tx_symbols as f64 / tx_wall
    } else {
        0.0
    };
    rx.close();
    report.peak_rss_bytes = peak_rss().0;
    Ok(())
}

fn ing_symbols(rx: &RxSide) -> u64 {
    rx.stats().symbols
}

fn opt<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
}

/// Ajoute la ligne du rapport à `path` (en-tête si le fichier est neuf).
pub fn append_csv(path: &Path, r: &FastLogicalReport) -> Result<(), CliError> {
    let new = !path.exists();
    let f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .ctx(format!("ouverture de {}", path.display()))?;
    let mut w = BufWriter::new(f);
    if new {
        let mut h = String::from(
            "label,status,receiver,file_size,chunks,k,code,m,blocks_per_state,data_symbols_per_state,\
             epsilon,window,windows,rho,quota_blocks,block_loss,state_loss,pattern,pattern_offset,\
             start_state,seed,sha_match,states_emitted,states_to_complete,states_to_50pct,\
             states_to_95pct,tail_states,manifest_state,data_symbols_emitted,overhead_vs_ck,\
             overhead_vs_bytes,blocks_observed,blocks_lost,states_lost,observed_block_loss,\
             max_open_blocks,rx_peak_memory_bytes,rx_peak_temp_disk_bytes,peak_rss_bytes,\
             symbols_ingested,rx_wall_s,rx_symbols_per_s,tx_wall_s,tx_symbols_per_s,rx_restarts,\
             tx_restarts,duplicates_sent,hostile_sent,symbols_duplicate,refused_total,\
             decode_failures",
        );
        for rl in &r.rates {
            h.push_str(&format!(
                ",seconds_at_{0},useful_kib_s_at_{0},net_kib_s_at_{0}",
                rl.states_per_s
            ));
        }
        writeln!(w, "{h}").ctx("CSV")?;
    }
    let ing = &r.ingest;
    let refused = ing.refused_mire
        + ing.refused_no_tag
        + ing.refused_code
        + ing.refused_length
        + ing.refused_kind
        + ing.refused_esi
        + ing.refused_chunk;
    let mut line = format!(
        "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.6},{},{},{},{},{},{:.3},{:.0},{:.3},{:.0},{},{},{},{},{},{},{}",
        r.label,
        r.status,
        r.receiver,
        r.file_size,
        r.chunk_count,
        r.k,
        r.code,
        r.m,
        r.blocks_per_state,
        r.data_symbols_per_state,
        r.epsilon,
        r.window,
        r.windows,
        r.rho,
        r.quota_blocks_per_chunk_pass,
        r.block_loss,
        r.state_loss,
        r.loss_pattern.clone().unwrap_or_default(),
        r.pattern_offset,
        r.start_state,
        r.seed,
        opt(r.sha_match),
        r.states_emitted,
        opt(r.states_to_complete),
        opt(r.states_to_50pct),
        opt(r.states_to_95pct),
        opt(r.tail_states),
        opt(r.manifest_state),
        r.data_symbols_emitted,
        r.overhead_vs_ck.map(|x| format!("{x:.6}")).unwrap_or_default(),
        r.overhead_vs_bytes.map(|x| format!("{x:.6}")).unwrap_or_default(),
        r.blocks_observed,
        r.blocks_lost,
        r.states_lost,
        r.observed_block_loss,
        r.max_open_blocks,
        r.rx_peak_memory_bytes,
        r.rx_peak_temp_disk_bytes,
        opt(r.peak_rss_bytes),
        r.symbols_ingested,
        r.rx_wall_s,
        r.rx_symbols_per_s,
        r.tx_wall_s,
        r.tx_symbols_per_s,
        r.rx_restarts,
        r.tx_restarts,
        r.duplicates_sent,
        r.hostile_sent,
        ing.symbols_duplicate,
        refused,
        r.decode_failures,
    );
    for rl in &r.rates {
        line.push_str(&format!(
            ",{:.3},{:.1},{:.1}",
            rl.seconds, rl.useful_kib_s, rl.net_kib_s
        ));
    }
    writeln!(w, "{line}").ctx("CSV")?;
    w.flush().ctx("CSV")?;
    Ok(())
}

/// Analyse une taille : octets, ou suffixes `Kio`/`Ki`/`K`, `Mio`/`Mi`/`M`, `Gio`/`Gi`/`G`
/// (puissances de 1 024).
pub fn parse_size(s: &str) -> Result<u64, String> {
    let t = s.trim();
    let split = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
    let (num, unit) = t.split_at(split);
    let n: u64 = num
        .parse()
        .map_err(|_| format!("taille « {s} » illisible"))?;
    let mul = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "o" | "b" => 1u64,
        "k" | "ki" | "kio" | "kib" => 1 << 10,
        "m" | "mi" | "mio" | "mib" => 1 << 20,
        "g" | "gi" | "gio" | "gib" => 1 << 30,
        u => return Err(format!("unité « {u} » inconnue (Kio, Mio, Gio)")),
    };
    n.checked_mul(mul)
        .ok_or_else(|| format!("taille « {s} » trop grande"))
}

/// Arguments de `vorqalux-lab fast-logical`.
#[derive(Debug, Clone, clap::Args)]
pub struct FastLogicalArgs {
    /// Fichier d'entrée (sinon --size : fichier pseudo-aléatoire généré dans --work).
    pub file: Option<PathBuf>,
    /// Taille du fichier généré : octets ou suffixe Kio, Mio, Gio.
    #[arg(long, value_parser = parse_size)]
    pub size: Option<u64>,
    /// Graine du fichier généré.
    #[arg(long, default_value_t = 1)]
    pub gen_seed: u64,
    /// Répertoire de travail (fichier généré, magasin du récepteur ; vidé à la fin).
    #[arg(long)]
    pub work: PathBuf,
    /// Garde le fichier généré et le magasin du récepteur.
    #[arg(long)]
    pub keep: bool,
    /// Récepteur : vq-rx (produit, disque, RaptorQ, SHA-256) ou count (modèle de comptage).
    #[arg(long, default_value = "vq-rx", value_parser = RxModel::parse)]
    pub receiver: RxModel,
    /// Modèle de comptage : chunk décodé à K + h symboles distincts.
    #[arg(long, default_value_t = 2)]
    pub count_overhead: u32,
    /// Identifiant de code FF1 (0 à 3 décidés ; 4 à 6 avec --experimental-codes).
    #[arg(long, default_value_t = 1)]
    pub code: u8,
    /// Admet les codes EXPÉRIMENTAUX 4 à 6 (option de labo).
    #[arg(long)]
    pub experimental_codes: bool,
    /// Largeur de l'écran simulé (pixels).
    #[arg(long, default_value_t = 3200)]
    pub width: u16,
    /// Hauteur de l'écran simulé (pixels).
    #[arg(long, default_value_t = 2000)]
    pub height: u16,
    /// Module M (pixels).
    #[arg(long, default_value_t = 20)]
    pub module: u8,
    /// Cellule (pixels) : 2, 3, 4, 6, 8 ou 12.
    #[arg(long, default_value_t = 2)]
    pub cell_px: u8,
    /// Réserve ε (fraction, 0,10 = 10 %).
    #[arg(long, default_value_t = 0.10)]
    pub epsilon: f64,
    /// Fenêtre W (chunks).
    #[arg(long, default_value_t = 64)]
    pub window: u32,
    /// Part ρ des cases de rattrapage (fraction : 0, 0,05, 0,10).
    #[arg(long, default_value_t = 0.0)]
    pub rho: f64,
    /// Nombre de tours au plus (puis manifeste seul et bourrage).
    #[arg(long)]
    pub max_tours: Option<u32>,
    /// Taux de blocs perdus indépendants.
    #[arg(long, default_value_t = 0.0, value_parser = crate::common::parse_probability)]
    pub block_loss: f64,
    /// Taux d'états entièrement perdus.
    #[arg(long, default_value_t = 0.0, value_parser = crate::common::parse_probability)]
    pub state_loss: f64,
    /// Motif réel de pertes (CSV rang,blocs,perdus,liste), répété cycliquement.
    #[arg(long)]
    pub loss_pattern: Option<PathBuf>,
    /// Décalage de départ dans le motif (états).
    #[arg(long, default_value_t = 0)]
    pub pattern_offset: u64,
    /// États émis avant l'arrivée du récepteur.
    #[arg(long, default_value_t = 0)]
    pub start_state: u64,
    /// Graine des pertes.
    #[arg(long, default_value_t = 1)]
    pub seed: u64,
    /// Budget d'états observés.
    #[arg(long)]
    pub max_states: Option<u64>,
    /// Cadences d'états (états/s), séparées par des virgules (défaut : mesurées en tenue 8 et 6).
    #[arg(long, default_value = "14.946,19.958", value_delimiter = ',')]
    pub states_per_s: Vec<f64>,
    /// Redémarrages du récepteur à ces pourcentages de chunks vérifiés (ex. 15,60,95).
    #[arg(long, value_delimiter = ',')]
    pub rx_restart_at: Vec<f64>,
    /// Redémarrages de l'émetteur (sauvegarde, reprise, nouveau compteur) à ces pourcentages.
    #[arg(long, value_delimiter = ',')]
    pub tx_restart_at: Vec<f64>,
    /// Probabilité qu'un bloc reçu soit remis deux fois.
    #[arg(long, default_value_t = 0.0, value_parser = crate::common::parse_probability)]
    pub duplicate: f64,
    /// Probabilité d'insérer un bloc hostile après un bloc reçu.
    #[arg(long, default_value_t = 0.0, value_parser = crate::common::parse_probability)]
    pub hostile: f64,
    /// Compteur d'état initial (sinon tiré de la graine).
    #[arg(long)]
    pub initial_counter: Option<u32>,
    /// Ajoute une ligne à ce CSV.
    #[arg(long)]
    pub csv: Option<PathBuf>,
    /// Trace par état observé (CSV).
    #[arg(long)]
    pub trace_csv: Option<PathBuf>,
    /// Étiquette recopiée dans le CSV.
    #[arg(long, default_value = "")]
    pub label: String,
    /// Rapport JSON.
    #[arg(long)]
    pub json: bool,
    /// Programme de types d'une session mêlée (révision FF1-H), ex. c2:3x10,c2:0x6 ; validé
    /// sur l'écran simulé (--width, --height, --module) ; exclut --code et --cell-px.
    #[arg(long, conflicts_with_all = ["code", "cell_px"])]
    pub program: Option<String>,
    /// Récepteur émulé qui ne décode que ces types : all, robust, exclude-densest ou une liste
    /// c<cellule>:<code> (les blocs des autres types ne lui parviennent pas).
    #[arg(long, default_value = "all", value_parser = TypesArg::parse)]
    pub rx_types: TypesArg,
    /// Pertes de blocs propres à un type, en plus de --block-loss (ex. c2:3=0.05,c2:0=0.01).
    #[arg(long, value_parser = TypeLosses::parse)]
    pub type_block_loss: Option<TypeLosses>,
    /// États émis pendant lesquels le récepteur reste fermé à chaque --rx-restart-at
    /// (interruption, puis reprise sur le même magasin).
    #[arg(long, default_value_t = 0)]
    pub rx_gap_states: u64,
    /// Relances de l'émetteur SANS état de reprise (carrousel neuf, nouveau compteur initial)
    /// après ces nombres d'états observés (ex. 120,400).
    #[arg(long, value_delimiter = ',')]
    pub tx_relaunch_after: Vec<u64>,
}

impl FastLogicalArgs {
    /// Options de [`run`].
    pub fn options(&self) -> FastLogicalOptions {
        FastLogicalOptions {
            file: self.file.clone(),
            size: self.size,
            gen_seed: self.gen_seed,
            work: self.work.clone(),
            keep: self.keep,
            receiver: self.receiver,
            count_overhead: self.count_overhead,
            format: Ff1Format {
                width: self.width,
                height: self.height,
                module: self.module,
                cell_px: self.cell_px,
                code: self.code,
            },
            experimental_codes: self.experimental_codes,
            epsilon: self.epsilon,
            window: self.window,
            rho: self.rho,
            max_tours: self.max_tours,
            block_loss: self.block_loss,
            state_loss: self.state_loss,
            loss_pattern: self.loss_pattern.clone(),
            pattern_offset: self.pattern_offset,
            start_state: self.start_state,
            seed: self.seed,
            max_states: self.max_states,
            states_per_s: self.states_per_s.clone(),
            rx_restart_at: self.rx_restart_at.clone(),
            tx_restart_at: self.tx_restart_at.clone(),
            duplicate: self.duplicate,
            hostile: self.hostile,
            initial_counter: self.initial_counter,
            csv: self.csv.clone(),
            trace_csv: self.trace_csv.clone(),
            label: self.label.clone(),
            program: self.program.clone(),
            rx_types: self.rx_types.clone(),
            type_block_loss: self
                .type_block_loss
                .clone()
                .map(|t| t.0)
                .unwrap_or_default(),
            rx_gap_states: self.rx_gap_states,
            tx_relaunch_after: self.tx_relaunch_after.clone(),
        }
    }
}

/// Affichage lisible du rapport.
pub fn print(out: &mut dyn Write, r: &FastLogicalReport) -> std::io::Result<()> {
    writeln!(
        out,
        "[SIMULATION logique FF1, récepteur {}] {} : {} octets, C = {}, K = {}, code {} (m = {}, {} blocs, {} symboles par état), ε = {:.4}, W = {} ({} fenêtres), ρ = {}",
        r.receiver, r.status, r.file_size, r.chunk_count, r.k, r.code, r.m, r.blocks_per_state,
        r.data_symbols_per_state, r.epsilon, r.window, r.windows, r.rho
    )?;
    writeln!(
        out,
        "pertes : blocs {} ; états {} ; motif {} (décalage {}, {} états, {:.4} %) ; observé {:.4} % de blocs, {} états perdus",
        r.block_loss,
        r.state_loss,
        r.loss_pattern.as_deref().unwrap_or("aucun"),
        r.pattern_offset,
        r.pattern_states,
        100.0 * r.pattern_loss_rate.unwrap_or(0.0),
        100.0 * r.observed_block_loss,
        r.states_lost
    )?;
    if let Some(p) = &r.program {
        writeln!(
            out,
            "programme {p} (période {}) ; récepteur limité à : {} ; idéal {} états, rapport à l'idéal {} ; interruptions {} états ; relances de l'émetteur {} (symboles après la première : {}, doublons {})",
            r.period,
            r.rx_types,
            r.ideal_states.map_or(String::new(), |x| format!("{x:.1}")),
            r.ratio_to_ideal.map_or(String::new(), |x| format!("{x:.3}")),
            r.states_unobserved_gap,
            r.tx_relaunches,
            r.symbols_after_relaunch,
            r.duplicates_after_relaunch
        )?;
        for t in &r.types {
            writeln!(
                out,
                "  type {} ×{} (m = {}, {} blocs, {} symboles par état){} : {} états, {} blocs, {} perdus, {} remis",
                t.label,
                t.count,
                t.m,
                t.blocks_per_state,
                t.data_symbols_per_state,
                if t.received { "" } else { " NON décodé" },
                t.states,
                t.blocks,
                t.blocks_lost,
                t.blocks_delivered
            )?;
        }
    }
    writeln!(out, "SHA-256 entrée : {}", r.sha256_in)?;
    if let Some(s) = &r.sha256_out {
        writeln!(
            out,
            "SHA-256 sortie : {s} (identique : {})",
            r.sha_match == Some(true)
        )?;
    }
    writeln!(
        out,
        "états émis {} (arrivée {}), jusqu'au décodage complet {}, 95 % à {}, queue {} ; manifeste au {}",
        r.states_emitted,
        r.start_state,
        opt(r.states_to_complete),
        opt(r.states_to_95pct),
        opt(r.tail_states),
        opt(r.manifest_state)
    )?;
    for rl in &r.rates {
        writeln!(
            out,
            "  à {} états/s : {:.2} s, débit UTILE {:.1} Kio/s (NET du format à cet ε : {:.1} Kio/s, CALCUL)",
            rl.states_per_s, rl.seconds, rl.useful_kib_s, rl.net_kib_s
        )?;
    }
    writeln!(
        out,
        "surcoût effectif {} (C·K), {} (octets) ; blocs ouverts au plus {} ; mémoire vq-rx {} o, disque temporaire {} o, pic RSS {}",
        r.overhead_vs_ck.map(|x| format!("{x:.4}")).unwrap_or_default(),
        r.overhead_vs_bytes.map(|x| format!("{x:.4}")).unwrap_or_default(),
        r.max_open_blocks,
        r.rx_peak_memory_bytes,
        r.rx_peak_temp_disk_bytes,
        opt(r.peak_rss_bytes)
    )?;
    writeln!(
        out,
        "réception : {} symboles en {:.2} s murales ({:.0} symboles/s, machine chargée) ; production : {:.0} symboles/s ; redémarrages rx {} tx {} ; doublons {} ; blocs hostiles {} (refusés {}) ; échecs de décodage {}",
        r.symbols_ingested,
        r.rx_wall_s,
        r.rx_symbols_per_s,
        r.tx_symbols_per_s,
        r.rx_restarts,
        r.tx_restarts,
        r.duplicates_sent,
        r.hostile_sent,
        r.ingest.refused_code
            + r.ingest.refused_length
            + r.ingest.refused_kind
            + r.ingest.refused_esi
            + r.ingest.refused_chunk,
        r.decode_failures
    )
}

#[cfg(test)]
mod tests {
    //! Tests de l'outil dont sortent les chiffres d'ε et de débit simulés du lot L4 (relecture
    //! adverse : il n'en avait aucun). SIMULATION : rien ici n'est une mesure.
    use super::*;

    fn unit_dir(label: &str) -> PathBuf {
        // Sous le répertoire cible (pas le répertoire temporaire système).
        let d = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("vq-fastlogical-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// Lecture d'un motif minuscule : liste, « * », ligne vide, décalage et répétition
    /// cyclique ; refus des lignes incohérentes.
    #[test]
    fn loss_pattern_offset_and_wrap() {
        let d = unit_dir("motif");
        let p = d.join("m.csv");
        fs::write(
            &p,
            "rang,blocs,perdus,liste\r\n0,4,0,\r\n1,4,2,0;3\r\n\r\n2,4,4,*\r\n",
        )
        .unwrap();
        let m = LossPattern::load(&p).unwrap();
        assert_eq!((m.len(), m.blocks), (3, 4));
        assert!((m.loss_rate() - 6.0 / 12.0).abs() < 1e-12);
        assert!(!m.lost(0, 0) && m.lost(1, 0) && !m.lost(1, 1) && m.lost(1, 3));
        assert!((0..4).all(|j| m.lost(2, j)));
        // Rebouclage : l'état 4 subit la ligne 1, l'état 5 la ligne 2.
        assert!(m.lost(4, 3) && m.lost(5, 1) && !m.lost(3, 0));
        // Bloc au-delà du motif : jamais perdu.
        assert!(!m.lost(2, 9));
        // Décalage appliqué par Losses : état s → ligne (s + décalage) mod 3.
        let mut l = Losses {
            rng: SplitMix64(1),
            block: 0.0,
            state: 0.0,
            pattern: Some(m),
            offset: 1,
        };
        let mut out = [false; 4];
        assert!(!l.draw(0, 4, &mut out));
        assert_eq!(out, [true, false, false, true]);
        l.draw(1, 4, &mut out);
        assert_eq!(out, [true; 4]);
        l.draw(2, 4, &mut out);
        assert_eq!(out, [false; 4]);
        for bad in [
            "rang,x\n",
            "rang,blocs,perdus,liste\n0,4,1,\n",
            "rang,blocs,perdus,liste\n0,4,1,7\n",
            "rang,blocs,perdus,liste\n0,4,0,\n1,5,0,\n",
            "rang,blocs,perdus,liste\n",
        ] {
            fs::write(&p, bad).unwrap();
            assert!(LossPattern::load(&p).is_err(), "{bad:?}");
        }
        let _ = fs::remove_dir_all(&d);
    }

    fn opts(dir: &Path, receiver: RxModel) -> FastLogicalOptions {
        let mut o = FastLogicalOptions::new(dir.to_path_buf());
        o.size = Some(1 << 20);
        o.receiver = receiver;
        o.format.code = 3;
        o.window = 128;
        o.states_per_s = vec![14.946];
        o.seed = 3;
        o
    }

    /// Modèle de comptage sans perte : un chunk est décodé à K + 2 symboles ; 1 Mio = 4 chunks ;
    /// conversion états → secondes → Kio/s utiles ; NET du format (CALCUL de l'ADR).
    #[test]
    fn count_model_and_rate_conversion() {
        let d = unit_dir("count");
        let r = run(&opts(&d, RxModel::Count)).unwrap();
        assert_eq!(r.status, "PASS");
        assert_eq!((r.chunk_count, r.m), (4, 6));
        let n = r.states_to_complete.unwrap();
        // Borne de comptage : 4·(K + 2) symboles, plus le déficit d'un symbole du bloc 0.
        let per_state = u64::from(r.data_symbols_per_state);
        let need = 4 * (u64::from(r.k) + 2);
        assert!(
            n >= need.div_ceil(per_state) && n <= need.div_ceil(per_state) + 1,
            "{n}"
        );
        let rate = &r.rates[0];
        assert!((rate.seconds - n as f64 / 14.946).abs() < 1e-9);
        assert!((rate.useful_kib_s - 1024.0 / rate.seconds).abs() < 1e-6);
        let net = f64::from(r.data_symbols_per_state) * 256.0 * 14.946 / 1.10 * 0.998 / 1024.0;
        assert!((rate.net_kib_s - net).abs() < 1e-9);
        let _ = fs::remove_dir_all(&d);
    }

    /// Même tirage de pertes (3 % indépendantes, même graine, même carrousel) : le récepteur
    /// `vq-rx` (RaptorQ réel, SHA-256 identique) et le modèle de comptage concordent à 2 états près
    /// (le comptage exige K + 2 symboles, RaptorQ décode le plus souvent à K ou K + 1) ; une
    /// émission bornée à un tour avec 20 % de pertes est INCOMPLETE dans les deux modèles.
    #[test]
    fn vqrx_and_count_agree_on_the_same_draw() {
        let d = unit_dir("concord");
        let mut ov = opts(&d.join("v"), RxModel::VqRx);
        ov.block_loss = 0.03;
        let rv = run(&ov).unwrap();
        assert_eq!(rv.status, "PASS");
        assert_eq!(rv.sha_match, Some(true));
        let mut oc = opts(&d.join("c"), RxModel::Count);
        oc.block_loss = 0.03;
        let rc = run(&oc).unwrap();
        assert_eq!(rc.status, "PASS");
        assert_eq!(rv.blocks_lost.min(1), 1, "le tirage doit perdre des blocs");
        let (nv, nc) = (
            rv.states_to_complete.unwrap(),
            rc.states_to_complete.unwrap(),
        );
        assert!(nv <= nc && nc - nv <= 2, "vq-rx {nv}, comptage {nc}");
        // Même suite de pertes jusqu'au plus court des deux.
        assert!(rv.observed_block_loss > 0.0 && rc.observed_block_loss > 0.0);
        for model in [RxModel::Count, RxModel::VqRx] {
            let mut o = opts(&d.join("b"), model);
            o.block_loss = 0.20;
            o.max_tours = Some(1);
            let r = run(&o).unwrap();
            assert_eq!(r.status, "INCOMPLETE", "{model:?}");
            assert!(r.states_to_complete.is_none());
        }
        let _ = fs::remove_dir_all(&d);
    }

    /// Révision FF1-H : `--type-block-loss`, types du récepteur émulé (`robust`,
    /// `exclude-densest`, liste), refus d'un type absent du programme ou d'un motif de pertes en
    /// session mêlée.
    #[test]
    fn typed_options_resolve_against_the_program() {
        let k = |cell_px, code| Ff1Type { cell_px, code };
        assert_eq!(
            parse_type_losses("c2:3=0.05, c2:0=0").unwrap(),
            vec![(k(2, 3), 0.05), (k(2, 0), 0.0)]
        );
        for bad in [
            "c2:3",
            "c2:3=2",
            "c2:3=0.1,c2:3=0.2",
            "robust=0.1",
            "c5:3=0.1",
        ] {
            assert!(parse_type_losses(bad).is_err(), "{bad}");
        }
        let d = unit_dir("plan");
        let mut o = FastLogicalOptions::new(d.clone());
        o.program = Some("c2:3x4,c2:2x3,c4:3x4,c8:0x5".into());
        let plan = |o: &FastLogicalOptions| TypePlan::new(o, Ff1CodeSet::Decided);
        let got = |p: TypePlan| -> Vec<String> {
            p.kinds
                .iter()
                .zip(&p.received)
                .filter(|(_, r)| **r)
                .map(|(k, _)| k.to_string())
                .collect()
        };
        assert_eq!(got(plan(&o).unwrap()).len(), 4);
        o.rx_types = TypesArg::Robust;
        assert_eq!(got(plan(&o).unwrap()), ["c8:0"]);
        o.rx_types = TypesArg::ExcludeDensest;
        assert_eq!(got(plan(&o).unwrap()), ["c2:2", "c4:3", "c8:0"]);
        o.rx_types = TypesArg::List(vec![k(4, 3)]);
        assert_eq!(got(plan(&o).unwrap()), ["c4:3"]);
        o.rx_types = TypesArg::List(vec![k(3, 3)]);
        assert!(plan(&o).is_err());
        o.rx_types = TypesArg::All;
        o.type_block_loss = vec![(k(12, 3), 0.1)];
        assert!(plan(&o).is_err());
        o.type_block_loss.clear();
        // Programme sans bloc sur l'écran (c8 sur 1920 × 1080, M = 20) : refusé.
        o.format.width = 1920;
        o.format.height = 1080;
        assert!(plan(&o).is_err());
        o.format.width = 3200;
        o.format.height = 2000;
        // Motif valide pour le premier type (59 blocs) : refusé quand même en session mêlée.
        fs::write(d.join("motif.csv"), "rang,blocs,perdus,liste\n0,59,0,\n").unwrap();
        o.loss_pattern = Some(d.join("motif.csv"));
        assert!(run(&o).is_err(), "motif de pertes en session mêlée");
        let _ = fs::remove_dir_all(&d);
    }

    /// Modèle de comptage d'une session mêlée : même suite d'états que le carrousel à N types ;
    /// un récepteur limité au type robuste finit, plus tard que le récepteur complet.
    #[test]
    fn count_model_of_a_mixed_session_and_of_a_limited_receiver() {
        let d = unit_dir("count-mixte");
        let mut o = opts(&d, RxModel::Count);
        o.program = Some("c2:3x10,c2:0x6".into());
        let all = run(&o).unwrap();
        assert_eq!(all.status, "PASS");
        assert_eq!(all.period, 16);
        assert_eq!(all.blocks_other_types, 0);
        o.rx_types = TypesArg::Robust;
        let robust = run(&o).unwrap();
        assert_eq!(robust.status, "PASS");
        assert!(robust.blocks_other_types > 0);
        assert!(robust.states_to_complete > all.states_to_complete);
        assert!(robust.ratio_to_ideal.unwrap() < 1.15);
        let _ = fs::remove_dir_all(&d);
    }

    /// Non-régression (relecture A5) : en session mêlée, le tour de départ vient du compteur
    /// initial. Au compteur 13 900, G-A (E = 1 135 sur 3200 × 2000) commence à l'ESI 0xF0BAF4,
    /// DANS la plage des « ESI hauts jamais émis » des blocs hostiles : les symboles forgés
    /// prenaient la place des vrais, qui arrivaient ensuite comme doublons, et la simulation ne
    /// finissait plus. Les ESI forgés partent maintenant du premier ESI émis (décalage nul à un
    /// type : blocs hostiles inchangés) : même issue qu'au compteur 100.
    #[test]
    fn hostile_high_esis_stay_out_of_the_emitted_range_in_mixed_sessions() {
        assert_eq!(13_900u32 * 1_135, 0x00F0_BAF4);
        let d = unit_dir("hostile-mixte");
        let mut n = Vec::new();
        for counter in [100u32, 13_900] {
            let mut o = opts(&d.join(counter.to_string()), RxModel::VqRx);
            o.program = Some("c2:3x10,c2:0x6".into());
            o.hostile = 0.3;
            o.initial_counter = Some(counter);
            o.max_states = Some(400);
            let rep = run(&o).unwrap();
            assert_eq!(rep.status, "PASS", "compteur {counter}");
            assert!(rep.hostile_sent > 0);
            n.push(rep.states_to_complete.unwrap());
        }
        assert!(n[1] <= 2 * n[0], "états pour finir : {n:?}");
        let _ = fs::remove_dir_all(&d);
    }
}
