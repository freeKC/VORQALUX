//! Référence d'une émission FF1 du produit (diagnostic référencé, `ff1-run`) : réglages de
//! l'émetteur lus dans son journal `vorqalux-ff1-txlog-1` (ligne `start`) ou donnés en options,
//! puis RÉGÉNÉRATION des états affichés par les mêmes fonctions que `vorqalux-tx send --profile
//! fast` (`apps/desktop/src/fast_offscreen.rs` et `fast_prod.rs`) : session `TxSession::open`
//! (politique P0, réglages par défaut), `vq_sched::Ff1StateProducer` (format, jeu de codes,
//! `FastConfig`, compteur initial), `vq_fast::ff1::Ff1Renderer` (drapeaux 0, étiquette du
//! manifeste). L'émission est déterministe : mêmes fichier (contenu ET nom, qui entre dans le
//! manifeste), réglages et compteur initial → mêmes images, octet pour octet (TEST du lot L5).
//!
//! Les BITS AFFICHÉS de chaque cellule de données sont relus dans l'image régénérée elle-même
//! (pixel du coin de chaque cellule, ordre ligne-major des cellules de données : l'ordre où le
//! récepteur les observe, `StateObservation::soft`) ; pour les premiers états, ils sont
//! recontrôlés contre le flux recalculé indépendamment (charges → `BlockCodec::encode` →
//! bourrage → π). Chaque image régénérée porte son SHA-256, comparé à celui du journal (chemin
//! hors écran) ou d'un index `states.jsonl` de l'émetteur, et sa composition (blocs de
//! manifeste, de données, de rattrapage, de bourrage, symboles) à celle de la ligne `state` du
//! journal (chemin écran comme hors écran).
//!
//! Session à types mêlés (ADR 0012, révision FF1-H, lot A5) : le programme est lu dans l'objet
//! `emission.program` de la ligne `start` (ou donné par `--program`) ; le producteur est
//! `Ff1StateProducer::with_program`, le rendu `Ff1Renderer::new_typed` (une géométrie par type,
//! π partagée par cellule) ; chaque état régénéré porte son type (`T[compteur mod p]`), recoupé
//! avec les champs `cell` et `code` de la ligne `state` du journal.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use vq_fast::ff1::{
    scramble_seed, Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1GeometryCache, Ff1Program, Ff1Renderer,
    MAX_TYPES,
};
use vq_sched::{
    BlockSpec, FastConfig, Ff1StateProducer, PolicyChoice, TxConfig, TxSession,
    DEFAULT_FAST_WINDOW, MAX_FAST_WINDOW,
};

use crate::Res;

/// Format du journal de l'émetteur FF1.
pub const TXLOG_FORMAT: &str = "vorqalux-ff1-txlog-1";

/// États au plus régénérés sans journal (≈ 1 h 50 min en tenue 8 : borne de sûreté).
const MAX_STATES_WITHOUT_JOURNAL: u64 = 100_000;

/// États dont les bits sont recontrôlés contre le flux recalculé (charges → codec → π).
const STREAM_CHECKS: u64 = 3;

/// Hexadécimal minuscule.
pub fn hex(b: &[u8]) -> String {
    let mut s = String::with_capacity(2 * b.len());
    for x in b {
        write!(s, "{x:02x}").ok();
    }
    s
}

/// Ligne `start` du journal (champs utiles au diagnostic).
#[derive(Clone, Debug, Default)]
pub struct JournalStart {
    pub nature: String,
    pub file_name: String,
    pub file_size: u64,
    pub file_sha256: String,
    pub manifest_id: String,
    pub tag: String,
    pub chunk_count: u64,
    pub format: Option<Ff1Format>,
    pub experimental: bool,
    pub epsilon: Option<f64>,
    pub rho: Option<f64>,
    pub window: Option<u32>,
    pub single_pass: bool,
    pub initial_counter: Option<u32>,
    pub hold: Option<u32>,
    pub refresh_hz: Option<f64>,
    pub blocks: Option<u64>,
    pub data_symbols: Option<u64>,
    /// Programme d'une session mêlée (`emission.program.text`), absent à un type.
    pub program: Option<String>,
}

/// Ligne `state` du journal (un état réellement présenté).
#[derive(Clone, Debug, Default)]
pub struct JournalState {
    pub seq: u64,
    pub tour: Option<u64>,
    pub window: Option<u32>,
    pub refreshes_est: Option<u64>,
    pub prolonged: bool,
    pub truncated: bool,
    pub counts: Option<[u32; 5]>,
    pub sha256: Option<String>,
    /// Session mêlée : type de l'état (cellule, code), champs `cell` et `code`.
    pub kind: Option<(u8, u8)>,
}

/// Journal lu.
#[derive(Clone, Debug, Default)]
pub struct Journal {
    pub start: JournalStart,
    /// Lignes `state`, par compteur.
    pub states: BTreeMap<u32, JournalState>,
    pub lines_unreadable: usize,
    pub has_end: bool,
}

fn as_u32(v: &serde_json::Value) -> Option<u32> {
    v.as_u64().and_then(|x| u32::try_from(x).ok())
}

/// Lit un journal `vorqalux-ff1-txlog-1` (lignes illisibles comptées, jamais de panique).
pub fn read_journal(path: &Path) -> Res<Journal> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("journal {} : {e}", path.display()))?;
    let mut j = Journal::default();
    let mut start_seen = false;
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            j.lines_unreadable += 1;
            continue;
        };
        match v.get("type").and_then(|t| t.as_str()) {
            Some("start") => {
                if v.get("format").and_then(|f| f.as_str()) != Some(TXLOG_FORMAT) {
                    return Err(format!(
                        "journal {} : format {:?} au lieu de {TXLOG_FORMAT}",
                        path.display(),
                        v.get("format")
                    ));
                }
                let e = &v["emission"];
                let f = &e["format"];
                let s = |x: &serde_json::Value| x.as_str().unwrap_or("").to_string();
                let format = (|| {
                    Some(Ff1Format {
                        width: u16::try_from(f["width"].as_u64()?).ok()?,
                        height: u16::try_from(f["height"].as_u64()?).ok()?,
                        module: u8::try_from(f["module"].as_u64()?).ok()?,
                        cell_px: u8::try_from(f["cell_px"].as_u64()?).ok()?,
                        code: u8::try_from(f["code"].as_u64()?).ok()?,
                    })
                })();
                j.start = JournalStart {
                    nature: s(&v["nature"]),
                    file_name: s(&e["file_name"]),
                    file_size: e["file_size"].as_u64().unwrap_or(0),
                    file_sha256: s(&e["file_sha256"]),
                    manifest_id: s(&e["manifest_id"]),
                    tag: s(&e["tag"]),
                    chunk_count: e["chunk_count"].as_u64().unwrap_or(0),
                    format,
                    experimental: f["experimental_code"].as_bool().unwrap_or(false),
                    epsilon: e["epsilon"].as_f64(),
                    rho: e["rho"].as_f64(),
                    window: as_u32(&e["window"]),
                    single_pass: e["single_pass"].as_bool().unwrap_or(false),
                    initial_counter: as_u32(&e["initial_counter"]),
                    hold: as_u32(&v["hold"]),
                    refresh_hz: v["refresh_hz"].as_f64(),
                    blocks: e["capacity"]["blocks"].as_u64(),
                    data_symbols: e["capacity"]["data_symbols"].as_u64(),
                    program: e["program"]["text"].as_str().map(str::to_string),
                };
                start_seen = true;
            }
            Some("state") => {
                let (Some(seq), Some(counter)) = (v["seq"].as_u64(), as_u32(&v["counter"])) else {
                    j.lines_unreadable += 1;
                    continue;
                };
                let counts = (|| {
                    Some([
                        as_u32(&v["manifest_blocks"])?,
                        as_u32(&v["data_blocks"])?,
                        as_u32(&v["catchup_blocks"])?,
                        as_u32(&v["padding_blocks"])?,
                        as_u32(&v["data_symbols"])?,
                    ])
                })();
                j.states.insert(
                    counter,
                    JournalState {
                        seq,
                        tour: v["tour"].as_u64(),
                        window: as_u32(&v["window"]),
                        refreshes_est: v["refreshes_est"].as_u64(),
                        prolonged: v["prolonged"].as_bool().unwrap_or(false),
                        truncated: v["truncated"].as_bool().unwrap_or(false),
                        counts,
                        sha256: v["sha256"].as_str().map(str::to_string),
                        kind: match (v["cell"].as_u64(), v["code"].as_u64()) {
                            (Some(c), Some(k)) => u8::try_from(c).ok().zip(u8::try_from(k).ok()),
                            _ => None,
                        },
                    },
                );
            }
            Some("end") => j.has_end = true,
            _ => {}
        }
    }
    if !start_seen {
        return Err(format!("journal {} : aucune ligne start", path.display()));
    }
    Ok(j)
}

/// Index `states.jsonl` du chemin hors écran de l'émetteur : compteur → SHA-256 de l'image.
pub fn read_offscreen_index(path: &Path) -> Res<BTreeMap<u32, String>> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{} : {e}", path.display()))?;
    let mut out = BTreeMap::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let v: serde_json::Value =
            serde_json::from_str(line).map_err(|e| format!("{} : {e}", path.display()))?;
        if let (Some(c), Some(s)) = (as_u32(&v["counter"]), v["sha256"].as_str()) {
            out.insert(c, s.to_string());
        }
    }
    Ok(out)
}

/// Options de l'émetteur données sur la ligne de commande (prioritaires sur le journal, avec
/// avertissement si elles le contredisent).
#[derive(Clone, Debug, Default)]
pub struct TxOverrides {
    pub code: Option<u8>,
    pub hold: Option<u32>,
    pub epsilon: Option<f64>,
    pub rho: Option<f64>,
    pub window: Option<u32>,
    pub module: Option<u8>,
    pub cell: Option<u8>,
    pub screen: Option<(u16, u16)>,
    pub initial_counter: Option<u32>,
    pub single_pass: bool,
    pub experimental_codes: bool,
    pub refresh_hz: Option<f64>,
    /// Programme d'une session mêlée (`--program`, grammaire de `vorqalux-tx send`).
    pub program: Option<String>,
}

/// Réglages retenus de l'émission.
#[derive(Clone, Debug)]
pub struct TxSettings {
    pub format: Ff1Format,
    pub codes: Ff1CodeSet,
    pub epsilon: f64,
    pub rho: f64,
    /// Fenêtre demandée (`None` : automatique, comme l'émetteur).
    pub window: Option<u32>,
    pub single_pass: bool,
    pub initial_counter: u32,
    pub hold: u32,
    pub refresh_hz: f64,
    /// Programme d'une session MÊLÉE (au moins deux types) ; `None` à un type (un programme à
    /// un seul type est ramené à son format, comme l'émetteur).
    pub program: Option<Ff1Program>,
    /// Provenance et avertissements (texte du résumé).
    pub notes: Vec<String>,
}

impl TxSettings {
    /// Réglages : journal d'abord, options ensuite (contradiction signalée), défauts de
    /// l'émetteur enfin (`fast_args.rs` : code 1, tenue 8, ε 0,10, ρ 0, M 20, c 2, 3200 × 2000,
    /// fenêtre automatique, carrousel continu). Le compteur initial est exigé (journal ou option).
    pub fn resolve(j: Option<&Journal>, o: &TxOverrides) -> Res<TxSettings> {
        let st = j.map(|j| &j.start);
        let mut notes = Vec::new();
        let jf = st.and_then(|s| s.format);
        macro_rules! pick {
            ($name:literal, $opt:expr, $jv:expr, $def:expr) => {{
                let (o, jv) = ($opt, $jv);
                match (o, jv) {
                    (Some(a), Some(b)) => {
                        if a != b {
                            notes.push(format!(
                                "AVERTISSEMENT : {} = {:?} (option) contredit le journal ({:?}) : l'option est retenue",
                                $name, a, b
                            ));
                        }
                        a
                    }
                    (Some(a), None) => a,
                    (None, Some(b)) => b,
                    (None, None) => $def,
                }
            }};
        }
        let (w, h) = pick!(
            "écran",
            o.screen,
            jf.map(|f| (f.width, f.height)),
            (3200u16, 2000u16)
        );
        let module = pick!("--module", o.module, jf.map(|f| f.module), 20u8);
        let text = pick!(
            "--program",
            o.program.clone().map(Some),
            st.map(|s| s.program.clone()),
            None
        );
        let program = match &text {
            Some(t) => {
                if o.code.is_some() || o.cell.is_some() {
                    return Err(
                        "--program s'exclut avec --code et --cell (chaque type porte sa cellule et son code)"
                            .into(),
                    );
                }
                Some(
                    Ff1Program::parse(t, Ff1CodeSet::WithExperimental)
                        .map_err(|e| format!("programme {t:?} : {e}"))?,
                )
            }
            None => None,
        };
        let format = match &program {
            Some(p) => p.formats(w, h, module)[0],
            None => Ff1Format {
                width: w,
                height: h,
                module,
                cell_px: pick!("--cell", o.cell, jf.map(|f| f.cell_px), 2u8),
                code: pick!("--code", o.code, jf.map(|f| f.code), 1u8),
            },
        };
        let experimental = o.experimental_codes
            || st.is_some_and(|s| s.experimental)
            || format.code > 3
            || program
                .as_ref()
                .is_some_and(|p| p.types().any(|t| t.code > 3));
        let codes = if experimental {
            Ff1CodeSet::WithExperimental
        } else {
            Ff1CodeSet::Decided
        };
        let initial_counter = match pick!(
            "--initial-counter",
            o.initial_counter.map(Some),
            st.map(|s| s.initial_counter),
            None
        ) {
            Some(c) => c,
            None => {
                return Err("compteur initial inconnu : --txlog (ligne start) ou --initial-counter exigé (l'émetteur le tire au hasard à chaque démarrage)".into())
            }
        };
        let single_pass = o.single_pass || st.is_some_and(|s| s.single_pass);
        let window = pick!("--window", o.window.map(Some), st.map(|s| s.window), None);
        Ok(TxSettings {
            format,
            codes,
            epsilon: pick!("--epsilon", o.epsilon, st.and_then(|s| s.epsilon), 0.10),
            rho: pick!("--rho", o.rho, st.and_then(|s| s.rho), 0.0),
            window,
            single_pass,
            initial_counter,
            hold: pick!("--hold", o.hold, st.and_then(|s| s.hold), 8u32),
            refresh_hz: pick!("--hz", o.refresh_hz, st.and_then(|s| s.refresh_hz), 120.0),
            // Programme analysé dans le jeu complet ; le jeu de la session (`codes`) est celui
            // qui sert au producteur et aux géométries.
            program: program
                .filter(Ff1Program::is_mixed)
                .map(|p| Ff1Program::new(p.entries(), codes))
                .transpose()
                .map_err(|e| format!("programme : {e}"))?,
            notes,
        })
    }

    /// Réglages du carrousel (règle de `fast_args::fast_config`, fenêtre de `window_for`).
    pub fn fast_config(&self, chunk_count: u32) -> FastConfig {
        FastConfig {
            epsilon_ppm: (self.epsilon * 1e6).round() as u32,
            window: self.window.unwrap_or(if chunk_count <= MAX_FAST_WINDOW {
                MAX_FAST_WINDOW
            } else {
                DEFAULT_FAST_WINDOW
            }),
            catchup_permille: (self.rho * 1000.0).round() as u32,
            max_tours: if self.single_pass { Some(1) } else { None },
        }
    }

    /// Cadence nominale (états par seconde).
    pub fn states_per_s(&self) -> f64 {
        self.refresh_hz / f64::from(self.hold.max(1))
    }
}

/// Composition d'un état (comme `fast_prod::BlockCounts`) : manifeste, données, rattrapage,
/// bourrage, symboles.
pub fn block_counts(specs: &[BlockSpec]) -> [u32; 5] {
    let mut c = [0u32; 5];
    for s in specs {
        match s {
            BlockSpec::ManifestAndData(g) => {
                c[0] += 1;
                c[4] += g.map_or(0, |g| g.count);
            }
            BlockSpec::Data(g) => {
                if g.catchup {
                    c[2] += 1;
                } else {
                    c[1] += 1;
                }
                c[4] += g.count;
            }
            BlockSpec::Padding => c[3] += 1,
        }
    }
    c
}

/// État régénéré.
#[derive(Clone, Debug)]
pub struct RefState {
    pub seq: u64,
    pub counter: u32,
    /// Indice du type de l'état dans le programme (0 à un type).
    pub kind: usize,
    pub tour: u64,
    pub window: u32,
    pub counts: [u32; 5],
    /// SHA-256 de l'image régénérée.
    pub sha256: String,
    /// Bits affichés des cellules de données (ordre ligne-major), un bit par cellule.
    pub bits: Vec<u64>,
    /// Charges des blocs (pour juger les charges décodées par le produit).
    pub payloads: Vec<Vec<u8>>,
    /// Contrôle flux ↔ image fait sur cet état (`Some(identiques)`).
    pub stream_check: Option<bool>,
}

impl RefState {
    /// Bit de la cellule de données `i`.
    #[inline]
    pub fn bit(&self, i: usize) -> u8 {
        ((self.bits[i >> 6] >> (i & 63)) & 1) as u8
    }
}

/// Identité de l'émission régénérée.
#[derive(Clone, Debug)]
pub struct RefIdentity {
    pub file_name: String,
    pub file_size: u64,
    pub file_sha256: String,
    pub manifest_id: String,
    pub tag: [u8; 8],
    pub chunk_count: u32,
    pub window: u32,
    pub blocks: usize,
    pub data_symbols: usize,
}

/// Régénérateur d'états (avance seulement ; états gardés, bits compactés).
pub struct Reference {
    pub settings: TxSettings,
    pub identity: RefIdentity,
    /// Géométrie du premier type (seule géométrie à un type).
    pub geo: Arc<Ff1Geometry>,
    /// Géométrie de chaque type (ordre du programme ; π partagée par cellule).
    geos: Vec<Arc<Ff1Geometry>>,
    producer: Ff1StateProducer,
    renderer: Ff1Renderer,
    /// Positions des cellules de données de chaque type (partagées par cellule).
    positions: Vec<Arc<Vec<(u32, u32)>>>,
    states: BTreeMap<u64, RefState>,
    next_seq: u64,
    max_seq: u64,
    /// Durée totale de régénération (ms).
    pub regen_ms: f64,
    /// Pixels de cellules ni noirs ni blancs rencontrés (doit rester 0).
    pub odd_pixels: u64,
}

impl Reference {
    /// Ouvre la session du fichier (même préparation que l'émetteur) et le producteur.
    /// `max_seq` : dernier rang à régénérer au plus (journal : dernier rang journalisé).
    pub fn open(file: &Path, settings: TxSettings, max_seq: Option<u64>) -> Res<Reference> {
        let session = TxSession::open(
            file,
            &TxConfig {
                policy: PolicyChoice::P0Carousel,
                ..TxConfig::default()
            },
            &mut |_, _| {},
            &AtomicBool::new(false),
        )
        .map_err(|e| format!("{} : {e}", file.display()))?;
        let m = session.manifest().clone();
        let manifest_id = hex(session.manifest_id());
        let config = settings.fast_config(m.chunk_count);
        let f = settings.format;
        let (producer, geos) = match &settings.program {
            // Session mêlée : producteur à programme, une géométrie par type (cache du
            // récepteur : π partagée par cellule).
            Some(p) => {
                let producer = Ff1StateProducer::with_program(
                    session,
                    p,
                    f.width,
                    f.height,
                    f.module,
                    config,
                    settings.initial_counter,
                )
                .map_err(|e| format!("producteur d'états FF1 (programme {p}) : {e}"))?;
                let mut cache = Ff1GeometryCache::new(settings.codes, MAX_TYPES);
                let geos = p
                    .formats(f.width, f.height, f.module)
                    .into_iter()
                    .map(|g| {
                        cache
                            .get(g)
                            .map_err(|e| format!("géométrie FF1 {g:?} : {e}"))
                    })
                    .collect::<Res<Vec<_>>>()?;
                (producer, geos)
            }
            None => {
                let producer = Ff1StateProducer::new(
                    session,
                    f,
                    settings.codes,
                    config,
                    settings.initial_counter,
                )
                .map_err(|e| format!("producteur d'états FF1 : {e}"))?;
                let geo = Arc::new(
                    Ff1Geometry::new_in(f, settings.codes)
                        .map_err(|e| format!("géométrie FF1 : {e}"))?,
                );
                (producer, vec![geo])
            }
        };
        let geo = Arc::clone(&geos[0]);
        let tag = producer.tag();
        let mut renderer = Ff1Renderer::new_typed(geos.clone(), producer.flags(), tag)
            .map_err(|e| format!("rendu FF1 : {e}"))?;
        renderer.set_parallel(true);
        let mut positions: Vec<Arc<Vec<(u32, u32)>>> = Vec::with_capacity(geos.len());
        for (i, g) in geos.iter().enumerate() {
            let shared = geos[..i]
                .iter()
                .position(|h| h.grid == g.grid)
                .map(|j| Arc::clone(&positions[j]));
            positions.push(shared.unwrap_or_else(|| Arc::new(g.grid.data_cell_positions())));
        }
        let cap = geo.capacity;
        let identity = RefIdentity {
            file_name: m.name.clone(),
            file_size: m.file_size,
            file_sha256: hex(&m.file_sha256),
            manifest_id,
            tag,
            chunk_count: m.chunk_count,
            window: config.window,
            blocks: cap.blocks,
            data_symbols: cap.data_symbols,
        };
        Ok(Reference {
            positions,
            settings,
            identity,
            geo,
            geos,
            producer,
            renderer,
            states: BTreeMap::new(),
            next_seq: 0,
            max_seq: max_seq.unwrap_or(MAX_STATES_WITHOUT_JOURNAL),
            regen_ms: 0.0,
            odd_pixels: 0,
        })
    }

    /// Géométrie du type `kind` (premier type si hors bornes).
    pub fn geo_of(&self, kind: usize) -> &Arc<Ff1Geometry> {
        self.geos.get(kind).unwrap_or(&self.geo)
    }

    /// Nombre de types (1 à un type).
    pub fn kinds(&self) -> usize {
        self.geos.len()
    }

    /// Étiquette `c<cellule>:<code>` du type `kind`.
    pub fn kind_label(&self, kind: usize) -> String {
        let f = self.geo_of(kind).format;
        format!("c{}:{}", f.cell_px, f.code)
    }

    /// Rang d'émission du compteur `counter` (compteur du bandeau = compteur initial + rang).
    pub fn seq_of(&self, counter: u32) -> u64 {
        u64::from(counter.wrapping_sub(self.settings.initial_counter))
    }

    /// États régénérés jusqu'ici.
    pub fn generated(&self) -> impl Iterator<Item = &RefState> {
        self.states.values()
    }

    /// État affiché sous le compteur `counter` (régénéré au besoin) ; `None` s'il est hors de
    /// l'émission (rang au-delà du dernier état journalisé, ou fin d'un tour unique).
    pub fn state(&mut self, counter: u32) -> Res<Option<&RefState>> {
        let seq = self.seq_of(counter);
        if seq > self.max_seq {
            return Ok(None);
        }
        while self.next_seq <= seq {
            if !self.generate_next()? {
                return Ok(None);
            }
        }
        Ok(self.states.get(&seq))
    }

    /// État déjà régénéré sous le compteur `counter` (sans régénérer).
    pub fn get(&self, counter: u32) -> Option<&RefState> {
        self.states
            .get(&self.seq_of(counter))
            .filter(|s| s.counter == counter)
    }

    fn generate_next(&mut self) -> Res<bool> {
        let t0 = std::time::Instant::now();
        let carousel = self.producer.carousel();
        if carousel.finished() {
            return Ok(false);
        }
        let (tour, window) = (carousel.tour(), carousel.current_window());
        let seq = self.next_seq;
        let st = self
            .producer
            .next_state()
            .map_err(|e| format!("régénération de l'état {seq} : {e}"))?;
        let counter = st.counter;
        let kind = st.kind;
        let counts = block_counts(st.specs);
        let payloads: Vec<Vec<u8>> = st.payloads.to_vec();
        let refs: Vec<&[u8]> = payloads.iter().map(Vec::as_slice).collect();
        let img = self
            .renderer
            .render_typed(kind, counter, &refs)
            .map_err(|e| format!("rendu de l'état {seq} : {e}"))?;
        let sha256 = hex(&vq_content::sha256(img));
        let g = self
            .geos
            .get(kind)
            .ok_or("type de l'état hors du programme")?
            .grid;
        let positions = &self.positions[kind];
        let w = usize::from(self.settings.format.width);
        let c = g.cell_px as usize;
        let mut bits = vec![0u64; positions.len().div_ceil(64)];
        let mut odd = 0u64;
        for (i, &(cx, cy)) in positions.iter().enumerate() {
            let px = img[(g.y0 as usize + cy as usize * c) * w + g.x0 as usize + cx as usize * c];
            if px == 255 {
                bits[i >> 6] |= 1 << (i & 63);
            } else if px != 0 {
                odd += 1;
            }
        }
        self.odd_pixels += odd;
        let mut rs = RefState {
            seq,
            counter,
            kind,
            tour,
            window,
            counts,
            sha256,
            bits,
            payloads,
            stream_check: None,
        };
        if seq < STREAM_CHECKS {
            rs.stream_check = Some(self.stream_matches(&rs));
        }
        self.states.insert(seq, rs);
        self.next_seq += 1;
        self.regen_ms += t0.elapsed().as_secs_f64() * 1e3;
        Ok(true)
    }

    /// Contrôle indépendant de la relecture de l'image : flux recalculé (charges codées par
    /// `BlockCodec::encode`, bits de bourrage, π⁻¹) égal aux bits relus dans l'image.
    fn stream_matches(&self, rs: &RefState) -> bool {
        let geo = self.geo_of(rs.kind);
        let cap = geo.capacity;
        let tag = self.identity.tag;
        let mut stream = Vec::with_capacity(cap.data_cells);
        for (j, p) in rs.payloads.iter().enumerate() {
            match geo
                .codec
                .encode(p, scramble_seed(&tag, rs.counter, j as u16))
            {
                Ok(e) => stream.extend_from_slice(&e),
                Err(_) => return false,
            }
        }
        stream.extend(geo.padding_bits(&tag, rs.counter));
        if stream.len() != cap.data_cells {
            return false;
        }
        geo.inverse()
            .iter()
            .enumerate()
            .all(|(cell, &i)| stream[i as usize] == rs.bit(cell))
    }
}
