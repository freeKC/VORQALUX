//! Pré-calcul des états FF1 (ADR 0012, lot L5) : un fil dédié (priorité « au-dessus de la
//! normale ») possède le producteur d'états `vq_sched::Ff1StateProducer` (carrousel, symboles
//! RaptorQ, charges des blocs) et le rendu `vq_ff1::Ff1Renderer` (LDPC, brouillage,
//! permutation, peinture), et dépose chaque image luma prête dans une file bornée.
//!
//! Avance : au plus [`AHEAD`] états prêts attendent la présentation (un dans la file, un dans la
//! main du fil, bloqué sur la file pleine), précision du lot L3 : « deux états préparés
//! d'avance ». Le rendu (codage LDPC, permutation, peinture) tourne sur un pool `rayon` borné
//! et dédié (`--render-threads N`, 8 fils par défaut, priorité « au-dessus de la normale »), ou
//! sur le seul fil de pré-calcul (`--render-threads 1`) ; voir `fast_settings::DEFAULT_RENDER_THREADS`.
//!
//! Les tampons d'image (L × H octets) circulent : le consommateur rend chaque tampon après usage
//! ([`FastPipeline::recycle`]) ; aucune allocation proportionnelle à l'image par état une fois
//! l'anneau amorcé (au plus `AHEAD + 2` tampons). Ce module est commun au chemin fenêtre et au
//! chemin hors écran : mêmes producteur, rendu et ordre des états.
//!
//! Session à types mêlés (ADR 0012, révision FF1-H § 3 ; lot A5) : producteur
//! `Ff1StateProducer::with_program` (type de l'état de compteur `x` = `T[x mod p]`) et rendu
//! `Ff1Renderer::new_typed`, une géométrie par type construite par un cache
//! (`Ff1GeometryCache`, π partagée par cellule) ; chaque état est rendu avec la géométrie de son
//! type et son bandeau porte sa cellule et son code. Une session à un type suit le chemin
//! d'avant A5, sans changement.
//!
//! Critère (e) (lot G0) : en session mêlée, [`FastSource::new`] prédit, par le modèle de comptage
//! du carrousel ([`vq_sched::FastCarousel::criterion_e_prediction`], CALCUL), le rapport de la
//! durée de complétion d'un récepteur limité à chaque type (et de tous les types) à sa durée
//! idéale ; la prédiction entre dans [`EmissionInfo::criterion_e`] (journal `start`, rapport
//! JSON) et, si le fichier a plusieurs fenêtres, chaque rapport au-delà de 1,15 est AFFICHÉ
//! comme avertissement avant l'émission.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::Serialize;
use vq_ff1::geometry::Capacity;
use vq_ff1::{Ff1CodeSet, Ff1Geometry, Ff1GeometryCache, Ff1Program, Ff1Renderer};
use vq_sched::{
    BlockSpec, CriterionEPrediction, FastConfig, Ff1StateProducer, TxSession, CRITERION_E_ARRIVALS,
    CRITERION_E_LIMIT,
};

use super::cadence::{TxPlatform, TxThread};
use super::fast_settings::Framing;
use super::prepare::hex;

/// États prêts d'avance au plus (précision du lot L3).
pub const AHEAD: usize = 2;

/// États simulés au plus par la prédiction du critère (e) avant l'émission (au-delà, rapports
/// minorants). Coût relevé (TEST, release, PC du labo) : 3,8 millions d'états en 1,5 s environ
/// (P-C, 256 Mio, 16 fenêtres) ; le budget borne l'attente à une dizaine de secondes.
pub const CRITERION_E_MAX_STATES: u64 = 20_000_000;

/// Composition d'un état (côté émetteur uniquement).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct BlockCounts {
    /// Blocs de type 1 (manifeste + données, ou manifeste seul).
    pub manifest_blocks: u32,
    /// Blocs de type 0 hors rattrapage.
    pub data_blocks: u32,
    /// Blocs de rattrapage (type 0, ESI ≥ 2²³).
    pub catchup_blocks: u32,
    /// Blocs de bourrage (type 2).
    pub padding_blocks: u32,
    /// Symboles RaptorQ de 256 octets portés (tous chunks).
    pub data_symbols: u32,
}

impl BlockCounts {
    /// Composition d'un état d'après le contenu prévu de ses blocs.
    pub fn of(specs: &[BlockSpec]) -> BlockCounts {
        let mut c = BlockCounts::default();
        for s in specs {
            match s {
                BlockSpec::ManifestAndData(g) => {
                    c.manifest_blocks += 1;
                    c.data_symbols += g.map_or(0, |g| g.count);
                }
                BlockSpec::Data(g) => {
                    if g.catchup {
                        c.catchup_blocks += 1;
                    } else {
                        c.data_blocks += 1;
                    }
                    c.data_symbols += g.count;
                }
                BlockSpec::Padding => c.padding_blocks += 1,
            }
        }
        c
    }
}

/// Type d'un état d'une session mêlée (journal, index) : rang dans le programme, cellule, code.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct StateType {
    pub index: usize,
    pub cell: u8,
    pub code: u8,
}

/// Un état prêt à présenter.
#[derive(Debug)]
pub struct PreparedState {
    /// Rang de l'état dans l'émission (0, 1, 2… sans trou).
    pub seq: u64,
    /// Compteur du bandeau.
    pub counter: u32,
    /// Type de l'état (session mêlée seulement ; `None` à un type).
    pub kind: Option<StateType>,
    /// Tour et fenêtre du carrousel au début de l'état.
    pub tour: u64,
    pub window: u32,
    pub counts: BlockCounts,
    /// Image luma `L × H` (un octet par pixel, codes sRGB : R = V = B).
    pub luma: Vec<u8>,
    /// Durées (ms, horloge murale) : symboles et charges, rendu (copie comprise), total.
    pub symbols_ms: f64,
    pub render_ms: f64,
    pub prep_ms: f64,
    /// Horloge monotone de l'hôte (ns, [`TxPlatform::now_ns`]) à la fin de la préparation.
    pub ready_ns: u64,
}

/// Fin de la production.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum EndReason {
    /// Un tour complet émis (émission bornée, `--single-pass` seulement).
    SinglePassDone,
    /// `--states N` atteint.
    StateLimit,
}

impl EndReason {
    pub fn label(self) -> &'static str {
        match self {
            EndReason::SinglePassDone => "tour unique terminé",
            EndReason::StateLimit => "nombre d'états demandé atteint",
        }
    }
}

/// Message du fil de pré-calcul.
#[derive(Debug)]
pub enum Event {
    State(PreparedState),
    End(EndReason),
    Failed(String),
}

/// Retrait non bloquant.
#[derive(Debug)]
pub enum Next {
    Ready(Event),
    Pending,
    /// Fil arrêté sans message de fin (ne devrait pas arriver).
    Closed,
}

/// Identification de l'émission (bilan, journal).
#[derive(Debug, Clone, Serialize)]
pub struct EmissionInfo {
    pub file_name: String,
    pub file_size: u64,
    pub file_sha256: String,
    pub manifest_id: String,
    /// Étiquette `ManifestV1::tag` (bandeau, brouillage), hexadécimal.
    pub tag: String,
    pub chunk_count: u32,
    pub k: u32,
    pub format: FormatInfo,
    pub capacity: CapacityInfo,
    pub epsilon: f64,
    pub rho: f64,
    pub window: u32,
    pub windows: u32,
    pub quota_symbols_per_chunk_pass: u32,
    pub blocks_per_chunk_pass: u32,
    pub single_pass: bool,
    pub initial_counter: u32,
    pub render_threads: usize,
    /// Programme de la session mêlée (absent à un type : objet inchangé). `format` et
    /// `capacity` sont alors ceux du premier type déclaré.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub program: Option<ProgramInfo>,
    /// Critère (e) prédit (session mêlée seulement ; absent à un type : objet inchangé).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub criterion_e: Option<CriterionEInfo>,
}

/// Critère (e) du § 6 bis de la révision FF1-H prédit pour une session mêlée (lot G0) : CALCUL
/// par le modèle de comptage du carrousel (`fast-logical --receiver count`), 0 % de pertes,
/// pire de trois arrivées du récepteur, donc un MINORANT du pire cas sur toutes les arrivées
/// (relecture du lot G0 : jusqu'à 1,365 contre 1,119 prédits sur un fichier de 4 chunks à
/// `--window 2` ; écart < 0,042 au-delà de 192 chunks, CALCUL) ; aucune mesure.
#[derive(Debug, Clone, Serialize)]
pub struct CriterionEInfo {
    /// Nature de la prédiction.
    pub nature: &'static str,
    /// Seuil du critère (1,15).
    pub limit: f64,
    /// Fenêtres du fichier.
    pub windows: u32,
    /// Arrivées des récepteurs (tours estimés après le premier état).
    pub arrivals_tours: Vec<f64>,
    /// États simulés.
    pub states_simulated: u64,
    /// Un récepteur par type (ordre du programme), puis celui de tous les types.
    pub receivers: Vec<CriterionEReceiver>,
    /// Avertissements affichés (un par récepteur au-delà du seuil).
    pub warnings: Vec<String>,
}

/// Récepteur de la prédiction du critère (e).
#[derive(Debug, Clone, Serialize)]
pub struct CriterionEReceiver {
    /// Types lus : `c2:3`, ou `tous`.
    pub types: String,
    /// Pire rapport à la durée idéale (minorant si `complete` est faux).
    pub ratio: f64,
    /// Faux si la simulation s'est arrêtée avant la fin de ce récepteur.
    pub complete: bool,
}

impl CriterionEInfo {
    /// Bilan et avertissements d'une prédiction pour le programme `program` et `windows`
    /// fenêtres : un avertissement par récepteur au-delà de 1,15 quand le fichier a plusieurs
    /// fenêtres.
    pub fn of(program: &Ff1Program, windows: u32, p: &CriterionEPrediction) -> CriterionEInfo {
        let fr = |v: f64| format!("{v:.3}").replace('.', ",");
        let mut receivers: Vec<CriterionEReceiver> = program
            .entries()
            .iter()
            .zip(&p.per_type)
            .map(|(e, r)| CriterionEReceiver {
                types: e.kind.to_string(),
                ratio: r.ratio,
                complete: r.complete,
            })
            .collect();
        receivers.push(CriterionEReceiver {
            types: "tous".into(),
            ratio: p.all_types.ratio,
            complete: p.all_types.complete,
        });
        // En une fenêtre, le mécanisme n'existe pas : un écart à l'idéal n'y vient que de la
        // granularité des états d'un très petit fichier (G-C, 512 Kio : 2 chunks ; récepteur de
        // tous les types, 12,3 états idéaux, 13 ou 15 états selon le compteur initial, soit 1,06
        // ou 1,22 ; TEST de la relecture du lot G0) ; aucun avertissement.
        let warnings = receivers
            .iter()
            .filter(|r| windows >= 2 && r.ratio > CRITERION_E_LIMIT)
            .map(|r| {
                let who = if r.types == "tous" {
                    "le récepteur de tous les types".to_string()
                } else {
                    format!("un récepteur limité à {}", r.types)
                };
                format!(
                    "critère (e) : fichier en {windows} fenêtre(s) ; {who} finirait en {}{} fois \
                     sa durée idéale (seuil {}) ; CALCUL, modèle de comptage du carrousel, 0 % \
                     de pertes, pire de trois arrivées (minorant du pire cas) : chaque fenêtre \
                     ne lui apporte qu'une part de son besoin par visite (ADR 0012, précisions \
                     du lot A5)",
                    if r.complete { "" } else { "au moins " },
                    fr(r.ratio),
                    fr(CRITERION_E_LIMIT)
                )
            })
            .collect();
        CriterionEInfo {
            nature: "CALCUL (modèle de comptage du carrousel, 0 % de pertes)",
            limit: CRITERION_E_LIMIT,
            windows,
            arrivals_tours: CRITERION_E_ARRIVALS.to_vec(),
            states_simulated: p.states_simulated,
            receivers,
            warnings,
        }
    }
}

/// Programme d'une session mêlée (journal `start`, bilans) : période, types et table `T`.
#[derive(Debug, Clone, Serialize)]
pub struct ProgramInfo {
    /// Forme canonique (`c2:3x10,c2:0x6`).
    pub text: String,
    /// Période `p`.
    pub p: u32,
    /// Octet de drapeaux du bandeau (`FLAG_MIXED` et la période).
    pub flags: u8,
    /// Types, dans l'ordre de déclaration (l'indice d'un type est son rang).
    pub types: Vec<ProgramTypeInfo>,
    /// Table `T` : indice du type de l'état de compteur `x` = `slots[x mod p]`.
    pub slots: Vec<u8>,
    /// Indice du type le plus robuste (plus grande cellule, puis plus petit rendement).
    pub most_robust: usize,
}

/// Un type du programme et ses tailles sur l'écran de l'émission.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct ProgramTypeInfo {
    pub cell: u8,
    pub code: u8,
    /// États du type par période (`k_t`).
    pub count: u32,
    /// Symboles par bloc `m`.
    pub m: usize,
    /// Blocs par état `B`.
    pub blocks: usize,
    /// Symboles de données par état `S = B·m − 1`.
    pub data_symbols: usize,
}

impl ProgramInfo {
    pub fn of(program: &Ff1Program, capacities: &[Capacity]) -> ProgramInfo {
        ProgramInfo {
            text: program.to_string(),
            p: program.period(),
            flags: program.flags(),
            types: program
                .entries()
                .iter()
                .zip(capacities)
                .map(|(e, c)| ProgramTypeInfo {
                    cell: e.kind.cell_px,
                    code: e.kind.code,
                    count: e.count,
                    m: c.symbols_per_block,
                    blocks: c.blocks,
                    data_symbols: c.data_symbols,
                })
                .collect(),
            slots: program.slots().to_vec(),
            most_robust: program.most_robust(),
        }
    }
}

/// Format FF1 (bandeau).
#[derive(Debug, Clone, Copy, Serialize)]
pub struct FormatInfo {
    pub width: u16,
    pub height: u16,
    pub module: u8,
    pub cell_px: u8,
    pub code: u8,
    pub experimental_code: bool,
}

/// Tailles d'un état.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct CapacityInfo {
    pub data_cells: usize,
    pub n: usize,
    pub k_bits: usize,
    pub symbols_per_block: usize,
    pub blocks: usize,
    pub padding_bits: usize,
    pub data_symbols: usize,
}

impl CapacityInfo {
    pub fn of(c: &Capacity) -> CapacityInfo {
        CapacityInfo {
            data_cells: c.data_cells,
            n: c.n,
            k_bits: c.k,
            symbols_per_block: c.symbols_per_block,
            blocks: c.blocks,
            padding_bits: c.padding,
            data_symbols: c.data_symbols,
        }
    }
}

/// Producteur et rendu prêts à démarrer (la géométrie, coûteuse, est construite ici, avant le
/// plein écran).
pub struct FastSource {
    pub producer: Ff1StateProducer,
    pub renderer: Ff1Renderer,
    pub info: EmissionInfo,
    /// Horloge et crochet de fil de l'hôte (fin de préparation, fils de pré-calcul et de rendu).
    platform: TxPlatform,
}

/// Producteur d'états et rendu de la trame `framing` (sans pool de rendu) : chemin du
/// pré-calcul et rendu de référence de `--verify` (géométries construites à part).
pub fn producer_and_renderer(
    session: TxSession,
    framing: &Framing,
    codes: Ff1CodeSet,
    config: FastConfig,
    initial_counter: u32,
) -> Result<(Ff1StateProducer, Ff1Renderer), String> {
    match framing {
        Framing::Single(format) => {
            let producer = Ff1StateProducer::new(session, *format, codes, config, initial_counter)
                .map_err(|e| format!("producteur d'états FF1 : {e}"))?;
            let geo = Arc::new(
                Ff1Geometry::new_in(*format, codes).map_err(|e| format!("géométrie FF1 : {e}"))?,
            );
            let renderer =
                Ff1Renderer::new(geo, 0, producer.tag()).map_err(|e| format!("rendu FF1 : {e}"))?;
            Ok((producer, renderer))
        }
        Framing::Mixed {
            program, formats, ..
        } => {
            let f0 = formats[0];
            let producer = Ff1StateProducer::with_program(
                session,
                program,
                f0.width,
                f0.height,
                f0.module,
                config,
                initial_counter,
            )
            .map_err(|e| format!("producteur d'états FF1 : {e}"))?;
            // Une géométrie par type, π partagée par cellule (cache de la taille du programme).
            let mut cache = Ff1GeometryCache::new(program.code_set(), program.len());
            let geos = formats
                .iter()
                .map(|&f| cache.get(f))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("géométrie FF1 : {e}"))?;
            let renderer = Ff1Renderer::new_typed(geos, program.flags(), producer.tag())
                .map_err(|e| format!("rendu FF1 : {e}"))?;
            Ok((producer, renderer))
        }
    }
}

impl FastSource {
    /// Producteur pour `session`, la trame `framing` (déjà contrôlée sur l'écran), jeu de codes,
    /// réglages du carrousel et compteur initial ; rendu sur la géométrie de chaque type.
    /// `platform` : horloge de l'hôte et crochet appelé au démarrage de chaque fil du pool de
    /// rendu ([`TxThread::Render`]) puis du fil de pré-calcul ([`FastPipeline::spawn`]).
    pub fn new(
        session: TxSession,
        framing: &Framing,
        codes: Ff1CodeSet,
        config: FastConfig,
        initial_counter: u32,
        render_threads: usize,
        platform: TxPlatform,
    ) -> Result<FastSource, String> {
        let m = session.manifest().clone();
        let manifest_id = hex(session.manifest_id());
        let (producer, mut renderer) =
            producer_and_renderer(session, framing, codes, config, initial_counter)?;
        let tag = producer.tag();
        let format = framing.first_format();
        if render_threads > 1 {
            let on_thread_start = platform.on_thread_start;
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(render_threads)
                .thread_name(|i| format!("vq-ff1-render-{i}"))
                .start_handler(move |_| {
                    let _ = on_thread_start(TxThread::Render);
                })
                .build()
                .map_err(|e| format!("pool de rendu : {e}"))?;
            renderer.set_parallel(true);
            renderer.set_thread_pool(Some(Arc::new(pool)));
        } else {
            renderer.set_parallel(false);
        }
        let carousel = producer.carousel();
        let cap = *producer.capacity();
        // Critère (e) prédit avant l'émission (session mêlée) ; avertissements affichés ici,
        // avant tout plein écran.
        let criterion_e = match framing {
            Framing::Single(_) => None,
            Framing::Mixed { program, .. } => {
                let p = carousel.criterion_e_prediction(initial_counter, CRITERION_E_MAX_STATES);
                let ce = CriterionEInfo::of(program, carousel.windows(), &p);
                for w in &ce.warnings {
                    eprintln!("  ! {w}");
                }
                if ce.receivers.iter().any(|r| !r.complete) {
                    eprintln!(
                        "  critère (e) : prédiction arrêtée après {} états simulés (rapports \
                         minorants pour les récepteurs non finis)",
                        ce.states_simulated
                    );
                }
                Some(ce)
            }
        };
        let info = EmissionInfo {
            file_name: m.name.clone(),
            file_size: m.file_size,
            file_sha256: hex(&m.file_sha256),
            manifest_id,
            tag: hex(&tag),
            chunk_count: m.chunk_count,
            k: m.symbols_per_block(),
            format: FormatInfo {
                width: format.width,
                height: format.height,
                module: format.module,
                cell_px: format.cell_px,
                code: format.code,
                experimental_code: Ff1CodeSet::Decided.symbols_per_block(format.code).is_none(),
            },
            capacity: CapacityInfo::of(&cap),
            epsilon: config.epsilon(),
            rho: f64::from(config.catchup_permille) / 1000.0,
            window: config.window,
            windows: carousel.windows(),
            quota_symbols_per_chunk_pass: carousel.quota_symbols(),
            blocks_per_chunk_pass: carousel.blocks_per_chunk_pass(),
            single_pass: config.max_tours == Some(1),
            initial_counter,
            render_threads,
            program: match framing {
                Framing::Single(_) => None,
                Framing::Mixed {
                    program,
                    capacities,
                    ..
                } => Some(ProgramInfo::of(program, capacities)),
            },
            criterion_e,
        };
        Ok(FastSource {
            producer,
            renderer,
            info,
            platform,
        })
    }

    /// Prépare l'état suivant dans `buf` (réutilisé) ; `None` quand l'émission bornée est finie.
    /// Fonction unique du pré-calcul, appelée par le fil de [`FastPipeline`].
    pub fn next_into(
        &mut self,
        seq: u64,
        mut buf: Vec<u8>,
    ) -> Result<Option<PreparedState>, String> {
        let carousel = self.producer.carousel();
        if carousel.finished() {
            return Ok(None);
        }
        let (tour, window) = (carousel.tour(), carousel.current_window());
        let mixed = self.producer.program().is_some();
        let t0 = Instant::now();
        let st = self
            .producer
            .next_state()
            .map_err(|e| format!("état {seq} : {e}"))?;
        let counts = BlockCounts::of(st.specs);
        let counter = st.counter;
        let index = st.kind;
        let kind = mixed.then_some(StateType {
            index,
            cell: st.format.cell_px,
            code: st.format.code,
        });
        let refs = st.payload_refs();
        let t1 = Instant::now();
        // À un type, `index` vaut 0 : `render_typed(0, …)` est `render_state`.
        let img = self
            .renderer
            .render_typed(index, counter, &refs)
            .map_err(|e| format!("rendu de l'état {seq} : {e}"))?;
        buf.clear();
        buf.extend_from_slice(img);
        let t2 = Instant::now();
        Ok(Some(PreparedState {
            seq,
            counter,
            kind,
            tour,
            window,
            counts,
            luma: buf,
            symbols_ms: (t1 - t0).as_secs_f64() * 1e3,
            render_ms: (t2 - t1).as_secs_f64() * 1e3,
            prep_ms: (t2 - t0).as_secs_f64() * 1e3,
            ready_ns: (self.platform.now_ns)(),
        }))
    }
}

/// Fil de pré-calcul et sa file bornée.
pub struct FastPipeline {
    rx: Option<Receiver<Event>>,
    recycle: Sender<Vec<u8>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    priority: Arc<AtomicBool>,
}

impl FastPipeline {
    /// Lance le fil ; `max_states` borne le nombre d'états produits.
    pub fn spawn(mut src: FastSource, max_states: Option<u64>) -> std::io::Result<FastPipeline> {
        // File de AHEAD − 1 places : avec l'état bloqué dans la main du fil, AHEAD états prêts.
        let (tx, rx) = mpsc::sync_channel::<Event>(AHEAD - 1);
        let (recycle, recycled) = mpsc::channel::<Vec<u8>>();
        let stop = Arc::new(AtomicBool::new(false));
        let priority = Arc::new(AtomicBool::new(false));
        let (stop2, prio2) = (stop.clone(), priority.clone());
        let on_thread_start = src.platform.on_thread_start;
        let handle = std::thread::Builder::new()
            .name("vq-ff1-precalc".into())
            .spawn(move || {
                prio2.store(on_thread_start(TxThread::Precalc), Ordering::Relaxed);
                produce(&mut src, max_states, &tx, &recycled, &stop2);
            })?;
        Ok(FastPipeline {
            rx: Some(rx),
            recycle,
            stop,
            handle: Some(handle),
            priority,
        })
    }

    /// Retrait non bloquant.
    pub fn try_next(&self) -> Next {
        match self.rx.as_ref().map(Receiver::try_recv) {
            Some(Ok(e)) => Next::Ready(e),
            Some(Err(TryRecvError::Empty)) => Next::Pending,
            _ => Next::Closed,
        }
    }

    /// Retrait bloquant borné.
    pub fn next_timeout(&self, d: Duration) -> Next {
        match self.rx.as_ref().map(|r| r.recv_timeout(d)) {
            Some(Ok(e)) => Next::Ready(e),
            Some(Err(RecvTimeoutError::Timeout)) => Next::Pending,
            _ => Next::Closed,
        }
    }

    /// Rend un tampon d'image au fil de pré-calcul.
    pub fn recycle(&self, buf: Vec<u8>) {
        let _ = self.recycle.send(buf);
    }

    /// Vrai si le fil de pré-calcul a obtenu sa priorité.
    pub fn priority_raised(&self) -> bool {
        self.priority.load(Ordering::Relaxed)
    }
}

impl Drop for FastPipeline {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Fermer la file débloque un envoi en attente.
        drop(self.rx.take());
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn produce(
    src: &mut FastSource,
    max_states: Option<u64>,
    tx: &SyncSender<Event>,
    recycled: &Receiver<Vec<u8>>,
    stop: &AtomicBool,
) {
    let mut seq = 0u64;
    loop {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        if max_states.is_some_and(|n| seq >= n) {
            let _ = tx.send(Event::End(EndReason::StateLimit));
            return;
        }
        let buf = recycled.try_recv().unwrap_or_default();
        let ev = match src.next_into(seq, buf) {
            Ok(Some(st)) => Event::State(st),
            Ok(None) => Event::End(EndReason::SinglePassDone),
            Err(e) => Event::Failed(e),
        };
        let last = !matches!(ev, Event::State(_));
        if tx.send(ev).is_err() || last {
            return;
        }
        seq += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vq_sched::SymbolGroup;

    #[test]
    fn block_counts_follow_specs() {
        let g = |c, catchup| SymbolGroup {
            chunk: 0,
            first_esi: 0,
            count: c,
            catchup,
        };
        let specs = [
            BlockSpec::ManifestAndData(Some(g(3, false))),
            BlockSpec::Data(g(4, false)),
            BlockSpec::Data(g(4, true)),
            BlockSpec::Padding,
        ];
        assert_eq!(
            BlockCounts::of(&specs),
            BlockCounts {
                manifest_blocks: 1,
                data_blocks: 1,
                catchup_blocks: 1,
                padding_blocks: 1,
                data_symbols: 11,
            }
        );
        let only = [BlockSpec::ManifestAndData(None), BlockSpec::Padding];
        assert_eq!(BlockCounts::of(&only).data_symbols, 0);
    }

    /// Avertissement du critère (e) : un par récepteur au-delà de 1,15 (type, rapport prédit,
    /// nombre de fenêtres) ; aucun sous le seuil, ni en une fenêtre ; « au moins » pour un
    /// rapport minorant.
    #[test]
    fn criterion_e_warns_per_receiver_beyond_the_limit() {
        use vq_sched::CriterionERatio;
        let program = Ff1Program::parse("c2:3x10,c2:0x6", Ff1CodeSet::Decided).unwrap();
        let r = |ratio, complete| CriterionERatio { ratio, complete };
        let p = CriterionEPrediction {
            per_type: vec![r(1.472, true), r(1.171, false)],
            all_types: r(1.071, true),
            states_simulated: 1234,
        };
        let ce = CriterionEInfo::of(&program, 3, &p);
        assert_eq!(ce.receivers.len(), 3);
        assert_eq!(ce.receivers[2].types, "tous");
        assert_eq!(ce.warnings.len(), 2, "{:?}", ce.warnings);
        assert!(ce.warnings[0].contains("c2:3") && ce.warnings[0].contains("1,472"));
        assert!(ce.warnings[0].contains("3 fenêtre(s)"));
        // Relecture du lot G0 : le pire de trois arrivées n'est qu'un minorant ; c'est écrit.
        assert!(ce
            .warnings
            .iter()
            .all(|w| w.contains("minorant du pire cas")));
        assert!(ce.warnings[1].contains("c2:0") && ce.warnings[1].contains("au moins 1,171"));
        let ok = CriterionEPrediction {
            per_type: vec![r(1.011, true), r(1.011, true)],
            all_types: r(1.019, true),
            states_simulated: 99,
        };
        assert!(CriterionEInfo::of(&program, 3, &ok).warnings.is_empty());
        let one = CriterionEInfo::of(&program, 1, &p);
        assert!(one.warnings.is_empty() && one.receivers[0].ratio > CRITERION_E_LIMIT);
        assert_eq!(CriterionEInfo::of(&program, 2, &p).warnings.len(), 2);
        let v = serde_json::to_value(&ce).unwrap();
        assert_eq!(v["receivers"][0]["types"], "c2:3");
        assert_eq!(v["limit"], 1.15);
    }

    /// Source réelle (fichier de 6 chunks préparé, écran 1280 × 800, M = 8) : G-A en trois
    /// fenêtres (W = 2) porte la prédiction et l'avertissement du type dense c2:3 (bilan et
    /// journal `start` via [`EmissionInfo`]) ; en une fenêtre, prédiction sans avertissement ;
    /// à un type, aucune clé `criterion_e` (objet inchangé).
    #[test]
    fn mixed_source_carries_the_criterion_e_prediction() {
        let dir = std::env::temp_dir().join(format!("vq-fastprod-ce-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("six_chunks.bin");
        let data: Vec<u8> = (0..6 * (256 << 10))
            .map(|i: u32| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
            .collect();
        std::fs::write(&path, data).unwrap();
        let program = Ff1Program::parse("c2:3x10,c2:0x6", Ff1CodeSet::Decided).unwrap();
        let mixed = Framing::Mixed {
            formats: program.formats(1280, 800, 8),
            capacities: program.capacities(1280, 800, 8).unwrap(),
            program,
        };
        let single = Framing::Single(mixed.first_format());
        let config = |window| FastConfig {
            window,
            ..FastConfig::default()
        };
        let source = |framing: &Framing, window| {
            let session = TxSession::open_default(&path).unwrap();
            FastSource::new(
                session,
                framing,
                Ff1CodeSet::Decided,
                config(window),
                7,
                1,
                TxPlatform::PORTABLE,
            )
            .unwrap()
        };
        let three = source(&mixed, 2);
        assert_eq!(three.info.windows, 3);
        let ce = three.info.criterion_e.as_ref().unwrap();
        assert_eq!((ce.windows, ce.receivers.len()), (3, 3));
        assert!(ce.receivers.iter().all(|r| r.complete));
        assert!(ce.receivers[0].ratio > CRITERION_E_LIMIT, "{ce:?}");
        assert!(
            ce.warnings.iter().any(|w| w.contains("c2:3")),
            "{:?}",
            ce.warnings
        );
        let v = serde_json::to_value(&three.info).unwrap();
        assert_eq!(v["criterion_e"]["windows"], 3);
        let one = source(&mixed, 128);
        let ce = one.info.criterion_e.as_ref().unwrap();
        assert_eq!(ce.windows, 1);
        assert!(ce.warnings.is_empty(), "{:?}", ce.warnings);
        let plain = source(&single, 2);
        assert!(plain.info.criterion_e.is_none());
        let v = serde_json::to_value(&plain.info).unwrap();
        assert!(v.get("criterion_e").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Crochet de fil injecté (MIG-8b) : avec 4 fils de rendu, le crochet de l'hôte est appelé
    /// une fois par fil du pool ([`TxThread::Render`]) et une fois par le fil de pré-calcul
    /// ([`TxThread::Precalc`]), jamais davantage ; sa valeur pour le pré-calcul devient
    /// [`FastPipeline::priority_raised`], son horloge `ready_ns` de chaque état.
    #[test]
    fn injected_thread_hook_sees_precalc_once_and_each_render_thread() {
        use std::sync::atomic::AtomicUsize;
        static PRECALC: AtomicUsize = AtomicUsize::new(0);
        static RENDER: AtomicUsize = AtomicUsize::new(0);
        fn hook(t: TxThread) -> bool {
            match t {
                TxThread::Precalc => PRECALC.fetch_add(1, Ordering::SeqCst),
                TxThread::Render => RENDER.fetch_add(1, Ordering::SeqCst),
            };
            true
        }
        fn clock() -> u64 {
            42_000_000_000
        }
        let platform = TxPlatform {
            now_ns: clock,
            on_thread_start: hook,
            ..TxPlatform::PORTABLE
        };
        let dir = std::env::temp_dir().join(format!("vq-fastprod-hook-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hook.bin");
        let data: Vec<u8> = (0..300_000u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
            .collect();
        std::fs::write(&path, data).unwrap();
        let framing = Framing::Single(vq_ff1::Ff1Format {
            width: 1280,
            height: 800,
            module: 8,
            cell_px: 2,
            code: 1,
        });
        let session = TxSession::open_default(&path).unwrap();
        let src = FastSource::new(
            session,
            &framing,
            Ff1CodeSet::Decided,
            FastConfig::default(),
            7,
            4,
            platform,
        )
        .unwrap();
        let pipeline = FastPipeline::spawn(src, Some(3)).unwrap();
        let mut ready = Vec::new();
        loop {
            match pipeline.next_timeout(Duration::from_secs(60)) {
                Next::Ready(Event::State(st)) => {
                    ready.push(st.ready_ns);
                    pipeline.recycle(st.luma);
                }
                Next::Ready(Event::End(_)) => break,
                Next::Ready(Event::Failed(e)) => panic!("{e}"),
                Next::Pending => panic!("aucun état en 60 s"),
                Next::Closed => panic!("fil de pré-calcul arrêté"),
            }
        }
        // Les fils du pool appellent le crochet à leur démarrage, de façon asynchrone.
        let deadline = Instant::now() + Duration::from_secs(10);
        while RENDER.load(Ordering::SeqCst) < 4 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(PRECALC.load(Ordering::SeqCst), 1);
        assert_eq!(RENDER.load(Ordering::SeqCst), 4);
        assert!(pipeline.priority_raised());
        assert_eq!(ready, vec![42_000_000_000; 3]);
        drop(pipeline);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
