//! Décodage d'un état FF1 assemblé (ADR 0012 D3, D4) : LLR aveugles appris sur les cellules
//! connues (pilotes ET bits de bourrage), π⁻¹, débrouillage et `BlockCodec` par lots de 16, charges
//! vérifiées par CRC32C. Un bloc perdu est un effacement signalé (raison comptée), jamais une
//! charge fausse : seule une charge dont le syndrome est nul ET le CRC juste ET l'en-tête de bloc
//! bien formé est rendue.
//!
//! Étalonnage retenu par le lot L1 (`research/reports/FF1_L1_rejeu.md` §10) : histogramme de 64 cases,
//! zones 2 × 2, fenêtre causale de 8 états, tables par nombre d'observations, sur la MOYENNE des
//! observations ([`crate::assemble::Combine::Mean`]) : [`l1_pilot_config`]. Un état dont les
//! cellules de référence s'accordent mal avec les niveaux émis (moins de
//! [`MIN_REFERENCE_AGREEMENT`] : état lu sous une mauvaise identité) est retiré de la fenêtre.
//! Chaque état décodé porte la session de son décodeur ([`StateDecoded::session`]).

use std::sync::Arc;

#[cfg(feature = "rayon")]
use rayon::prelude::*;
use vq_softfec::{BlockBatchScratch, BlockCodec, DecodeError, DecodeReport, IntMinSum, BATCH};

use super::banner::Ff1Header;
use super::geometry::Ff1Geometry;
use super::neighbor::{NeighborEqConfig, NeighborEqualizer};
use super::packet::{BlockHeader, BlockView};
use super::program::MAX_TYPES;
use super::scramble_seed;
use crate::assemble::AssembledState;
use crate::calib::pilots::{PilotCalibrator, PilotConfig, PilotModel, PilotReport};
use crate::chrono::Chrono;

/// Réglages de l'étalonnage gelés par le lot L1 : a-hist64x2-w8.
pub fn l1_pilot_config() -> PilotConfig {
    PilotConfig {
        model: PilotModel::Hist { bins: 64 },
        rx: 2,
        ry: 2,
        window: 8,
    }
}

/// Bloc décodé (charge vérifiée par CRC, en-tête de bloc bien formé).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedBlock {
    /// Rang du bloc dans l'état.
    pub index: usize,
    /// En-tête de bloc.
    pub header: BlockHeader,
    /// Charge complète (`8 + 256·m` octets ; lire avec [`BlockView::parse`]).
    pub payload: Vec<u8>,
    /// Itérations du décodeur.
    pub iterations: u32,
}

impl DecodedBlock {
    /// Vue de la charge (symboles, manifeste).
    pub fn view(&self, m: usize) -> Option<BlockView<'_>> {
        BlockView::parse(&self.payload, m).ok()
    }
}

/// Compte rendu d'un état.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StateReport {
    /// Compteur d'état.
    pub counter: u32,
    /// Époque du récepteur.
    pub epoch: u32,
    /// Images ayant contribué.
    pub frames: usize,
    /// Cellules de données observées au moins une fois.
    pub observed_cells: usize,
    /// Cellules de données de l'état.
    pub data_cells: usize,
    /// Cellules de référence observées dans l'état (pilotes et bourrage).
    pub reference_cells: usize,
    /// Blocs de l'état.
    pub blocks: usize,
    /// Blocs décodés (charge rendue).
    pub decoded: usize,
    /// Perdus : non-convergence.
    pub lost_not_converged: usize,
    /// Perdus : CRC faux après convergence.
    pub lost_crc: usize,
    /// Perdus : bloc entièrement effacé (aucune cellule observée).
    pub lost_erased: usize,
    /// Rejetés après CRC juste : en-tête de bloc mal formé (erreur de l'émetteur).
    pub rejected_header: usize,
    /// Itérations cumulées (blocs tentés).
    pub iterations: u64,
    /// Itérations maximales d'un bloc.
    pub iterations_max: u32,
    /// Durée de l'étalonnage (ms), égaliseur à voisinage compris quand il est activé.
    pub calib_ms: f64,
    /// Durée de l'égaliseur à voisinage (ms, comprise dans `calib_ms` ; 0 s'il est coupé).
    pub neighbor_ms: f64,
    /// Zones de l'égaliseur à voisinage laissées à l'identité (0 s'il est coupé).
    pub neighbor_identity_zones: usize,
    /// Durée de π⁻¹ et du débrouillage (ms).
    pub deinterleave_ms: f64,
    /// Durée du décodage LDPC (ms, mur).
    pub decode_ms: f64,
    /// Cellules de référence (pilotes et bourrage) dont la décision dure égale le niveau émis.
    pub reference_agreeing: usize,
    /// État écarté de la fenêtre d'étalonnage des états suivants (accord des références sous
    /// [`MIN_REFERENCE_AGREEMENT`] : état observé sous une mauvaise identité).
    pub calibration_excluded: bool,
}

/// Accord minimal des cellules de référence (fraction des décisions dures égales au niveau
/// émis) pour qu'un état entre dans la fenêtre d'étalonnage des suivants. Un état lu sous une
/// mauvaise identité (étiquette, compteur) donne ≈ 0,5 ; le pire état réel rejoué en binaire
/// 2 px (A-d1, `LAB_seance1` §9.2 : 8,5 % d'erreur symbole) en est loin.
pub const MIN_REFERENCE_AGREEMENT: f64 = 0.75;

impl StateReport {
    /// Blocs perdus (toutes raisons).
    pub fn lost(&self) -> usize {
        self.blocks - self.decoded
    }

    /// Itérations moyennes par bloc tenté.
    pub fn mean_iterations(&self) -> f64 {
        let tried = self.blocks - self.lost_erased;
        self.iterations as f64 / tried.max(1) as f64
    }
}

/// Résultat d'un état : compte rendu et blocs décodés.
#[derive(Clone, Debug)]
pub struct StateDecoded {
    /// Session sous laquelle l'état a été décodé (format, drapeaux, étiquette du décodeur ;
    /// `counter` = compteur de l'état) : l'ingestion (lot L4, `ingest_symbol(tag, …)`) lit
    /// l'étiquette ICI, jamais la session courante du récepteur, qui a pu changer entre-temps.
    pub session: Ff1Header,
    /// Compte rendu.
    pub report: StateReport,
    /// Diagnostic de l'étalonnage.
    pub calib: PilotReport,
    /// Blocs décodés, par rang croissant.
    pub blocks: Vec<DecodedBlock>,
}

/// Remet les LLR des cellules de données (ordre de la grille) dans l'ordre du flux :
/// `out[i] = llr[π[i]]` pour `i < used`.
pub fn deinterleave(llr_cells: &[i8], perm: &[u32], used: usize, out: &mut Vec<i8>) {
    out.clear();
    out.extend(
        perm[..used.min(perm.len())]
            .iter()
            .map(|&p| llr_cells.get(p as usize).copied().unwrap_or(0)),
    );
}

/// Décode les `seeds.len()` blocs consécutifs de `stream` (`n` LLR chacun) par lots de
/// [`BATCH`], en parallèle (séquentiel sur un fil en mode [`crate::par::serial_scope`], ou sans
/// la feature `rayon`) ; rend (charges, issues). Les charges des blocs en échec sont à 0.
pub fn decode_blocks(
    codec: &BlockCodec,
    stream: &[i8],
    seeds: &[u64],
) -> (Vec<u8>, Vec<Result<DecodeReport, DecodeError>>) {
    #[cfg(feature = "rayon")]
    if !crate::par::is_serial() {
        return decode_blocks_parallel(codec, stream, seeds);
    }
    let (mut out, mut res) = (Vec::new(), Vec::new());
    let mut scratch = BlockBatchScratch::for_codec(codec);
    decode_blocks_serial(codec, stream, seeds, &mut scratch, &mut out, &mut res);
    (out, res)
}

/// [`decode_blocks`] en parallèle sur le pool `rayon` courant : mêmes lots de [`BATCH`] blocs,
/// donc mêmes issues que [`decode_blocks_serial`].
#[cfg(feature = "rayon")]
fn decode_blocks_parallel(
    codec: &BlockCodec,
    stream: &[i8],
    seeds: &[u64],
) -> (Vec<u8>, Vec<Result<DecodeReport, DecodeError>>) {
    let (n, p) = (codec.coded_bits(), codec.payload_len());
    let count = seeds.len().min(stream.len() / n);
    let mut out = vec![0u8; count * p];
    let mut res: Vec<Result<DecodeReport, DecodeError>> = vec![Err(DecodeError::Erased); count];
    out.par_chunks_mut(BATCH * p)
        .zip(res.par_chunks_mut(BATCH))
        .enumerate()
        .for_each_init(
            || BlockBatchScratch::for_codec(codec),
            |scratch, (b, (o, r))| {
                let first = b * BATCH;
                let k = r.len();
                let llrs: Vec<&[i8]> = (first..first + k)
                    .map(|j| &stream[j * n..(j + 1) * n])
                    .collect();
                if codec
                    .decode_batch_into(&llrs, &seeds[first..first + k], scratch, o, r)
                    .is_err()
                {
                    // Longueurs vérifiées ci-dessus : ne se produit pas ; tout est perdu.
                    r.iter_mut().for_each(|x| *x = Err(DecodeError::Erased));
                    o.fill(0);
                }
            },
        );
    (out, res)
}

/// Comme [`decode_blocks`], sur le fil appelant (aucun pool `rayon`), avec une mémoire de
/// travail réutilisée d'un état à l'autre : mêmes lots de [`BATCH`] blocs dans le même ordre,
/// donc exactement les mêmes issues (chaque bloc d'un lot a l'issue d'un décodage seul).
/// `out` et `res` sont redimensionnés.
pub fn decode_blocks_serial(
    codec: &BlockCodec,
    stream: &[i8],
    seeds: &[u64],
    scratch: &mut BlockBatchScratch,
    out: &mut Vec<u8>,
    res: &mut Vec<Result<DecodeReport, DecodeError>>,
) {
    let (n, p) = (codec.coded_bits(), codec.payload_len());
    let count = seeds.len().min(stream.len() / n);
    out.clear();
    out.resize(count * p, 0);
    res.clear();
    res.resize(count, Err(DecodeError::Erased));
    let mut llrs: Vec<&[i8]> = Vec::with_capacity(BATCH);
    for (b, (o, r)) in out
        .chunks_mut(BATCH * p)
        .zip(res.chunks_mut(BATCH))
        .enumerate()
    {
        let first = b * BATCH;
        let k = r.len();
        llrs.clear();
        llrs.extend((first..first + k).map(|j| &stream[j * n..(j + 1) * n]));
        if codec
            .decode_batch_into(&llrs, &seeds[first..first + k], scratch, o, r)
            .is_err()
        {
            r.iter_mut().for_each(|x| *x = Err(DecodeError::Erased));
            o.fill(0);
        }
    }
}

/// Mémoire et réglages d'un fil LDPC du pipeline temps réel : mémoire de travail des lots
/// gardée d'un état à l'autre (aucune allocation par lot), codecs à itérations plafonnées
/// construits une fois par format (dégradation graduée, ADR 0012 D6 (3)) : un par type d'une
/// session mêlée (révision FF1-H § 4.3), [`MAX_TYPES`] au plus, le moins récemment servi sort.
#[derive(Default)]
pub struct LdpcWorker {
    scratch: BlockBatchScratch,
    out: Vec<u8>,
    res: Vec<Result<DecodeReport, DecodeError>>,
    /// Du moins récemment servi au plus récent.
    capped: Vec<(super::Ff1Format, u32, BlockCodec)>,
}

impl LdpcWorker {
    /// Fil LDPC neuf.
    pub fn new() -> LdpcWorker {
        LdpcWorker::default()
    }

    /// Codecs plafonnés gardés (au plus [`MAX_TYPES`]).
    pub fn capped_codecs(&self) -> usize {
        self.capped.len()
    }

    /// Codec plafonné à `cap` itérations du format de `geo` : gardé, sinon construit (`None`
    /// si la construction échoue : le codec du format sert alors).
    fn capped_codec(&mut self, geo: &Ff1Geometry, cap: u32) -> Option<&BlockCodec> {
        let key = |e: &(super::Ff1Format, u32, BlockCodec)| e.0 == geo.format && e.1 == cap;
        if let Some(i) = self.capped.iter().position(key) {
            let e = self.capped.remove(i);
            self.capped.push(e);
        } else {
            let dec = IntMinSum {
                max_iter: cap,
                ..IntMinSum::default()
            };
            let c = BlockCodec::with_decoder(geo.codec.code().clone(), dec)?;
            if self.capped.len() >= MAX_TYPES {
                self.capped.remove(0);
            }
            self.capped.push((geo.format, cap, c));
        }
        self.capped.last().map(|e| &e.2)
    }
}

/// État étalonné, désentrelacé et prêt pour le LDPC ([`Ff1StateDecoder::prepare`]) : à
/// terminer sur n'importe quel fil ([`Self::finish`], [`Self::finish_with`]).
#[derive(Clone)]
pub struct PreparedState {
    geo: Arc<Ff1Geometry>,
    session: Ff1Header,
    report: StateReport,
    calib: PilotReport,
    stream: Vec<i8>,
    seeds: Vec<u64>,
    /// État incohérent avec la géométrie : entièrement perdu, aucun LDPC.
    erased: bool,
}

impl PreparedState {
    /// Session de l'état (format, drapeaux, étiquette, compteur).
    pub fn session(&self) -> &Ff1Header {
        &self.session
    }

    /// Compte rendu provisoire (étalonnage fait, LDPC pas encore).
    pub fn report(&self) -> &StateReport {
        &self.report
    }

    /// Termine avec le décodage LDPC parallèle de [`decode_blocks`] (pool `rayon` courant ; fil
    /// appelant sans la feature `rayon`) : chemin hors ligne de [`Ff1StateDecoder::decode`].
    pub fn finish(self) -> StateDecoded {
        if self.erased {
            return self.erased_state();
        }
        let t2 = Chrono::start();
        let (out, res) = decode_blocks(&self.geo.codec, &self.stream, &self.seeds);
        let decode_ms = t2.elapsed_ms();
        self.assemble(&out, &res, decode_ms)
    }

    /// Termine sur le fil appelant avec la mémoire de `worker` ; `max_iter` : plafond
    /// d'itérations (dégradation graduée), `None` = décodeur du format (50 itérations). Sans
    /// plafond, issues identiques à [`Self::finish`].
    pub fn finish_with(self, worker: &mut LdpcWorker, max_iter: Option<u32>) -> StateDecoded {
        if self.erased {
            return self.erased_state();
        }
        let t2 = Chrono::start();
        let mut out = std::mem::take(&mut worker.out);
        let mut res = std::mem::take(&mut worker.res);
        let mut scratch = std::mem::take(&mut worker.scratch);
        let codec = match max_iter {
            None => &self.geo.codec,
            Some(cap) => worker
                .capped_codec(&self.geo, cap)
                .unwrap_or(&self.geo.codec),
        };
        decode_blocks_serial(
            codec,
            &self.stream,
            &self.seeds,
            &mut scratch,
            &mut out,
            &mut res,
        );
        worker.scratch = scratch;
        let decode_ms = t2.elapsed_ms();
        let d = self.assemble(&out, &res, decode_ms);
        worker.out = out;
        worker.res = res;
        d
    }

    fn erased_state(self) -> StateDecoded {
        StateDecoded {
            session: self.session,
            report: self.report,
            calib: self.calib,
            blocks: Vec::new(),
        }
    }

    fn assemble(
        self,
        out: &[u8],
        res: &[Result<DecodeReport, DecodeError>],
        decode_ms: f64,
    ) -> StateDecoded {
        let mut report = self.report;
        report.decode_ms = decode_ms;
        let cap = self.geo.capacity;
        let p = self.geo.payload_len();
        let m = cap.symbols_per_block;
        let mut blocks = Vec::new();
        for (j, r) in res.iter().enumerate() {
            match r {
                Ok(d) => {
                    report.iterations += u64::from(d.iterations);
                    report.iterations_max = report.iterations_max.max(d.iterations);
                    let payload = &out[j * p..(j + 1) * p];
                    match BlockView::parse(payload, m) {
                        Ok(v) => {
                            report.decoded += 1;
                            blocks.push(DecodedBlock {
                                index: j,
                                header: v.header,
                                payload: payload.to_vec(),
                                iterations: d.iterations,
                            });
                        }
                        Err(_) => report.rejected_header += 1,
                    }
                }
                Err(DecodeError::NotConverged { iterations }) => {
                    report.lost_not_converged += 1;
                    report.iterations += u64::from(*iterations);
                    report.iterations_max = report.iterations_max.max(*iterations);
                }
                Err(DecodeError::CrcMismatch { iterations }) => {
                    report.lost_crc += 1;
                    report.iterations += u64::from(*iterations);
                    report.iterations_max = report.iterations_max.max(*iterations);
                }
                Err(DecodeError::Erased) | Err(DecodeError::InvalidLength { .. }) => {
                    report.lost_erased += 1
                }
            }
        }
        // Blocs que le flux ne couvre pas (ne se produit pas : longueurs dérivées de la
        // géométrie) : perdus.
        report.lost_erased += cap.blocks - res.len();
        StateDecoded {
            session: self.session,
            report,
            calib: self.calib,
            blocks,
        }
    }
}

/// Décodeur d'états d'une session (géométrie et étiquette fixées ; l'historique de
/// l'étalonnage court sur les états successifs, à recréer à chaque époque).
pub struct Ff1StateDecoder {
    geo: Arc<Ff1Geometry>,
    flags: u8,
    tag: [u8; 8],
    calibrator: PilotCalibrator,
    /// Égaliseur à voisinage avant l'étalonnage (lot L8c, EXPÉRIMENTAL ; `None` par défaut).
    neighbor: Option<NeighborEqualizer>,
    /// Position `(colonne, rangée)` de chaque cellule de données (calculée une fois).
    positions: Vec<(u32, u32)>,
}

impl Ff1StateDecoder {
    /// Décodeur de la session (`geo`, drapeaux `flags`, étiquette `tag`), étalonnage `cfg` ;
    /// `None` si `cfg` est invalide.
    pub fn new(
        geo: Arc<Ff1Geometry>,
        flags: u8,
        tag: [u8; 8],
        cfg: PilotConfig,
    ) -> Option<Ff1StateDecoder> {
        Some(Ff1StateDecoder {
            calibrator: PilotCalibrator::new(cfg)?,
            neighbor: None,
            positions: geo.grid.data_cell_positions(),
            geo,
            flags,
            tag,
        })
    }

    /// Active l'égaliseur à voisinage aveugle ([`super::neighbor`], EXPÉRIMENTAL) avant
    /// l'étalonnage, ou le coupe (`None`, défaut : décodage inchangé au bit près). `None` si les
    /// réglages sont invalides. La fenêtre de l'égaliseur part de zéro.
    pub fn with_neighbor_eq(mut self, cfg: Option<NeighborEqConfig>) -> Option<Ff1StateDecoder> {
        self.neighbor = match cfg {
            Some(c) => Some(NeighborEqualizer::new(c)?),
            None => None,
        };
        Some(self)
    }

    /// Égaliseur à voisinage (poids du dernier état), s'il est activé.
    pub fn neighbor_eq(&self) -> Option<&NeighborEqualizer> {
        self.neighbor.as_ref()
    }

    /// Géométrie.
    pub fn geometry(&self) -> &Arc<Ff1Geometry> {
        &self.geo
    }

    /// Octets des positions des cellules de données (`8·D`, autant que la π de la géométrie ;
    /// voir [`super::receiver::SESSION_POSITIONS_BYTES_BOUND`]).
    pub fn positions_bytes(&self) -> usize {
        self.positions.len() * std::mem::size_of::<(u32, u32)>()
    }

    /// Session de l'état `counter` (celle que porte [`StateDecoded::session`]).
    pub fn session(&self, counter: u32) -> Ff1Header {
        Ff1Header {
            format: self.geo.format,
            flags: self.flags,
            counter,
            tag: self.tag,
        }
    }

    /// États dans la fenêtre d'étalonnage.
    pub fn calibration_window(&self) -> usize {
        self.calibrator.window_len()
    }

    /// Décode l'état assemblé `st` (compteur `st.state`). Un état incohérent avec la géométrie
    /// (grille différente) est rendu entièrement perdu (effacé), sans panique. Équivaut à
    /// [`Self::prepare`] puis [`PreparedState::finish`].
    pub fn decode(&mut self, st: &AssembledState, epoch: u32) -> StateDecoded {
        self.prepare(st, epoch).finish()
    }

    /// Étalonnage (séquentiel : la fenêtre d'étalonnage court sur les états successifs), π⁻¹,
    /// débrouillage préparé ; le LDPC reste à faire ([`PreparedState::finish`] ou
    /// [`PreparedState::finish_with`], sur n'importe quel fil).
    pub fn prepare(&mut self, st: &AssembledState, epoch: u32) -> PreparedState {
        let geo = Arc::clone(&self.geo);
        self.prepare_in(&geo, st, epoch)
    }

    /// [`Self::prepare`] d'un état du type de `geo` (session mêlée, révision FF1-H § 4.3) :
    /// l'étalonnage et l'égaliseur à voisinage de CE décodeur (ceux de sa cellule, communs aux
    /// codes de la cellule), le code, le bourrage, π et la session de `geo`. Une géométrie d'une
    /// autre grille que celle du décodeur (autre cellule, autre écran) rend l'état effacé.
    pub fn prepare_in(
        &mut self,
        geo: &Arc<Ff1Geometry>,
        st: &AssembledState,
        epoch: u32,
    ) -> PreparedState {
        let cap = geo.capacity;
        let counter = st.state;
        let session = Ff1Header {
            format: geo.format,
            flags: self.flags,
            counter,
            tag: self.tag,
        };
        let mut report = StateReport {
            counter,
            epoch,
            frames: st.frames.len(),
            data_cells: cap.data_cells,
            blocks: cap.blocks,
            ..Default::default()
        };
        if st.grid != geo.grid || geo.grid != self.geo.grid || !st.is_consistent() {
            report.lost_erased = cap.blocks;
            return PreparedState {
                geo: Arc::clone(geo),
                session,
                report,
                calib: PilotReport::default(),
                stream: Vec::new(),
                seeds: Vec::new(),
                erased: true,
            };
        }
        report.observed_cells = st.observed();
        let t0 = Chrono::start();
        let known = geo.known_cells(&self.tag, counter);
        // Égaliseur à voisinage (option) : valeurs souples corrigées avant l'étalonnage, qui
        // reste celui du produit.
        let (llr, calib) = match self.neighbor.as_mut() {
            Some(eq) => {
                let tn = Chrono::start();
                let (eqst, nrep) = eq.equalize(st, &known, &self.positions);
                report.neighbor_ms = tn.elapsed_ms();
                report.neighbor_identity_zones = nrep.identity_zones;
                self.calibrator
                    .calibrate_with_known_at(eqst, &known, &self.positions)
            }
            None => self
                .calibrator
                .calibrate_with_known_at(st, &known, &self.positions),
        };
        report.reference_cells = calib.pilots_state;
        report.reference_agreeing = calib.agreeing_state;
        // Un état lu sous une mauvaise identité (niveaux attendus ≠ niveaux affichés) ne doit
        // pas étalonner les suivants, ni entrer dans les poids de l'égaliseur.
        if (calib.agreeing_state as f64) < MIN_REFERENCE_AGREEMENT * calib.pilots_state as f64 {
            report.calibration_excluded = self.calibrator.discard_last();
            if let Some(eq) = self.neighbor.as_mut() {
                eq.discard_last();
            }
        }
        let t1 = Chrono::start();
        let mut stream = Vec::with_capacity(geo.coded_bits());
        deinterleave(&llr, geo.perm(), geo.coded_bits(), &mut stream);
        let seeds: Vec<u64> = (0..cap.blocks)
            .map(|j| scramble_seed(&self.tag, counter, j as u16))
            .collect();
        let t2 = Chrono::start();
        report.calib_ms = t1.ms_since(&t0);
        report.deinterleave_ms = t2.ms_since(&t1);
        PreparedState {
            geo: Arc::clone(geo),
            session,
            report,
            calib,
            stream,
            seeds,
            erased: false,
        }
    }
}
