//! `ff1-labreplay ff1-edge` : ANALYSE SPATIALE RÉFÉRENCÉE d'une rafale FF1 (REJEU hors ligne,
//! pas un transfert) : cause de l'excès d'erreurs du bord gauche de l'écran (séance B).
//!
//! Même chaîne que `ff1-run` ([`crate::ff1run`]) : récepteur du PRODUIT (`Ff1Receiver`, réglages
//! de `vorqalux-lab fast-decode`, observations gardées) sur la capture, bits affichés régénérés par
//! [`crate::ff1ref`] à partir du fichier émis et du journal de l'émetteur. En plus, chaque image
//! est gardée (anneau de [`RING`] images) avec son homographie, recalculée comme le front du
//! produit (`Locator::detect`, `select_markers`, `Locator::fit` : identité contrôlée par le résidu
//! et l'échelle), ce qui permet de RÉÉCHANTILLONNER chaque observation exactement comme le produit
//! (centre de cellule + champ de décalages de l'observation, homographie, interpolation
//! bilinéaire, égaliseur local) : la reproduction est contrôlée cellule par cellule contre les
//! valeurs souples remises par le produit.
//!
//! Mesures (une par hypothèse du rapport `research/reports/FF1_bord_gauche.md`) :
//! - H1 optique : régression, par zone fine, de la valeur BRUTE (capteur) d'une cellule de
//!   données sur son bit et ceux de ses voisines (horizontales, verticales, diagonales) :
//!   gain, diaphonie horizontale et verticale (flou à l'échelle de la cellule), diaphonies
//!   gauche et droite séparées (asymétrie du flou), niveau noir,
//!   bruit résiduel ; largeur de transition 10–90 % des bords des règles latérales et des
//!   marqueurs (pixels capteur) ; échelle locale (pixels capteur par pixel écran) ;
//! - H2 géométrique : par zone de recalage, décalage sous-pixel (dx, dy) ajouté au champ du
//!   produit qui maximise la séparation des cellules à 0 et à 1 (critère de Fisher sur les
//!   valeurs brutes), puis erreur dure après rééchantillonnage au décalage optimal de chaque zone
//!   et égalisation du produit ; décalage du milieu des bords des règles par rapport à
//!   l'homographie ;
//! - H3 photométrique : niveaux bruts des cellules noires et blanches, saturation, par zone ;
//!   plateaux noir et blanc des bords des règles et des marqueurs ;
//! - H4 étalonnage : histogrammes des valeurs souples de l'état (moyenne des observations) par
//!   zone, bit et classe d'observations ; erreur dure au seuil 0,5 contre meilleur seuil local,
//!   information mutuelle locale contre table globale idéale ; REJEU EN COSET des codes FF1 avec
//!   des étalonnages par zones (aveugles : pilotes et bourrage seulement, comme le produit ;
//!   oracle : toutes les cellules de l'état, borne haute) ;
//! - H5 temporel : erreur dure des observations par classe (première image de l'état ou
//!   suivante, observation complète ou partielle) et par zone ; erreur par état au cours du temps ;
//! - H6 logiciel : erreur dure par colonne de cellules (résolution d'une cellule).
//!
//! ```text
//! ff1-labreplay ff1-edge --capture <jeu> --file <fichier émis> --txlog <journal> --out <dossier>
//!     [--frames a..b] [--every K] [--fine 32x20] [--shift-zones 16x10] [--shift-every K]
//!     [--shift-max 1.0] [--shift-step 0.25] [--shift-stride 2] [--codes 3,4,5,6]
//!     [--variants produit,aveugle:8x1,aveugle:8x5,oracle:2x2,oracle:8x5] [--no-decode]
//!     (préfixes de variante : recale+, isi-oracle+, isi-aveugle+, isi-aveugle-gauche+,
//!     isi-produit[:SPEC]+ (égaliseur du PRODUIT, `vq_fast::ff1::neighbor`, lot L8c, comparé au
//!     prototype isi-aveugle valeur par valeur : produit_prototype.csv ; SPEC facultatif =
//!     variante moins chère du produit, `NeighborEqConfig::from_spec` : zRXxRY, wN, kN, f32,
//!     séparés par « : », par exemple isi-produit:f32:k2+produit) ;
//!     pertes par tranche de la rafale dans variantes_tranches.csv, par état évalué dans
//!     variantes_etats.csv)
//!     [--experimental-codes]
//! ff1-labreplay ff1-edge-lab --capture <jeu lab-frame v2> [--capture …] --screen LxH --out <csv>
//! ```
//!
//! Garde-fous : un état dont l'erreur dure dépasse 30 % est écarté (compté) ; une observation dont
//! l'image a quitté l'anneau, ou dont l'homographie recalculée diffère de celle du produit, n'entre
//! pas dans les mesures brutes (comptée) ; l'écart de la reproduction est publié.

use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write as _;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use rayon::prelude::*;
use vq_fast::calib::pilots::{KnownCell, PilotCalibrator, PilotConfig, PilotModel};
use vq_fast::equalize::{Equalizer, PilotObs};
use vq_fast::ff1::decode::MIN_REFERENCE_AGREEMENT;
use vq_fast::ff1::front::select_markers;
use vq_fast::ff1::{
    cond_format, Ff1CodeSet, Ff1Geometry, Ff1Receiver, Ff1ReceiverConfig, NeighborEqConfig,
    NeighborEqualizer,
};
use vq_fast::front::{read_ramp, FrameGeometry, FrameInput, Locator, Sensor, StateObservation};
use vq_fast::{combine, AssembledState, CellGrid, Combine, FrameLayout};
use vq_softfec::{LdpcCode, LLR_SCALE};

use crate::eval::Gmi;
use crate::ff1ref::{read_journal, RefState, Reference, TxOverrides, TxSettings};
use crate::{decode_int, Res};

/// Images gardées pour le rééchantillonnage (un état est clos au plus quelques images après sa
/// dernière observation).
const RING: usize = 16;
/// Cases des histogrammes de valeurs souples sur `[−0,5 ; 1,5)` (comme a-hist64).
const NB: usize = 64;
/// Erreur dure au-delà de laquelle un état est écarté.
const STATE_MAX_BER: f64 = 0.30;
/// Valeur brute (codes capteur interpolés) comptée saturée en haut / en bas.
const SAT_HI: f32 = 250.0;
const SAT_LO: f32 = 3.0;
/// Colonnes de zones de la carte du diagnostic `ff1-run` (8 × 5).
const ZX8: u32 = 8;

fn bin(y: f32) -> usize {
    let t = (y + 0.5) / 2.0 * NB as f32;
    (t.floor().max(0.0) as usize).min(NB - 1)
}

fn parse_pair<T: std::str::FromStr>(s: &str, what: &str) -> Res<(T, T)> {
    let (a, b) = s
        .split_once(['x', 'X', '×'])
        .ok_or(format!("{what} {s} : forme AxB attendue"))?;
    match (a.parse(), b.parse()) {
        (Ok(a), Ok(b)) => Ok((a, b)),
        _ => Err(format!("{what} {s} : nombres attendus")),
    }
}

/// Transformation des valeurs souples de l'état avant l'étalonnage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Transform {
    /// Valeurs du produit.
    None,
    /// Observations rééchantillonnées au décalage local optimal (ORACLE : décalage choisi avec
    /// les bits affichés), puis moyennées.
    Recale,
    /// Égaliseur linéaire à voisinage par zone (8 × 5) : `b̂ = w0 + w1·s + w2·(sG + sD) +
    /// w3·(sH + sB)`, ajusté par moindres carrés sur TOUTES les cellules de l'état (oracle).
    IsiOracle,
    /// Idem, ajusté sur les seules cellules connues du récepteur (pilotes et bourrage du code),
    /// fenêtre causale de [`ISI_WINDOW`] états (aveugle, réalisable par le produit).
    IsiAveugle,
    /// Comme [`Transform::IsiAveugle`] (même apprentissage), mais appliqué SEULEMENT aux cellules
    /// des deux colonnes de zones de gauche (zx 0 et 1 sur 8) : part du gain qui revient au bord
    /// gauche (correction du lot L8b).
    IsiAveugleGauche,
    /// Égaliseur à voisinage aveugle du PRODUIT (`vq_fast::ff1::NeighborEqualizer`, lot L8c),
    /// mêmes réglages que [`Transform::IsiAveugle`] et mêmes cellules connues ; un état écarté
    /// par l'étalonnage sort aussi de sa fenêtre, comme dans `Ff1StateDecoder`. Le prototype
    /// [`Transform::IsiAveugle`] est recalculé sur la même piste (même retrait) et comparé
    /// valeur souple par valeur souple (au bit près).
    IsiProduit,
}

/// Colonnes de zones (sur [`ISI_ZONES`]`.0`) corrigées par [`Transform::IsiAveugleGauche`].
const ISI_LEFT_COLUMNS: usize = 2;
/// Tranches de la rafale (par ordre des états) pour la dispersion des pertes.
const SLICES: usize = 8;

/// États cumulés par l'égaliseur à voisinage aveugle.
const ISI_WINDOW: usize = 8;
/// Zones de l'égaliseur à voisinage.
const ISI_ZONES: (u32, u32) = (8, 5);

/// Étalonnage évalué au rejeu.
#[derive(Clone, Debug)]
struct Variant {
    name: String,
    transform: Transform,
    /// Réglages de l'égaliseur du produit ([`Transform::IsiProduit`]).
    neq: NeighborEqConfig,
    /// Oracle : table apprise sur TOUTES les cellules de l'état (bits affichés), fenêtre 1.
    oracle: bool,
    cfg: PilotConfig,
}

fn parse_variant(full: &str) -> Res<Variant> {
    // [transformation+]étalonnage
    let (transform, s) = match full.split_once('+') {
        Some(("recale", r)) => (Transform::Recale, r),
        Some(("isi-oracle", r)) => (Transform::IsiOracle, r),
        Some(("isi-aveugle", r)) => (Transform::IsiAveugle, r),
        Some(("isi-aveugle-gauche", r)) => (Transform::IsiAveugleGauche, r),
        Some((t, r)) if t == "isi-produit" || t.starts_with("isi-produit:") => {
            (Transform::IsiProduit, r)
        }
        Some((t, _)) => {
            return Err(format!(
                "transformation {t} inconnue (recale, isi-oracle, isi-aveugle, isi-aveugle-gauche, \
                 isi-produit)"
            ))
        }
        None => (Transform::None, full),
    };
    let neq = match full.split_once('+') {
        Some((t, _)) if transform == Transform::IsiProduit => {
            NeighborEqConfig::from_spec(t.strip_prefix("isi-produit").unwrap_or(""))
                .map_err(|e| format!("variante {full} : {e}"))?
        }
        _ => product_eq_config(),
    };
    if s == "produit" {
        return Ok(Variant {
            name: full.into(),
            transform,
            neq,
            oracle: false,
            cfg: vq_fast::ff1::decode::l1_pilot_config(),
        });
    }
    // aveugle:RXxRY[:W] | oracle:RXxRY
    let mut it = s.split(':');
    let kind = it.next().unwrap_or("");
    let (rx, ry): (u32, u32) = parse_pair(it.next().ok_or(format!("variante {s}"))?, "variante")?;
    let w: usize = match it.next() {
        Some(x) => x.parse().map_err(|e| format!("variante {s} : {e}"))?,
        None => 8,
    };
    let oracle = match kind {
        "aveugle" => false,
        "oracle" => true,
        _ => {
            return Err(format!(
                "variante {s} : aveugle:RXxRY[:W] ou oracle:RXxRY attendu"
            ))
        }
    };
    let cfg = PilotConfig {
        model: PilotModel::Hist { bins: 64 },
        rx,
        ry,
        window: if oracle { 1 } else { w },
    };
    if !cfg.is_valid() {
        return Err(format!("variante {s} : réglages invalides"));
    }
    Ok(Variant {
        name: full.into(),
        transform,
        neq,
        oracle,
        cfg,
    })
}

struct Opts {
    capture: PathBuf,
    file: PathBuf,
    txlog: Option<PathBuf>,
    out: PathBuf,
    over: TxOverrides,
    frames: (u64, u64),
    every: u64,
    fine: (u32, u32),
    shift_zones: (u32, u32),
    shift_every: u64,
    shift_max: f64,
    shift_step: f64,
    shift_stride: u32,
    codes: Vec<u8>,
    variants: Vec<Variant>,
    decode: bool,
}

fn parse(a: &[String]) -> Res<Opts> {
    let mut o = Opts {
        capture: PathBuf::new(),
        file: PathBuf::new(),
        txlog: None,
        out: PathBuf::new(),
        over: TxOverrides::default(),
        frames: (0, u64::MAX),
        every: 1,
        fine: (32, 20),
        shift_zones: (16, 10),
        shift_every: 1,
        shift_max: 1.0,
        shift_step: 0.25,
        shift_stride: 2,
        codes: vec![3, 4, 5, 6],
        variants: Vec::new(),
        decode: true,
    };
    let mut variants =
        "produit,aveugle:8x1,aveugle:8x5,oracle:2x2,oracle:8x1,oracle:8x5".to_string();
    let mut i = 0;
    while i < a.len() {
        let flag = a[i].as_str();
        let v = || -> Res<String> {
            a.get(i + 1)
                .cloned()
                .ok_or(format!("valeur manquante après {flag}"))
        };
        let int = |x: String| -> Res<u64> { x.parse::<u64>().map_err(|e| format!("{flag} : {e}")) };
        let num = |x: String| -> Res<f64> { x.parse::<f64>().map_err(|e| format!("{flag} : {e}")) };
        let mut step = 2;
        match flag {
            "--capture" => o.capture = v()?.into(),
            "--file" => o.file = v()?.into(),
            "--txlog" => o.txlog = Some(v()?.into()),
            "--out" => o.out = v()?.into(),
            "--frames" => {
                let s = v()?;
                let (x, y) = s
                    .split_once("..")
                    .ok_or(format!("--frames {s} : forme a..b"))?;
                o.frames = (
                    if x.is_empty() { 0 } else { int(x.into())? },
                    if y.is_empty() {
                        u64::MAX
                    } else {
                        int(y.into())?
                    },
                );
            }
            "--every" => o.every = int(v()?)?.max(1),
            "--fine" => o.fine = parse_pair(&v()?, "--fine")?,
            "--shift-zones" => o.shift_zones = parse_pair(&v()?, "--shift-zones")?,
            "--shift-every" => o.shift_every = int(v()?)?,
            "--shift-max" => o.shift_max = num(v()?)?,
            "--shift-step" => o.shift_step = num(v()?)?,
            "--shift-stride" => o.shift_stride = int(v()?)?.max(1) as u32,
            "--codes" => {
                o.codes = v()?
                    .split(',')
                    .filter(|x| !x.is_empty())
                    .map(|x| x.parse::<u8>().map_err(|e| format!("--codes : {e}")))
                    .collect::<Res<Vec<u8>>>()?
            }
            "--variants" => variants = v()?,
            "--no-decode" => {
                o.decode = false;
                step = 1;
            }
            "--experimental-codes" => {
                o.over.experimental_codes = true;
                step = 1;
            }
            // Option de `ff1-run` seulement : ici, l'égaliseur du produit est une VARIANTE
            // (`isi-produit+produit`) et le récepteur reste celui de `fast-decode` sans option.
            "--neighbor-eq" => {
                return Err(
                    "--neighbor-eq : option de ff1-run seulement ; ff1-edge mesure l'égaliseur du \
                     produit par la variante isi-produit+produit (--variants)"
                        .into(),
                )
            }
            x => return Err(format!("option inconnue {x}")),
        }
        i += step;
    }
    if o.capture.as_os_str().is_empty()
        || o.file.as_os_str().is_empty()
        || o.out.as_os_str().is_empty()
    {
        return Err("--capture, --file, --out (et --txlog) exigés".into());
    }
    for (p, what) in [(o.fine, "--fine"), (o.shift_zones, "--shift-zones")] {
        if !(1..=64).contains(&p.0) || !(1..=64).contains(&p.1) {
            return Err(format!("{what} : 1 à 64 par axe"));
        }
    }
    if !(o.shift_step > 0.0 && o.shift_max >= 0.0 && o.shift_max / o.shift_step <= 8.0) {
        return Err("--shift-max / --shift-step : au plus 8 pas de chaque côté".into());
    }
    o.variants = variants
        .split(',')
        .filter(|x| !x.is_empty())
        .map(parse_variant)
        .collect::<Res<Vec<_>>>()?;
    Ok(o)
}

// ---------------------------------------------------------------------------------------------
// Accumulateurs.

/// Zone fine, observations isolées (valeurs brutes rééchantillonnées et valeurs souples du
/// produit).
#[derive(Clone)]
struct Zr {
    /// Cellules observées et erreurs dures (valeur souple du produit, seuil 0,5).
    n: u64,
    err: u64,
    /// (cellules, erreurs) par classe : 2 × rang dans l'état (0 première image, 1 suivante) +
    /// observation partielle (moins de 95 % des rangées propres).
    cls: [[u64; 2]; 4],
    /// Régression valeur brute ~ [1, bit, voisins horizontaux, verticaux, diagonaux].
    xtx: [f64; 25],
    xty: [f64; 5],
    /// Régression à voisines gauche et droite SÉPARÉES ~ [1, bit, gauche, droite, verticaux,
    /// diagonaux] (asymétrie du flou ; mêmes cellules que la précédente).
    xtx_a: [f64; 36],
    xty_a: [f64; 6],
    yy: f64,
    nreg: f64,
    /// (n, Σ, Σ²) de la valeur brute par bit émis.
    raw: [[f64; 3]; 2],
    /// Idem pour la valeur souple du produit.
    soft: [[f64; 3]; 2],
    sat_hi: u64,
    sat_lo: u64,
    /// Reproduction (décalage nul) : cellules, erreurs, écarts à la valeur du produit.
    n_me: u64,
    err_me: u64,
    mism: u64,
    /// Rééchantillonnage au décalage local optimal (H2) : cellules, erreurs.
    n_re: u64,
    err_re: u64,
}

impl Default for Zr {
    fn default() -> Self {
        Zr {
            n: 0,
            err: 0,
            cls: [[0; 2]; 4],
            xtx: [0.0; 25],
            xty: [0.0; 5],
            xtx_a: [0.0; 36],
            xty_a: [0.0; 6],
            yy: 0.0,
            nreg: 0.0,
            raw: [[0.0; 3]; 2],
            soft: [[0.0; 3]; 2],
            sat_hi: 0,
            sat_lo: 0,
            n_me: 0,
            err_me: 0,
            mism: 0,
            n_re: 0,
            err_re: 0,
        }
    }
}

impl Zr {
    fn merge(&mut self, b: &Zr) {
        self.n += b.n;
        self.err += b.err;
        for k in 0..4 {
            self.cls[k][0] += b.cls[k][0];
            self.cls[k][1] += b.cls[k][1];
        }
        for k in 0..25 {
            self.xtx[k] += b.xtx[k];
        }
        for k in 0..5 {
            self.xty[k] += b.xty[k];
        }
        for k in 0..36 {
            self.xtx_a[k] += b.xtx_a[k];
        }
        for k in 0..6 {
            self.xty_a[k] += b.xty_a[k];
        }
        self.yy += b.yy;
        self.nreg += b.nreg;
        for bit in 0..2 {
            for k in 0..3 {
                self.raw[bit][k] += b.raw[bit][k];
                self.soft[bit][k] += b.soft[bit][k];
            }
        }
        self.sat_hi += b.sat_hi;
        self.sat_lo += b.sat_lo;
        self.n_me += b.n_me;
        self.err_me += b.err_me;
        self.mism += b.mism;
        self.n_re += b.n_re;
        self.err_re += b.err_re;
    }

    /// Coefficients de la régression : (β, écart-type résiduel).
    fn regression(&self) -> Option<([f64; 5], f64)> {
        if self.nreg < 50.0 {
            return None;
        }
        let mut m = [[0f64; 6]; 5];
        for i in 0..5 {
            for j in 0..5 {
                m[i][j] = self.xtx[i * 5 + j];
            }
            m[i][5] = self.xty[i];
        }
        for c in 0..5 {
            let p = (c..5).max_by(|&a, &b| m[a][c].abs().total_cmp(&m[b][c].abs()))?;
            if m[p][c].abs() < 1e-9 {
                return None;
            }
            m.swap(c, p);
            for r in 0..5 {
                if r != c {
                    let f = m[r][c] / m[c][c];
                    for k in c..6 {
                        m[r][k] -= f * m[c][k];
                    }
                }
            }
        }
        let mut beta = [0f64; 5];
        for i in 0..5 {
            beta[i] = m[i][5] / m[i][i];
        }
        let fit: f64 = (0..5).map(|i| beta[i] * self.xty[i]).sum();
        let var = (self.yy - fit) / (self.nreg - 5.0);
        Some((beta, var.max(0.0).sqrt()))
    }

    /// Coefficients de la régression à voisines gauche et droite séparées.
    fn regression_asym(&self) -> Option<[f64; 6]> {
        if self.nreg < 50.0 {
            return None;
        }
        let mut m = [[0f64; 7]; 6];
        for (i, row) in m.iter_mut().enumerate() {
            row[..6].copy_from_slice(&self.xtx_a[i * 6..i * 6 + 6]);
            row[6] = self.xty_a[i];
        }
        for c in 0..6 {
            let p = (c..6).max_by(|&a, &b| m[a][c].abs().total_cmp(&m[b][c].abs()))?;
            if m[p][c].abs() < 1e-9 {
                return None;
            }
            m.swap(c, p);
            for r in 0..6 {
                if r != c {
                    let f = m[r][c] / m[c][c];
                    for k in c..7 {
                        m[r][k] -= f * m[c][k];
                    }
                }
            }
        }
        let mut beta = [0f64; 6];
        for (i, b) in beta.iter_mut().enumerate() {
            *b = m[i][6] / m[i][i];
        }
        Some(beta)
    }
}

fn mean_sd(m: &[f64; 3]) -> (f64, f64) {
    if m[0] < 2.0 {
        return (f64::NAN, f64::NAN);
    }
    let mu = m[1] / m[0];
    (mu, ((m[2] / m[0] - mu * mu).max(0.0)).sqrt())
}

/// Colonne de cellules.
#[derive(Clone, Copy, Default)]
struct Col {
    n_obs: u64,
    err_obs: u64,
    n_state: u64,
    err_state: u64,
}

/// Une image de l'anneau.
struct Held {
    index: u64,
    luma: Vec<u8>,
    fg: Option<FrameGeometry>,
}

/// Un code sous un étalonnage.
struct Track {
    v: usize,
    code: usize,
    cal: Option<PilotCalibrator>,
    states: u64,
    blocks: u64,
    ok: u64,
    und: u64,
    iters: u64,
    /// Par colonne de zones (8) : GMI (échantillon 1 cellule sur 4), erreurs de signe des LLR,
    /// LLR nuls, cellules.
    gmi: Vec<Gmi>,
    sign: Vec<[u64; 3]>,
    gmi_all: Gmi,
    zonal: bool,
    /// Égaliseur à voisinage aveugle : moindres carrés par zone des états de la fenêtre.
    isi_hist: VecDeque<Vec<[f64; 20]>>,
    /// Par état décodé, dans l'ordre : (blocs, corrects, mots faux).
    per_state: Vec<[u32; 3]>,
    /// Égaliseur du produit ([`Transform::IsiProduit`]).
    prod_eq: Option<NeighborEqualizer>,
    /// [`Transform::IsiProduit`] : valeurs souples comparées au prototype, différentes (bits),
    /// états écartés de la fenêtre.
    cmp: [u64; 3],
}

/// Réglages du produit équivalents au prototype ([`ISI_ZONES`], [`ISI_WINDOW`]) : ce sont
/// les réglages par défaut du produit (contrôlé par un test).
fn product_eq_config() -> NeighborEqConfig {
    NeighborEqConfig {
        rx: ISI_ZONES.0,
        ry: ISI_ZONES.1,
        window: ISI_WINDOW,
        ..NeighborEqConfig::default()
    }
}

fn product_eq(v: &Variant) -> Option<NeighborEqualizer> {
    (v.transform == Transform::IsiProduit)
        .then(|| NeighborEqualizer::new(v.neq))
        .flatten()
}

/// Géométrie de la grille pour l'égaliseur à voisinage.
struct GridRef<'a> {
    g: CellGrid,
    /// Rang de donnée → (cx, cy).
    pos: &'a [(u32, u32)],
}

impl GridRef<'_> {
    fn isi_zone(&self, cx: u32, cy: u32) -> usize {
        let zx = (cx * ISI_ZONES.0 / self.g.cols).min(ISI_ZONES.0 - 1);
        let zy = (cy * ISI_ZONES.1 / self.g.rows).min(ISI_ZONES.1 - 1);
        (zy * ISI_ZONES.0 + zx) as usize
    }

    /// Caractéristiques `[s, sG + sD, sH + sB]` des cellules de données et des pilotes (voisine
    /// hors grille ou non observée : 0,5).
    fn features(&self, st: &AssembledState) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
        let g = self.g;
        let cols = g.cols as usize;
        let rows = g.rows as usize;
        let mut gs = vec![f32::NAN; g.cells()];
        for (i, &(cx, cy)) in self.pos.iter().enumerate() {
            if st.nobs[i] > 0 {
                gs[cy as usize * cols + cx as usize] = st.soft[i];
            }
        }
        for idx in 0..g.pilot_count() {
            let (px, py) = g.pilot_cell(idx as u32);
            if st.pilot_nobs[idx] > 0 {
                gs[py as usize * cols + px as usize] = st.pilot_soft[idx];
            }
        }
        let nb = |x: isize, y: isize| -> f32 {
            if x < 0 || y < 0 || x >= cols as isize || y >= rows as isize {
                return 0.5;
            }
            let v = gs[y as usize * cols + x as usize];
            if v.is_finite() {
                v
            } else {
                0.5
            }
        };
        let f = |cx: u32, cy: u32| -> [f32; 3] {
            let (x, y) = (cx as isize, cy as isize);
            [
                gs[cy as usize * cols + cx as usize],
                nb(x - 1, y) + nb(x + 1, y),
                nb(x, y - 1) + nb(x, y + 1),
            ]
        };
        let data = self.pos.par_iter().map(|&(cx, cy)| f(cx, cy)).collect();
        let pil = (0..g.pilot_count() as u32)
            .map(|idx| {
                let (px, py) = g.pilot_cell(idx);
                f(px, py)
            })
            .collect();
        (data, pil)
    }
}

/// Ajoute une cellule (caractéristiques `f`, bit `b`) aux moindres carrés `a` (16 + 4).
#[inline]
fn isi_add(a: &mut [f64; 20], f: &[f32; 3], b: u8) {
    if !f[0].is_finite() {
        return;
    }
    let x = [1.0, f64::from(f[0]), f64::from(f[1]), f64::from(f[2])];
    for p in 0..4 {
        for q in 0..4 {
            a[p * 4 + q] += x[p] * x[q];
        }
        a[16 + p] += x[p] * f64::from(b);
    }
}

/// Coefficients `w` de `b̂ = w·[1, s, sG + sD, sH + sB]` ; identité si le système est mal posé.
fn isi_solve(a: &[f64; 20]) -> [f64; 4] {
    let id = [0.0, 1.0, 0.0, 0.0];
    if a[0] < 200.0 {
        return id;
    }
    let mut m = [[0f64; 5]; 4];
    for i in 0..4 {
        for j in 0..4 {
            m[i][j] = a[i * 4 + j] + if i == j { 1e-6 * a[0] } else { 0.0 };
        }
        m[i][4] = a[16 + i];
    }
    for c in 0..4 {
        let Some(p) = (c..4).max_by(|&x, &y| m[x][c].abs().total_cmp(&m[y][c].abs())) else {
            return id;
        };
        if m[p][c].abs() < 1e-12 {
            return id;
        }
        m.swap(c, p);
        for r in 0..4 {
            if r != c {
                let f = m[r][c] / m[c][c];
                for k in c..5 {
                    m[r][k] -= f * m[c][k];
                }
            }
        }
    }
    let w = [
        m[0][4] / m[0][0],
        m[1][4] / m[1][1],
        m[2][4] / m[2][2],
        m[3][4] / m[3][3],
    ];
    if w.iter().all(|x| x.is_finite()) && w[1] > 0.0 {
        w
    } else {
        id
    }
}

struct CodeSpec {
    id: u8,
    n: usize,
    k: usize,
    blocks: usize,
    code: LdpcCode,
}

// ---------------------------------------------------------------------------------------------
// Bords (règles, marqueurs) et échelle.

/// Mesure d'un bord : largeur 10–90 % (pixels écran et capteur), milieu (pixels écran, par
/// rapport à la position attendue), plateaux de part et d'autre.
#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub w_screen: f64,
    pub w_sensor: f64,
    pub t50: f64,
    pub lo: f64,
    pub hi: f64,
}

/// Profil moyen à travers un bord écran au point `p`, de normale `n` (unitaire), moyenné sur les
/// décalages `along` (pixels écran, le long du bord), sur `[−r ; r]` au pas de 1/8 px.
pub fn edge_at(
    sensor: &Sensor<'_>,
    fg: &FrameGeometry,
    p: (f64, f64),
    n: (f64, f64),
    along: &[f64],
    r: f64,
    min_contrast: f64,
) -> Option<Edge> {
    let a = (-n.1, n.0);
    let dt = 0.125;
    let k = (2.0 * r / dt).round() as usize + 1;
    let mut prof = vec![0f64; k];
    for (i, pv) in prof.iter_mut().enumerate() {
        let t = -r + i as f64 * dt;
        let mut s = 0.0;
        for &u in along {
            let (x, y) = (p.0 + t * n.0 + u * a.0, p.1 + t * n.1 + u * a.1);
            s += f64::from(fg.map(x, y).and_then(|(sx, sy)| sensor.y(sx, sy))?);
        }
        *pv = s / along.len() as f64;
    }
    let m = ((1.5 / dt) as usize).min(k / 3).max(1);
    let lo = prof[..m].iter().sum::<f64>() / m as f64;
    let hi = prof[k - m..].iter().sum::<f64>() / m as f64;
    if (hi - lo).abs() < min_contrast {
        return None;
    }
    let q: Vec<f64> = prof.iter().map(|v| (v - lo) / (hi - lo)).collect();
    let cross = |lev: f64, from: usize| -> Option<(usize, f64)> {
        for i in from.max(1)..k {
            if q[i - 1] < lev && q[i] >= lev {
                let f = (lev - q[i - 1]) / (q[i] - q[i - 1]);
                return Some((i, -r + (i as f64 - 1.0 + f) * dt));
            }
        }
        None
    };
    let (i10, t10) = cross(0.1, 1)?;
    let (i50, t50) = cross(0.5, i10)?;
    let (_, t90) = cross(0.9, i50)?;
    let j = fg.h.jacobian(p.0, p.1)?;
    let sc = (j[0][0] * n.0 + j[0][1] * n.1).hypot(j[1][0] * n.0 + j[1][1] * n.1);
    Some(Edge {
        w_screen: t90 - t10,
        w_sensor: (t90 - t10) * sc,
        t50,
        lo,
        hi,
    })
}

/// Mesures de bords d'une image : (nom de la mesure, bande de hauteur, bord).
pub fn frame_edges(
    sensor: &Sensor<'_>,
    fg: &FrameGeometry,
    l: &FrameLayout,
) -> Vec<(String, u32, Edge)> {
    let mut out = Vec::new();
    let m = f64::from(l.module);
    // Règles : bord garanti entre les bandes 2i et 2i + 1 (bit et complément).
    let (s, off) = l.ruler_stripe();
    let rr = (f64::from(s) * 0.45).min(6.0);
    let along: Vec<f64> = (-4..=4).map(f64::from).collect();
    for (side, name) in [(0usize, "regle_gauche"), (1, "regle_droite")] {
        let r = l.ruler[side];
        let h = f64::from(r.h());
        let mut y = f64::from(r.y0) + 20.0;
        while y < f64::from(r.y1) - 20.0 {
            let band = (((y - f64::from(r.y0)) / h) * 5.0).floor().clamp(0.0, 4.0) as u32;
            for i in 0..6u32 {
                let xe = f64::from(r.x0 + off + (2 * i + 1) * s);
                if let Some(e) = edge_at(sensor, fg, (xe, y), (1.0, 0.0), &along, rr, 60.0) {
                    out.push((name.to_string(), band, e));
                }
            }
            y += 40.0;
        }
    }
    // Marqueurs : bord extérieur du carré noir (anneau blanc → bordure noire), quatre côtés.
    let rm = (0.45 * m).min(8.0);
    for id in 0..4usize {
        let r = l.marker[id];
        let (x0, y0, x1, y1) = (
            f64::from(r.x0),
            f64::from(r.y0),
            f64::from(r.x1),
            f64::from(r.y1),
        );
        let half = 0.25 * (x1 - x0);
        let al: Vec<f64> = (0..=((2.0 * half) as i64))
            .map(|k| k as f64 - half)
            .collect();
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        for (side, p, n) in [
            ("g", (x0, cy), (1.0, 0.0)),
            ("d", (x1, cy), (1.0, 0.0)),
            ("h", (cx, y0), (0.0, 1.0)),
            ("b", (cx, y1), (0.0, 1.0)),
        ] {
            if let Some(e) = edge_at(sensor, fg, p, n, &al, rm, 60.0) {
                out.push((format!("marqueur{id}_{side}"), 0, e));
            }
        }
    }
    out
}

/// Échelle locale (pixels capteur par pixel écran, en x et en y) aux bords et au centre de la
/// zone de données : (nom, sx, sy).
pub fn frame_scales(
    fg: &FrameGeometry,
    l: &FrameLayout,
) -> Vec<(&'static str, f64, f64, f64, f64)> {
    let d = l.data;
    let (x0, x1, y0, y1) = (
        f64::from(d.x0),
        f64::from(d.x1),
        f64::from(d.y0),
        f64::from(d.y1),
    );
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let mut v = Vec::new();
    for (name, x, y) in [
        ("gauche", x0, cy),
        ("centre", cx, cy),
        ("droite", x1, cy),
        ("haut", cx, y0),
        ("bas", cx, y1),
        ("haut_gauche", x0, y0),
        ("bas_gauche", x0, y1),
        ("haut_droite", x1, y0),
        ("bas_droite", x1, y1),
    ] {
        if let (Some(j), Some((u, w))) = (fg.h.jacobian(x, y), fg.map(x, y)) {
            v.push((name, j[0][0].hypot(j[1][0]), j[0][1].hypot(j[1][1]), u, w));
        }
    }
    v
}

fn quantiles(v: &mut [f64]) -> (f64, f64, f64) {
    if v.is_empty() {
        return (f64::NAN, f64::NAN, f64::NAN);
    }
    v.sort_by(f64::total_cmp);
    let q = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
    (q(0.25), q(0.5), q(0.75))
}

// ---------------------------------------------------------------------------------------------
// Rééchantillonnage d'une observation (exactement comme le produit).

/// Valeurs brutes de toutes les cellules de la grille (rangées propres seulement, NaN ailleurs),
/// au centre de cellule + champ de l'observation + décalage `shift(cx, cy)`.
fn sample_grid(
    sensor: &Sensor<'_>,
    fg: &FrameGeometry,
    o: &StateObservation,
    shift: &(dyn Fn(u32, u32) -> (f64, f64) + Sync),
) -> Vec<f32> {
    let g = o.grid;
    let cols = g.cols as usize;
    let mut values = vec![f32::NAN; g.cells()];
    values
        .par_chunks_mut(cols)
        .enumerate()
        .for_each(|(cy, row)| {
            if !o.row_clean[cy] {
                return;
            }
            for (cx, v) in row.iter_mut().enumerate() {
                let (x, y) = g.cell_center(cx as u32, cy as u32);
                let (ox, oy) = o.offsets.at(x, y);
                let (dx, dy) = shift(cx as u32, cy as u32);
                if let Some(val) = fg
                    .map(x + ox + dx, y + oy + dy)
                    .and_then(|(u, w)| sensor.y(u, w))
                {
                    *v = val;
                }
            }
        });
    values
}

/// Égalisation du produit sur des valeurs brutes : valeur souple de chaque cellule de données
/// et de chaque pilote.
fn equalize(
    g: &CellGrid,
    values: &[f32],
    pilot_level: &[u8],
    ramp: &[f32],
) -> (Vec<f32>, Vec<f32>) {
    let cols = g.cols as usize;
    let mut pilots = Vec::with_capacity(g.pilot_count());
    for idx in 0..g.pilot_count() as u32 {
        let (px, py) = g.pilot_cell(idx);
        let v = values[py as usize * cols + px as usize];
        if v.is_finite() {
            pilots.push(PilotObs {
                cx: px,
                cy: py,
                level: u16::from(pilot_level[idx as usize]),
                value: v,
            });
        }
    }
    let eq = Equalizer::fit(g, 2, &pilots, ramp);
    let pos = g.data_cell_positions();
    let data = pos
        .par_iter()
        .map(|&(cx, cy)| {
            let v = values[cy as usize * cols + cx as usize];
            if v.is_finite() {
                eq.decide(cx, cy, v).1
            } else {
                f32::NAN
            }
        })
        .collect();
    let pil = (0..g.pilot_count() as u32)
        .map(|idx| {
            let (px, py) = g.pilot_cell(idx);
            let v = values[py as usize * cols + px as usize];
            if v.is_finite() {
                eq.decide(px, py, v).1
            } else {
                f32::NAN
            }
        })
        .collect();
    (data, pil)
}

// ---------------------------------------------------------------------------------------------
// Commande.

struct Ctx {
    grid: CellGrid,
    layout: FrameLayout,
    cols: usize,
    /// Cellule de données → (cx, cy).
    pos: Vec<(u32, u32)>,
    /// Cellule de la grille → rang de donnée, ou `u32::MAX` pour un pilote.
    data_of: Vec<u32>,
    fine: (u32, u32),
    fine_of: Vec<u16>,
    shift_zones: (u32, u32),
    cands: Vec<(f64, f64)>,
    shift_stride: u32,
    ramp_n: usize,
}

impl Ctx {
    fn fine_zone(&self, cx: u32, cy: u32) -> usize {
        let zx = (cx * self.fine.0 / self.grid.cols).min(self.fine.0 - 1);
        let zy = (cy * self.fine.1 / self.grid.rows).min(self.fine.1 - 1);
        (zy * self.fine.0 + zx) as usize
    }
    fn shift_zone(&self, cx: u32, cy: u32) -> usize {
        let (sx, sy) = self.shift_zones;
        let zx = (cx * sx / self.grid.cols).min(sx - 1);
        let zy = (cy * sy / self.grid.rows).min(sy - 1);
        (zy * sx + zx) as usize
    }
}

/// Mesures d'une observation sur son image.
#[allow(clippy::too_many_arguments)]
fn analyze_obs(
    c: &Ctx,
    o: &StateObservation,
    held: &Held,
    w: usize,
    h: usize,
    truth: &RefState,
    class: usize,
    do_shift: bool,
    zr: &mut [Zr],
    shift_acc: &mut [[f64; 6]],
    best_shifts: &mut [Vec<(f64, f64)>],
) -> Res<Option<(Vec<f32>, Vec<f32>)>> {
    let Some(fg) = held.fg.as_ref() else {
        return Ok(None);
    };
    let sensor = Sensor::new(&held.luma, w, h).ok_or("image")?;
    let g = c.grid;
    let cols = c.cols;
    // Bits de toutes les cellules (données : référence ; pilotes : niveau du format).
    let bits: Vec<u8> = (0..g.cells())
        .map(|k| {
            let d = c.data_of[k];
            if d == u32::MAX {
                let (cx, cy) = ((k % cols) as u32, (k / cols) as u32);
                o.pilot_level[g.pilot_at(cx, cy).unwrap_or(0) as usize] & 1
            } else {
                truth.bit(d as usize)
            }
        })
        .collect();
    let cf = cond_format(g.cell_px);
    let ramp = read_ramp(&sensor, fg, &c.layout, c.ramp_n);
    let mut ramp_cent = vec![f32::NAN; 2];
    for ((_, lvl), v) in cf.ramp.iter().zip(&ramp) {
        if let (Some(l), Some(v)) = (lvl, v) {
            if usize::from(*l) < 2 {
                ramp_cent[usize::from(*l)] = *v;
            }
        }
    }
    let zero = |_: u32, _: u32| (0.0, 0.0);
    let values = sample_grid(&sensor, fg, o, &zero);
    let (mine, _) = equalize(&g, &values, &o.pilot_level, &ramp_cent);
    // Accumulation par zone fine (parallèle par rangées).
    let nz = zr.len();
    let rows = g.rows as usize;
    let chunk = 16usize;
    let parts: Vec<Vec<Zr>> = (0..rows.div_ceil(chunk))
        .into_par_iter()
        .map(|t| {
            let mut loc = vec![Zr::default(); nz];
            for cy in t * chunk..((t + 1) * chunk).min(rows) {
                if !o.row_clean[cy] {
                    continue;
                }
                for cx in 0..cols {
                    let k = cy * cols + cx;
                    if c.data_of[k] == u32::MAX {
                        continue;
                    }
                    let i = c.data_of[k] as usize;
                    let y = o.soft[i];
                    let v = values[k];
                    if !y.is_finite() || !v.is_finite() {
                        continue;
                    }
                    let b = bits[k];
                    let z = &mut loc[c.fine_of[i] as usize];
                    let e = u64::from(u8::from(y >= 0.5) != b);
                    z.n += 1;
                    z.err += e;
                    z.cls[class][0] += 1;
                    z.cls[class][1] += e;
                    let my = mine[i];
                    z.n_me += 1;
                    z.err_me += u64::from(u8::from(my >= 0.5) != b);
                    z.mism += u64::from(!(my.to_bits() == y.to_bits() || (my - y).abs() < 1e-5));
                    let vf = f64::from(v);
                    let r = &mut z.raw[usize::from(b)];
                    r[0] += 1.0;
                    r[1] += vf;
                    r[2] += vf * vf;
                    let sf = f64::from(y);
                    let s = &mut z.soft[usize::from(b)];
                    s[0] += 1.0;
                    s[1] += sf;
                    s[2] += sf * sf;
                    z.sat_hi += u64::from(v >= SAT_HI);
                    z.sat_lo += u64::from(v <= SAT_LO);
                    // Régression sur les voisines (intérieur de la grille, rangées voisines propres).
                    if cx > 0
                        && cx + 1 < cols
                        && cy > 0
                        && cy + 1 < rows
                        && o.row_clean[cy - 1]
                        && o.row_clean[cy + 1]
                    {
                        let bb = |dx: isize, dy: isize| -> f64 {
                            f64::from(
                                bits[((cy as isize + dy) as usize) * cols
                                    + (cx as isize + dx) as usize],
                            )
                        };
                        let f = [
                            1.0,
                            f64::from(b),
                            bb(-1, 0) + bb(1, 0),
                            bb(0, -1) + bb(0, 1),
                            bb(-1, -1) + bb(1, -1) + bb(-1, 1) + bb(1, 1),
                        ];
                        for p in 0..5 {
                            for q in 0..5 {
                                z.xtx[p * 5 + q] += f[p] * f[q];
                            }
                            z.xty[p] += f[p] * vf;
                        }
                        let fa = [1.0, f[1], bb(-1, 0), bb(1, 0), f[3], f[4]];
                        for p in 0..6 {
                            for q in 0..6 {
                                z.xtx_a[p * 6 + q] += fa[p] * fa[q];
                            }
                            z.xty_a[p] += fa[p] * vf;
                        }
                        z.yy += vf * vf;
                        z.nreg += 1.0;
                    }
                }
            }
            loc
        })
        .collect();
    for p in &parts {
        for (a, b) in zr.iter_mut().zip(p) {
            a.merge(b);
        }
    }
    if !do_shift {
        return Ok(None);
    }
    // H2 : recherche du décalage par zone de recalage (critère de Fisher, valeurs brutes).
    let (sx, sy) = c.shift_zones;
    let nsz = (sx * sy) as usize;
    let nc = c.cands.len();
    let stride = c.shift_stride;
    let parts: Vec<Vec<[f64; 6]>> = (0..rows.div_ceil(chunk))
        .into_par_iter()
        .map(|t| {
            let mut loc = vec![[0f64; 6]; nsz * nc];
            for cy in t * chunk..((t + 1) * chunk).min(rows) {
                if !o.row_clean[cy] {
                    continue;
                }
                for cx in 0..cols {
                    let k = cy * cols + cx;
                    if c.data_of[k] == u32::MAX || (cx as u32 + cy as u32 * 7) % stride != 0 {
                        continue;
                    }
                    let b = usize::from(bits[k]);
                    let (x, y) = g.cell_center(cx as u32, cy as u32);
                    let (ox, oy) = o.offsets.at(x, y);
                    let zs = c.shift_zone(cx as u32, cy as u32);
                    for (ci, &(dx, dy)) in c.cands.iter().enumerate() {
                        if let Some(v) = fg
                            .map(x + ox + dx, y + oy + dy)
                            .and_then(|(u, w)| sensor.y(u, w))
                        {
                            let a = &mut loc[zs * nc + ci];
                            let vf = f64::from(v);
                            a[3 * b] += 1.0;
                            a[3 * b + 1] += vf;
                            a[3 * b + 2] += vf * vf;
                        }
                    }
                }
            }
            loc
        })
        .collect();
    let mut cur = vec![[0f64; 6]; nsz * nc];
    for p in &parts {
        for (a, b) in cur.iter_mut().zip(p) {
            for k in 0..6 {
                a[k] += b[k];
            }
        }
    }
    let mut best = vec![(0.0, 0.0); nsz];
    for zs in 0..nsz {
        let mut bj = f64::NEG_INFINITY;
        for ci in 0..nc {
            let a = cur[zs * nc + ci];
            let j = fisher(&a);
            if j.is_finite() && j > bj {
                bj = j;
                best[zs] = c.cands[ci];
            }
            for k in 0..6 {
                shift_acc[zs * nc + ci][k] += a[k];
            }
        }
        if bj.is_finite() {
            best_shifts[zs].push(best[zs]);
        }
    }
    let bshift = |cx: u32, cy: u32| best[c.shift_zone(cx, cy)];
    let values2 = sample_grid(&sensor, fg, o, &bshift);
    let (soft2, pil2) = equalize(&g, &values2, &o.pilot_level, &ramp_cent);
    for (i, &(cx, cy)) in c.pos.iter().enumerate() {
        let y = soft2[i];
        if !y.is_finite() {
            continue;
        }
        let z = &mut zr[c.fine_of[i] as usize];
        z.n_re += 1;
        z.err_re += u64::from(u8::from(y >= 0.5) != bits[cy as usize * cols + cx as usize]);
    }
    Ok(Some((soft2, pil2)))
}

/// Critère de Fisher des moments `[n0, Σ0, Σ²0, n1, Σ1, Σ²1]`.
fn fisher(a: &[f64; 6]) -> f64 {
    let (m0, s0) = mean_sd(&[a[0], a[1], a[2]]);
    let (m1, s1) = mean_sd(&[a[3], a[4], a[5]]);
    (m1 - m0).powi(2) / (s0 * s0 + s1 * s1 + 1e-6)
}

/// Mesures déduites des histogrammes `[bit][case]` d'un regroupement : (cellules, erreur au seuil
/// 0,5, meilleure erreur sur les seuils de case, seuil, information mutuelle locale, GMI de la
/// table `glob` (LLR népers par case)).
fn hist_metrics(h: &[[u64; NB]; 2], glob: &[f64; NB]) -> (u64, f64, f64, f64, f64, f64) {
    let n0: u64 = h[0].iter().sum();
    let n1: u64 = h[1].iter().sum();
    let n = n0 + n1;
    if n0 == 0 || n1 == 0 {
        return (n, f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN);
    }
    // Erreur au seuil après la case t (bit 1 décidé pour les cases ≥ t).
    let err_at =
        |t: usize| -> u64 { h[1][..t].iter().sum::<u64>() + h[0][t..].iter().sum::<u64>() };
    let e05 = err_at(NB / 2) as f64 / n as f64;
    let (mut bt, mut be) = (NB / 2, u64::MAX);
    for t in 1..NB {
        let e = err_at(t);
        if e < be {
            be = e;
            bt = t;
        }
    }
    let thr = -0.5 + 2.0 * bt as f64 / NB as f64;
    // Information mutuelle plug-in (bits émis équiprobables par construction : p(b) empirique).
    let mut mi = 0.0;
    let mut gmi = 0.0;
    for k in 0..NB {
        let (a, b) = (h[0][k] as f64, h[1][k] as f64);
        let py = (a + b) / n as f64;
        for (cnt, pb) in [(a, n0 as f64 / n as f64), (b, n1 as f64 / n as f64)] {
            if cnt > 0.0 {
                let pj = cnt / n as f64;
                mi += pj * (pj / (py * pb)).log2();
            }
        }
        // GMI de la table globale : 1 − E[log2(1 + e^{−s·L})].
        let l = glob[k];
        gmi += a * (1.0 + (-l).exp()).log2() + b * (1.0 + l.exp()).log2();
    }
    (n, e05, be as f64 / n as f64, thr, mi, 1.0 - gmi / n as f64)
}

/// LLR (népers) par case d'une table « idéale » apprise sur les histogrammes `h`.
fn table_of(h: &[[u64; NB]; 2]) -> [f64; NB] {
    let n0: f64 = h[0].iter().sum::<u64>() as f64 + NB as f64 * 0.5;
    let n1: f64 = h[1].iter().sum::<u64>() as f64 + NB as f64 * 0.5;
    let mut t = [0f64; NB];
    for k in 0..NB {
        t[k] = ((h[0][k] as f64 + 0.5) / n0 / ((h[1][k] as f64 + 0.5) / n1)).ln();
    }
    t
}

fn write(dir: &Path, name: &str, s: &str) -> Res<()> {
    std::fs::write(dir.join(name), s).map_err(|e| format!("{name} : {e}"))
}

/// Commande `ff1-edge`.
#[allow(clippy::too_many_lines)]
pub fn run(args: &[String]) -> Res<()> {
    let t_all = Instant::now();
    let o = parse(args)?;
    std::fs::create_dir_all(&o.out).map_err(|e| format!("{} : {e}", o.out.display()))?;
    let journal = o.txlog.as_deref().map(read_journal).transpose()?;
    let over = o.over.clone();
    if journal.is_none() && over.initial_counter.is_none() {
        return Err("--txlog exigé".into());
    }
    let settings = TxSettings::resolve(journal.as_ref(), &over)?;
    let max_seq = journal
        .as_ref()
        .and_then(|j| j.states.values().map(|s| s.seq).max());
    let mut reference = Reference::open(&o.file, settings.clone(), max_seq)?;
    if let Some(j) = &journal {
        if j.start.file_sha256 != reference.identity.file_sha256 {
            return Err("fichier différent de celui du journal (SHA-256)".into());
        }
    }
    let tag = reference.identity.tag;
    let geo: Arc<Ff1Geometry> = reference.geo.clone();
    let g = geo.grid;
    let cols = g.cols as usize;
    let d = geo.capacity.data_cells;
    let pos = g.data_cell_positions();
    let mut data_of = vec![u32::MAX; g.cells()];
    for (i, &(cx, cy)) in pos.iter().enumerate() {
        data_of[cy as usize * cols + cx as usize] = i as u32;
    }
    let n_steps = (o.shift_max / o.shift_step).round() as i32;
    let mut cands = Vec::new();
    for j in -n_steps..=n_steps {
        for i in -n_steps..=n_steps {
            cands.push((f64::from(i) * o.shift_step, f64::from(j) * o.shift_step));
        }
    }
    // Du plus petit décalage au plus grand : à égalité de critère, le plus petit l'emporte.
    cands.sort_by(|a, b| {
        (a.0 * a.0 + a.1 * a.1)
            .total_cmp(&(b.0 * b.0 + b.1 * b.1))
            .then(a.1.total_cmp(&b.1))
            .then(a.0.total_cmp(&b.0))
    });
    let mut ctx = Ctx {
        grid: g,
        layout: geo.layout.clone(),
        cols,
        pos: pos.clone(),
        data_of,
        fine: o.fine,
        fine_of: Vec::new(),
        shift_zones: o.shift_zones,
        cands,
        shift_stride: o.shift_stride,
        ramp_n: cond_format(g.cell_px).ramp.len(),
    };
    ctx.fine_of = pos
        .iter()
        .map(|&(cx, cy)| ctx.fine_zone(cx, cy) as u16)
        .collect();
    let z8: Vec<u8> = pos
        .iter()
        .map(|&(cx, _)| ((cx * ZX8 / g.cols).min(ZX8 - 1)) as u8)
        .collect();
    let nfine = (o.fine.0 * o.fine.1) as usize;
    let nsz = (o.shift_zones.0 * o.shift_zones.1) as usize;
    let nc = ctx.cands.len();
    // Codes et pistes.
    let set = Ff1CodeSet::WithExperimental;
    let mut codes = Vec::new();
    for &id in &o.codes {
        let (n, a, b) = set.params(id).ok_or(format!("code {id} inconnu"))?;
        let code = LdpcCode::standard(n, a, b).map_err(|e| e.to_string())?;
        codes.push(CodeSpec {
            id,
            n,
            k: code.k(),
            blocks: d / n,
            code,
        });
    }
    let mut tracks: Vec<Track> = Vec::new();
    if o.decode {
        for (vi, v) in o.variants.iter().enumerate() {
            for ci in 0..codes.len() {
                tracks.push(Track {
                    v: vi,
                    code: ci,
                    cal: PilotCalibrator::new(v.cfg),
                    states: 0,
                    blocks: 0,
                    ok: 0,
                    und: 0,
                    iters: 0,
                    gmi: vec![Gmi::default(); ZX8 as usize],
                    sign: vec![[0; 3]; ZX8 as usize],
                    gmi_all: Gmi::default(),
                    zonal: ci == 0,
                    isi_hist: VecDeque::new(),
                    per_state: Vec::new(),
                    prod_eq: product_eq(v),
                    cmp: [0; 3],
                });
            }
        }
    }
    let perm = geo.perm().to_vec();
    // Capture.
    let frames = crate::read_frames(&o.capture)?;
    let meta: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(o.capture.join("meta.json"))
            .map_err(|e| format!("meta.json : {e}"))?,
    )
    .map_err(|e| e.to_string())?;
    let (w, h) = (
        meta["width"].as_u64().ok_or("width")? as usize,
        meta["height"].as_u64().ok_or("height")? as usize,
    );
    let mut luma = crate::LumaReader {
        f: File::open(o.capture.join("luma.raw")).map_err(|e| format!("luma.raw : {e}"))?,
        plane: w * h,
    };
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig {
        codes: settings.codes,
        ..Ff1ReceiverConfig::default()
    });
    rx.keep_observations(true);
    let mut locator = Locator::default();
    let mut ring: VecDeque<Held> = VecDeque::new();
    // Accumulateurs.
    let mut zr = vec![Zr::default(); nfine];
    let mut shift_acc = vec![[0f64; 6]; nsz * nc];
    let mut best_shifts: Vec<Vec<(f64, f64)>> = vec![Vec::new(); nsz];
    let mut colacc = vec![Col::default(); cols];
    let mut hist = vec![[[0u64; NB]; 2]; nfine * 2];
    let mut edges: BTreeMap<(String, u32), Vec<Edge>> = BTreeMap::new();
    let mut scales: BTreeMap<&'static str, Vec<(f64, f64, f64, f64)>> = BTreeMap::new();
    let mut edges_csv = String::from(
        "image,mesure,bande,n,largeur_capteur_med,largeur_ecran_med,milieu_ecran_med,plateau_bas_med,plateau_haut_med\n",
    );
    let mut temps_csv = String::from(
        "compteur,rang_emission,premiere_image,observations,cellules,ber_etat,ber_zx0,ber_zx1,ber_centre,ber_reste\n",
    );
    let (mut n_frames, mut fg_same, mut fg_diff, mut fg_none) = (0u64, 0u64, 0u64, 0u64);
    let (mut states_eval, mut states_skipped, mut obs_used, mut obs_missing, mut obs_shift) =
        (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut states_recale = 0u64;
    // Compteur de chaque état évalué, dans l'ordre (celui de `Track::per_state`).
    let mut eval_counters: Vec<u64> = Vec::new();
    let mut last_epoch: Option<u32> = None;
    let mut buf = Vec::new();
    let mut process_groups = |groups: Vec<Vec<StateObservation>>,
                              states: &[vq_fast::ff1::StateDecoded],
                              ring: &VecDeque<Held>,
                              reference: &mut Reference|
     -> Res<()> {
        if groups.len() != states.len() {
            return Err("observations gardées et états décodés désalignés".into());
        }
        for (group, dd) in groups.into_iter().zip(states) {
            let r = &dd.report;
            let c = r.counter;
            let reset = last_epoch != Some(r.epoch);
            last_epoch = Some(r.epoch);
            if dd.session.tag != tag {
                states_skipped += 1;
                last_epoch = None;
                continue;
            }
            let Some(truth) = reference.state(c)?.cloned() else {
                states_skipped += 1;
                continue;
            };
            let refs: Vec<&StateObservation> = group.iter().collect();
            let Some(st) = combine(&refs, Combine::Mean) else {
                continue;
            };
            // État : erreur dure, histogrammes, colonnes.
            let (mut n, mut e) = (0u64, 0u64);
            let mut by8 = [[0u64; 2]; ZX8 as usize];
            for (i, (&y, &nobs)) in st.soft.iter().zip(&st.nobs).enumerate() {
                if nobs == 0 || !y.is_finite() {
                    continue;
                }
                let b = truth.bit(i);
                let er = u64::from(u8::from(y >= 0.5) != b);
                n += 1;
                e += er;
                let z = &mut by8[usize::from(z8[i])];
                z[0] += 1;
                z[1] += er;
            }
            let ber = e as f64 / n.max(1) as f64;
            if n < 1000 || ber > STATE_MAX_BER {
                states_skipped += 1;
                continue;
            }
            states_eval += 1;
            eval_counters.push(u64::from(c));
            for (i, (&y, &nobs)) in st.soft.iter().zip(&st.nobs).enumerate() {
                if nobs == 0 || !y.is_finite() {
                    continue;
                }
                let b = truth.bit(i);
                let cls = usize::from(nobs >= 2);
                hist[usize::from(ctx.fine_of[i]) * 2 + cls][usize::from(b)][bin(y)] += 1;
                let col = &mut colacc[pos[i].0 as usize];
                col.n_state += 1;
                col.err_state += u64::from(u8::from(y >= 0.5) != b);
            }
            let r8 = |a: &[usize]| -> f64 {
                let (nn, ee) = a
                    .iter()
                    .fold((0u64, 0u64), |s, &k| (s.0 + by8[k][0], s.1 + by8[k][1]));
                ee as f64 / nn.max(1) as f64
            };
            let mut frames_sorted: Vec<u64> = group.iter().map(|x| x.frame).collect();
            frames_sorted.sort_unstable();
            writeln!(
                temps_csv,
                "{c},{},{},{},{n},{ber:.6},{:.6},{:.6},{:.6},{:.6}",
                truth.seq,
                frames_sorted.first().copied().unwrap_or(0),
                group.len(),
                r8(&[0]),
                r8(&[1]),
                r8(&[3, 4]),
                r8(&[1, 2, 3, 4, 5, 6, 7])
            )
            .ok();
            // Observations : mesures brutes.
            let mut shifted: Vec<Option<(Vec<f32>, Vec<f32>)>> = Vec::new();
            for ob in &group {
                let Some(held) = ring.iter().find(|x| x.index == ob.frame) else {
                    obs_missing += 1;
                    shifted.push(None);
                    continue;
                };
                let rank = frames_sorted
                    .iter()
                    .position(|&f| f == ob.frame)
                    .unwrap_or(0);
                let clean = ob.row_clean.iter().filter(|&&x| x).count() as f64
                    / ob.row_clean.len().max(1) as f64;
                let class = 2 * rank.min(1) + usize::from(clean < 0.95);
                let do_shift = o.shift_every > 0 && obs_used % o.shift_every == 0;
                let sh = analyze_obs(
                    &ctx,
                    ob,
                    held,
                    w,
                    h,
                    &truth,
                    class,
                    do_shift,
                    &mut zr,
                    &mut shift_acc,
                    &mut best_shifts,
                )?;
                shifted.push(sh);
                obs_used += 1;
                obs_shift += u64::from(do_shift);
                for (i, &y) in ob.soft.iter().enumerate() {
                    if !y.is_finite() {
                        continue;
                    }
                    let col = &mut colacc[pos[i].0 as usize];
                    col.n_obs += 1;
                    col.err_obs += u64::from(u8::from(y >= 0.5) != truth.bit(i));
                }
            }
            // Rejeu des codes sous chaque étalonnage.
            if tracks.is_empty() {
                continue;
            }
            let all_known: Option<Vec<KnownCell>> =
                o.variants.iter().any(|v| v.oracle).then(|| {
                    (0..d as u32)
                        .map(|cell| KnownCell {
                            cell,
                            bit: truth.bit(cell as usize),
                        })
                        .collect()
                });
            // État des observations rééchantillonnées (variantes « recale »).
            let st2 = (o.variants.iter().any(|v| v.transform == Transform::Recale)
                && shifted.iter().all(Option::is_some))
            .then(|| {
                let g2: Vec<StateObservation> = group
                    .iter()
                    .zip(&shifted)
                    .map(|(ob, sh)| {
                        let mut x = ob.clone();
                        if let Some((a, b)) = sh {
                            x.soft.clone_from(a);
                            x.pilot_soft.clone_from(b);
                        }
                        x
                    })
                    .collect();
                let r2: Vec<&StateObservation> = g2.iter().collect();
                combine(&r2, Combine::Mean)
            })
            .flatten();
            states_recale += u64::from(st2.is_some());
            let variants = &o.variants;
            let codes = &codes;
            let perm = &perm;
            let z8 = &z8;
            let gref = GridRef { g, pos: &pos };
            tracks.par_iter_mut().for_each(|t| {
                process_track(
                    t,
                    variants,
                    codes,
                    perm,
                    z8,
                    &gref,
                    &st,
                    st2.as_ref(),
                    &truth,
                    all_known.as_deref(),
                    reset,
                );
            });
        }
        Ok(())
    };
    for (rank, rec) in frames.iter().enumerate() {
        let rank = rank as u64;
        if rank < o.frames.0 || rank >= o.frames.1 || rank % o.every != 0 {
            continue;
        }
        luma.read(rec, &mut buf)?;
        let input = FrameInput {
            index: rec.index,
            ts: rec.ts,
            dropped_before: rec.dropped.unwrap_or(0),
            luma: &buf,
            width: w,
            height: h,
        };
        let step = rx.push_frame(&input);
        n_frames += 1;
        // Homographie recalculée comme le front du produit (détection complète).
        let sensor = Sensor::new(&buf, w, h).ok_or("image")?;
        locator.detect(&sensor);
        let best = select_markers(locator.candidates());
        let fg = step
            .frame
            .geometry
            .as_ref()
            .and_then(|gg| Locator::fit(&best, &gg.layout));
        let fg = match fg {
            Some(f)
                if step.frame.locked
                    && f.rms_px.to_bits() == step.frame.rms_px.to_bits()
                    && f.scale.to_bits() == step.frame.scale.to_bits() =>
            {
                fg_same += 1;
                Some(f)
            }
            Some(_) if step.frame.locked => {
                fg_diff += 1;
                None
            }
            _ => {
                fg_none += 1;
                None
            }
        };
        if let Some(f) = fg.as_ref() {
            let lay = &ctx.layout;
            let mut per: BTreeMap<(String, u32), Vec<Edge>> = BTreeMap::new();
            for (name, band, e) in frame_edges(&sensor, f, lay) {
                per.entry((name, band)).or_default().push(e);
            }
            // Par image : médianes par mesure (toutes bandes réunies pour les règles).
            let mut whole: BTreeMap<String, Vec<Edge>> = BTreeMap::new();
            for ((name, band), v) in per {
                whole
                    .entry(name.clone())
                    .or_default()
                    .extend(v.iter().copied());
                edges.entry((name, band)).or_default().extend(v);
            }
            for (name, v) in whole {
                let mut ws: Vec<f64> = v.iter().map(|e| e.w_sensor).collect();
                let mut we: Vec<f64> = v.iter().map(|e| e.w_screen).collect();
                let mut tm: Vec<f64> = v.iter().map(|e| e.t50).collect();
                let mut lo: Vec<f64> = v.iter().map(|e| e.lo.min(e.hi)).collect();
                let mut hi: Vec<f64> = v.iter().map(|e| e.lo.max(e.hi)).collect();
                writeln!(
                    edges_csv,
                    "{},{name},toutes,{},{:.3},{:.3},{:.3},{:.1},{:.1}",
                    rec.index,
                    v.len(),
                    quantiles(&mut ws).1,
                    quantiles(&mut we).1,
                    quantiles(&mut tm).1,
                    quantiles(&mut lo).1,
                    quantiles(&mut hi).1
                )
                .ok();
            }
            for (name, sx, sy, u, v) in frame_scales(f, lay) {
                scales.entry(name).or_default().push((sx, sy, u, v));
            }
        }
        ring.push_back(Held {
            index: rec.index,
            luma: buf.clone(),
            fg,
        });
        while ring.len() > RING {
            ring.pop_front();
        }
        let groups = rx.take_observations();
        process_groups(groups, &step.states, &ring, &mut reference)?;
        if n_frames % 50 == 0 {
            eprintln!("images {n_frames} ; {:.0} s", t_all.elapsed().as_secs_f64());
        }
    }
    let flushed = rx.flush();
    let groups = rx.take_observations();
    process_groups(groups, &flushed, &ring, &mut reference)?;
    drop(process_groups);

    // ----------------------------------------------------------------- Sorties.
    let mut summary = String::new();
    writeln!(
        summary,
        "# ff1-labreplay ff1-edge : analyse spatiale référencée (REJEU hors ligne)\n\
         capture {}×{} ; images traitées {n_frames} (plage {:?}, une sur {}) ; homographie recalculée \
         identique à celle du produit {fg_same}, différente {fg_diff}, absente {fg_none}\n\
         grille {}×{} cellules de {} px (origine écran {}, {}), {} cellules de données ; zones fines {}×{} ; \
         zones de recalage {}×{} ; décalages essayés {} (±{} px écran, pas {})\n\
         états évalués {states_eval}, écartés {states_skipped} ; observations mesurées {obs_used} \
         (dont recherche de décalage {obs_shift}), image sortie de l'anneau {obs_missing} ; \
         états rééchantillonnés pour les variantes « recale » {states_recale}",
        w,
        h,
        o.frames,
        o.every,
        g.cols,
        g.rows,
        g.cell_px,
        g.x0,
        g.y0,
        d,
        o.fine.0,
        o.fine.1,
        o.shift_zones.0,
        o.shift_zones.1,
        nc,
        o.shift_max,
        o.shift_step
    )
    .ok();
    let (tot_n, tot_mism, tot_me, tot_me_err, tot_err) = zr.iter().fold((0, 0, 0, 0, 0), |a, z| {
        (
            a.0 + z.n,
            a.1 + z.mism,
            a.2 + z.n_me,
            a.3 + z.err_me,
            a.4 + z.err,
        )
    });
    writeln!(
        summary,
        "reproduction de l'échantillonnage et de l'égalisation du produit : {tot_mism} cellules \
         différentes sur {tot_n} (erreur dure produit {:.5}, reproduction {:.5})",
        tot_err as f64 / tot_n.max(1) as f64,
        tot_me_err as f64 / tot_me.max(1) as f64
    )
    .ok();
    // Table globale idéale (tous les états, toutes zones) par classe.
    let mut glob_h = [[[0u64; NB]; 2]; 2];
    for (k, hh) in hist.iter().enumerate() {
        for b in 0..2 {
            for (a, x) in glob_h[k % 2][b].iter_mut().zip(&hh[b]) {
                *a += x;
            }
        }
    }
    let glob = [table_of(&glob_h[0]), table_of(&glob_h[1])];
    // Zones fines.
    let mut zcsv = String::from(
        "zx,zy,x_ecran,y_ecran,obs_cellules,obs_erreurs,obs_ber,obs_ber_premiere,obs_ber_suivante,\
         obs_ber_complete,obs_ber_partielle,repro_ber,ber_recale,etat_cellules,etat_ber,etat_ber_seuil_local,\
         seuil_local,etat_ber_seuil_local_1obs,mi_locale,gmi_table_globale,noir_brut,blanc_brut,\
         gain_bit,voisins_h,voisins_v,voisins_diag,diaphonie_h,diaphonie_v,bruit_residuel,snr_gain_bruit,\
         brut0_moy,brut0_et,brut1_moy,brut1_et,souple0_moy,souple0_et,souple1_moy,souple1_et,sat_haut,sat_bas,\
         diaphonie_gauche,diaphonie_droite\n",
    );
    let cell_w = f64::from(g.cols) / f64::from(o.fine.0);
    let cell_h = f64::from(g.rows) / f64::from(o.fine.1);
    for zy in 0..o.fine.1 {
        for zx in 0..o.fine.0 {
            let k = (zy * o.fine.0 + zx) as usize;
            let z = &zr[k];
            let rt = |a: u64, b: u64| {
                if b == 0 {
                    f64::NAN
                } else {
                    a as f64 / b as f64
                }
            };
            let cls = |i: &[usize]| {
                let (n, e) = i
                    .iter()
                    .fold((0, 0), |s, &j| (s.0 + z.cls[j][0], s.1 + z.cls[j][1]));
                rt(e, n)
            };
            let mut hz = [[0u64; NB]; 2];
            for cl in 0..2 {
                for b in 0..2 {
                    for (a, x) in hz[b].iter_mut().zip(&hist[k * 2 + cl][b]) {
                        *a += x;
                    }
                }
            }
            // GMI de la table globale : par classe, pondérée.
            let m0 = hist_metrics(&hist[k * 2], &glob[0]);
            let m1 = hist_metrics(&hist[k * 2 + 1], &glob[1]);
            let gm = if m0.0 + m1.0 > 0 {
                (nz(m0.5) * m0.0 as f64 + nz(m1.5) * m1.0 as f64) / (m0.0 + m1.0) as f64
            } else {
                f64::NAN
            };
            let m = hist_metrics(&hz, &glob[0]);
            let (beta, sd) = z.regression().unwrap_or(([f64::NAN; 5], f64::NAN));
            let ba = z.regression_asym().unwrap_or([f64::NAN; 6]);
            let black = beta[0];
            let white = beta[0] + beta[1] + 2.0 * beta[2] + 2.0 * beta[3] + 4.0 * beta[4];
            let (r0m, r0s) = mean_sd(&z.raw[0]);
            let (r1m, r1s) = mean_sd(&z.raw[1]);
            let (s0m, s0s) = mean_sd(&z.soft[0]);
            let (s1m, s1s) = mean_sd(&z.soft[1]);
            writeln!(
                zcsv,
                "{zx},{zy},{:.0},{:.0},{},{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{},{:.6},{:.6},{:.4},{:.6},{:.5},{:.5},\
                 {:.2},{:.2},{:.3},{:.3},{:.3},{:.3},{:.4},{:.4},{:.3},{:.3},{:.2},{:.2},{:.2},{:.2},{:.4},{:.4},{:.4},{:.4},{:.6},{:.6},\
                 {:.4},{:.4}",
                f64::from(g.x0) + (f64::from(zx) + 0.5) * cell_w * f64::from(g.cell_px),
                f64::from(g.y0) + (f64::from(zy) + 0.5) * cell_h * f64::from(g.cell_px),
                z.n,
                z.err,
                rt(z.err, z.n),
                cls(&[0, 1]),
                cls(&[2, 3]),
                cls(&[0, 2]),
                cls(&[1, 3]),
                rt(z.err_me, z.n_me),
                rt(z.err_re, z.n_re),
                m.0,
                m.1,
                m.2,
                m.3,
                hist_metrics(&hist[k * 2], &glob[0]).2,
                m.4,
                gm,
                black,
                white,
                beta[1],
                beta[2],
                beta[3],
                beta[4],
                beta[2] / beta[1],
                beta[3] / beta[1],
                sd,
                beta[1] / sd,
                r0m,
                r0s,
                r1m,
                r1s,
                s0m,
                s0s,
                s1m,
                s1s,
                rt(z.sat_hi, z.n),
                rt(z.sat_lo, z.n),
                ba[2] / ba[1],
                ba[3] / ba[1],
            )
            .ok();
        }
    }
    write(&o.out, "zones_fines.csv", &zcsv)?;
    // Regroupements (H4) : 8 × 5, 8 × 1, colonnes fines, ensemble.
    let mut gcsv = String::from(
        "regroupement,gx,gy,cellules,ber_seuil_05,ber_seuil_local,seuil_local,mi_locale,gmi_table_globale\n",
    );
    for (label, gx, gy) in [
        ("8x5", 8u32, 5u32),
        ("8x1", 8, 1),
        ("32x1", o.fine.0, 1),
        ("1x1", 1, 1),
        ("2x2", 2, 2),
    ] {
        if o.fine.0 % gx != 0 || o.fine.1 % gy != 0 {
            continue;
        }
        for yy in 0..gy {
            for xx in 0..gx {
                // Par classe, puis réunion pondérée.
                let mut hc = [[[0u64; NB]; 2]; 2];
                for zy in 0..o.fine.1 {
                    for zx in 0..o.fine.0 {
                        if zx * gx / o.fine.0 != xx || zy * gy / o.fine.1 != yy {
                            continue;
                        }
                        let k = (zy * o.fine.0 + zx) as usize;
                        for cl in 0..2 {
                            for b in 0..2 {
                                for (a, x) in hc[cl][b].iter_mut().zip(&hist[k * 2 + cl][b]) {
                                    *a += x;
                                }
                            }
                        }
                    }
                }
                let ms = [
                    hist_metrics(&hc[0], &glob[0]),
                    hist_metrics(&hc[1], &glob[1]),
                ];
                let n = ms[0].0 + ms[1].0;
                let wavg = |f: &dyn Fn(&(u64, f64, f64, f64, f64, f64)) -> f64| -> f64 {
                    ms.iter().map(|m| nz(f(m)) * m.0 as f64).sum::<f64>() / n.max(1) as f64
                };
                let mut hzz = [[0u64; NB]; 2];
                for cl in 0..2 {
                    for b in 0..2 {
                        for (a, x) in hzz[b].iter_mut().zip(&hc[cl][b]) {
                            *a += x;
                        }
                    }
                }
                let mall = hist_metrics(&hzz, &glob[0]);
                writeln!(
                    gcsv,
                    "{label},{xx},{yy},{n},{:.6},{:.6},{:.4},{:.5},{:.5}",
                    mall.1,
                    wavg(&|m| m.2),
                    mall.3,
                    wavg(&|m| m.4),
                    wavg(&|m| m.5),
                )
                .ok();
            }
        }
    }
    write(&o.out, "regroupements.csv", &gcsv)?;
    // Colonnes de cellules (H6).
    let mut ccsv = String::from(
        "cx,x_ecran,obs_cellules,obs_erreurs,obs_ber,etat_cellules,etat_erreurs,etat_ber\n",
    );
    for (cx, cc) in colacc.iter().enumerate() {
        writeln!(
            ccsv,
            "{cx},{:.1},{},{},{:.6},{},{},{:.6}",
            g.cell_center(cx as u32, 0).0,
            cc.n_obs,
            cc.err_obs,
            cc.err_obs as f64 / cc.n_obs.max(1) as f64,
            cc.n_state,
            cc.err_state,
            cc.err_state as f64 / cc.n_state.max(1) as f64
        )
        .ok();
    }
    write(&o.out, "colonnes.csv", &ccsv)?;
    write(&o.out, "temps.csv", &temps_csv)?;
    // Décalages (H2).
    let mut scsv = String::from(
        "zx,zy,observations,dx_med,dy_med,dx_q1,dx_q3,dy_q1,dy_q3,fisher_0,fisher_cumul_max,dx_cumul,dy_cumul\n",
    );
    let (sx, sy) = o.shift_zones;
    let zero_ci = ctx
        .cands
        .iter()
        .position(|&(a, b)| a == 0.0 && b == 0.0)
        .unwrap_or(0);
    for zy in 0..sy {
        for zx in 0..sx {
            let zs = (zy * sx + zx) as usize;
            let mut xs: Vec<f64> = best_shifts[zs].iter().map(|p| p.0).collect();
            let mut ys: Vec<f64> = best_shifts[zs].iter().map(|p| p.1).collect();
            let (x1, xm, x3) = quantiles(&mut xs);
            let (y1, ym, y3) = quantiles(&mut ys);
            let f0 = fisher(&shift_acc[zs * nc + zero_ci]);
            let (mut bj, mut bc) = (f64::NEG_INFINITY, (f64::NAN, f64::NAN));
            for ci in 0..nc {
                let j = fisher(&shift_acc[zs * nc + ci]);
                if j.is_finite() && j > bj {
                    bj = j;
                    bc = ctx.cands[ci];
                }
            }
            writeln!(
                scsv,
                "{zx},{zy},{},{xm:.3},{ym:.3},{x1:.3},{x3:.3},{y1:.3},{y3:.3},{f0:.4},{bj:.4},{:.3},{:.3}",
                best_shifts[zs].len(),
                bc.0,
                bc.1
            )
            .ok();
        }
    }
    write(&o.out, "decalages.csv", &scsv)?;
    // Bords et échelles (H1, H2, H3).
    let mut bcsv = String::from(
        "mesure,bande,n,largeur_capteur_q1,largeur_capteur_med,largeur_capteur_q3,largeur_ecran_med,\
         milieu_ecran_q1,milieu_ecran_med,milieu_ecran_q3,plateau_noir_med,plateau_blanc_med\n",
    );
    let mut agg: BTreeMap<(String, String), Vec<Edge>> = BTreeMap::new();
    for ((name, band), v) in &edges {
        agg.entry((name.clone(), band.to_string()))
            .or_default()
            .extend(v.iter().copied());
        if name.starts_with("regle") {
            agg.entry((name.clone(), "toutes".into()))
                .or_default()
                .extend(v.iter().copied());
        }
    }
    for ((name, band), v) in &agg {
        let mut ws: Vec<f64> = v.iter().map(|e| e.w_sensor).collect();
        let mut we: Vec<f64> = v.iter().map(|e| e.w_screen).collect();
        let mut tm: Vec<f64> = v.iter().map(|e| e.t50).collect();
        let mut lo: Vec<f64> = v.iter().map(|e| e.lo.min(e.hi)).collect();
        let mut hi: Vec<f64> = v.iter().map(|e| e.lo.max(e.hi)).collect();
        let (a1, a2, a3) = quantiles(&mut ws);
        let (t1, t2, t3) = quantiles(&mut tm);
        writeln!(
            bcsv,
            "{name},{band},{},{a1:.3},{a2:.3},{a3:.3},{:.3},{t1:.3},{t2:.3},{t3:.3},{:.1},{:.1}",
            v.len(),
            quantiles(&mut we).1,
            quantiles(&mut lo).1,
            quantiles(&mut hi).1
        )
        .ok();
    }
    write(&o.out, "bords.csv", &bcsv)?;
    write(&o.out, "bords_images.csv", &edges_csv)?;
    let mut ecsv =
        String::from("position,images,sx_med,sy_med,sx_min,sx_max,u_capteur_med,v_capteur_med\n");
    for (name, v) in &scales {
        let mut a: Vec<f64> = v.iter().map(|p| p.0).collect();
        let mut b: Vec<f64> = v.iter().map(|p| p.1).collect();
        let mn = a.iter().copied().fold(f64::INFINITY, f64::min);
        let mx = a.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        writeln!(
            ecsv,
            "{name},{},{:.5},{:.5},{mn:.5},{mx:.5},{:.1},{:.1}",
            v.len(),
            quantiles(&mut a).1,
            quantiles(&mut b).1,
            quantiles(&mut v.iter().map(|p| p.2).collect::<Vec<f64>>()).1,
            quantiles(&mut v.iter().map(|p| p.3).collect::<Vec<f64>>()).1
        )
        .ok();
    }
    write(&o.out, "echelles.csv", &ecsv)?;
    // Étalonnages (H4, gains chiffrés).
    if !tracks.is_empty() {
        let mut vcsv = String::from(
            "variante,oracle,rx,ry,fenetre,code,n,k,etats,blocs,corrects,perdus,perdus_pct,mots_faux,iter_moy,gmi\n",
        );
        let mut vzcsv = String::from(
            "variante,code,zx,cellules,gmi_echantillon,erreurs_signe,llr_nuls,ber_signe\n",
        );
        let mut vtcsv = String::from(
            "variante,code,tranche,etats,blocs,corrects,perdus,perdus_pct,mots_faux\n",
        );
        // Par état évalué (rang = ligne de temps.csv, même ordre) : sélections d'états a
        // posteriori (états d'un incident de capture retirés, par exemple).
        let mut vecsv = String::from("variante,code,rang,compteur,blocs,corrects,mots_faux\n");
        writeln!(
            summary,
            "rejeu en coset par étalonnage (code : perdus / blocs) :"
        )
        .ok();
        for t in &tracks {
            let v = &o.variants[t.v];
            let cs = &codes[t.code];
            let lost = t.blocks - t.ok;
            writeln!(
                vcsv,
                "{},{},{},{},{},{},{},{},{},{},{},{lost},{:.5},{},{:.3},{:.5}",
                v.name,
                u8::from(v.oracle),
                v.cfg.rx,
                v.cfg.ry,
                v.cfg.window,
                cs.id,
                cs.n,
                cs.k,
                t.states,
                t.blocks,
                t.ok,
                100.0 * lost as f64 / t.blocks.max(1) as f64,
                t.und,
                t.iters as f64 / t.blocks.max(1) as f64,
                t.gmi_all.result().gmi
            )
            .ok();
            writeln!(
                summary,
                "  {:<22} code {} : {lost} / {} ({:.4} %), GMI {:.4}",
                v.name,
                cs.id,
                t.blocks,
                100.0 * lost as f64 / t.blocks.max(1) as f64,
                t.gmi_all.result().gmi
            )
            .ok();
            // Variantes « recale » : un état sans rééchantillonnage est sauté, l'ordre ne suit
            // plus celui des états évalués ; compteur alors inconnu (« - »).
            let aligned = t.per_state.len() == eval_counters.len();
            for (rank, x) in t.per_state.iter().enumerate() {
                let counter = if aligned {
                    eval_counters[rank].to_string()
                } else {
                    "-".to_string()
                };
                writeln!(
                    vecsv,
                    "{},{},{rank},{counter},{},{},{}",
                    v.name, cs.id, x[0], x[1], x[2]
                )
                .ok();
            }
            // Dispersion : la rafale en SLICES tranches d'états consécutifs.
            let ns = t.per_state.len();
            for k in 0..SLICES {
                let part = &t.per_state[k * ns / SLICES..(k + 1) * ns / SLICES];
                let (b, ok, und) = part.iter().fold((0u64, 0u64, 0u64), |a, x| {
                    (
                        a.0 + u64::from(x[0]),
                        a.1 + u64::from(x[1]),
                        a.2 + u64::from(x[2]),
                    )
                });
                writeln!(
                    vtcsv,
                    "{},{},{k},{},{b},{ok},{},{:.5},{und}",
                    v.name,
                    cs.id,
                    part.len(),
                    b - ok,
                    100.0 * (b - ok) as f64 / b.max(1) as f64
                )
                .ok();
            }
            if t.zonal {
                for zx in 0..ZX8 as usize {
                    let s = t.sign[zx];
                    writeln!(
                        vzcsv,
                        "{},{},{zx},{},{:.5},{},{},{:.6}",
                        v.name,
                        cs.id,
                        s[2],
                        t.gmi[zx].result().gmi,
                        s[0],
                        s[1],
                        (s[0] as f64 + 0.5 * s[1] as f64) / s[2].max(1) as f64
                    )
                    .ok();
                }
            }
        }
        write(&o.out, "variantes.csv", &vcsv)?;
        write(&o.out, "variantes_zones.csv", &vzcsv)?;
        write(&o.out, "variantes_tranches.csv", &vtcsv)?;
        write(&o.out, "variantes_etats.csv", &vecsv)?;
        // Égaliseur du produit contre le prototype (lot L8c).
        let mut pcsv = String::from(
            "variante,code,etats,valeurs_comparees,valeurs_differentes,etats_ecartes,\
             reglages_du_prototype\n",
        );
        for t in tracks
            .iter()
            .filter(|t| o.variants[t.v].transform == Transform::IsiProduit)
        {
            let v = &o.variants[t.v];
            let cs = &codes[t.code];
            // Variante moins chère (réglages ≠ prototype) : écart attendu, donné pour mesure.
            let same = v.neq == product_eq_config();
            writeln!(
                pcsv,
                "{},{},{},{},{},{},{}",
                v.name,
                cs.id,
                t.states,
                t.cmp[0],
                t.cmp[1],
                t.cmp[2],
                if same { "oui" } else { "non" }
            )
            .ok();
            writeln!(
                summary,
                "  {:<22} code {} : égaliseur du produit contre prototype{} : {} valeurs souples \
                 différentes (bits) sur {} ; états écartés de la fenêtre {}",
                v.name,
                cs.id,
                if same { "" } else { " (réglages différents)" },
                t.cmp[1],
                t.cmp[0],
                t.cmp[2]
            )
            .ok();
        }
        if pcsv.lines().count() > 1 {
            write(&o.out, "produit_prototype.csv", &pcsv)?;
        }
    }
    writeln!(
        summary,
        "durée {:.1} s ; fils rayon {}",
        t_all.elapsed().as_secs_f64(),
        rayon::current_num_threads()
    )
    .ok();
    write(&o.out, "summary.txt", &summary)?;
    print!("{summary}");
    Ok(())
}

fn nz(x: f64) -> f64 {
    if x.is_finite() {
        x
    } else {
        0.0
    }
}

#[allow(clippy::too_many_arguments)]
fn process_track(
    t: &mut Track,
    variants: &[Variant],
    codes: &[CodeSpec],
    perm: &[u32],
    z8: &[u8],
    gref: &GridRef<'_>,
    st0: &AssembledState,
    st2: Option<&AssembledState>,
    truth: &RefState,
    all_known: Option<&[KnownCell]>,
    reset: bool,
) {
    let v = &variants[t.v];
    if reset {
        t.cal = PilotCalibrator::new(v.cfg);
        t.isi_hist.clear();
        t.prod_eq = product_eq(v);
    }
    let st: &AssembledState = match v.transform {
        Transform::Recale => match st2 {
            Some(x) => x,
            None => return,
        },
        _ => st0,
    };
    let cs = &codes[t.code];
    let used = cs.blocks * cs.n;
    let tail: Vec<KnownCell>;
    let known: &[KnownCell] = if v.oracle {
        all_known.unwrap_or(&[])
    } else {
        tail = perm[used..]
            .iter()
            .map(|&c| KnownCell {
                cell: c,
                bit: truth.bit(c as usize),
            })
            .collect();
        &tail
    };
    // Égaliseur à voisinage (variantes « isi »).
    let owned: AssembledState;
    let st: &AssembledState = if matches!(
        v.transform,
        Transform::IsiOracle
            | Transform::IsiAveugle
            | Transform::IsiAveugleGauche
            | Transform::IsiProduit
    ) {
        let (fd, fp) = gref.features(st);
        let nz = (ISI_ZONES.0 * ISI_ZONES.1) as usize;
        let mut cur = vec![[0f64; 20]; nz];
        let zd = |i: usize| {
            let (cx, cy) = gref.pos[i];
            gref.isi_zone(cx, cy)
        };
        let zp = |idx: usize| {
            let (px, py) = gref.g.pilot_cell(idx as u32);
            gref.isi_zone(px, py)
        };
        for (idx, f) in fp.iter().enumerate() {
            if st.pilot_nobs[idx] > 0 {
                isi_add(&mut cur[zp(idx)], f, st.pilot_level[idx] & 1);
            }
        }
        if v.transform == Transform::IsiOracle {
            for (i, f) in fd.iter().enumerate() {
                if st.nobs[i] > 0 {
                    isi_add(&mut cur[zd(i)], f, truth.bit(i));
                }
            }
        } else {
            for &c in &perm[used..] {
                let i = c as usize;
                if st.nobs[i] > 0 {
                    isi_add(&mut cur[zd(i)], &fd[i], truth.bit(i));
                }
            }
        }
        let w: Vec<[f64; 4]> = if v.transform == Transform::IsiOracle {
            cur.iter().map(isi_solve).collect()
        } else {
            t.isi_hist.push_back(cur);
            while t.isi_hist.len() > ISI_WINDOW {
                t.isi_hist.pop_front();
            }
            (0..nz)
                .map(|z| {
                    let mut a = [0f64; 20];
                    for h in &t.isi_hist {
                        for k in 0..20 {
                            a[k] += h[z][k];
                        }
                    }
                    isi_solve(&a)
                })
                .collect()
        };
        let ap = |w: &[f64; 4], f: &[f32; 3]| -> f32 {
            if f[0].is_finite() {
                (w[0] + w[1] * f64::from(f[0]) + w[2] * f64::from(f[1]) + w[3] * f64::from(f[2]))
                    as f32
            } else {
                f32::NAN
            }
        };
        // Zones corrigées : toutes, ou les seules colonnes de gauche.
        let fix = |z: usize| {
            v.transform != Transform::IsiAveugleGauche
                || z % (ISI_ZONES.0 as usize) < ISI_LEFT_COLUMNS
        };
        let mut x = st.clone();
        x.soft = fd
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let z = zd(i);
                if fix(z) {
                    ap(&w[z], f)
                } else {
                    st.soft[i]
                }
            })
            .collect();
        x.pilot_soft = fp
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let z = zp(i);
                if fix(z) {
                    ap(&w[z], f)
                } else {
                    st.pilot_soft[i]
                }
            })
            .collect();
        // Égaliseur du produit : mêmes entrées ; ses sorties remplacent celles du prototype,
        // comparées au bit près.
        if let Some(eq) = t.prod_eq.as_mut() {
            let (pst, _) = eq.equalize(st, known, gref.pos);
            let pairs = pst
                .soft
                .iter()
                .zip(&x.soft)
                .chain(pst.pilot_soft.iter().zip(&x.pilot_soft));
            for (a, b) in pairs {
                t.cmp[0] += 1;
                t.cmp[1] += u64::from(a.to_bits() != b.to_bits());
            }
            x.soft.clone_from(&pst.soft);
            x.pilot_soft.clone_from(&pst.pilot_soft);
        }
        owned = x;
        &owned
    } else {
        st
    };
    let Some(cal) = t.cal.as_mut() else {
        return;
    };
    let (llr, rep) = cal.calibrate_with_known(st, known);
    if (rep.agreeing_state as f64) < MIN_REFERENCE_AGREEMENT * rep.pilots_state as f64 {
        cal.discard_last();
        // Produit (`Ff1StateDecoder`) : l'état sort aussi de la fenêtre de l'égaliseur ; même
        // retrait sur le prototype recalculé de la piste, pour une comparaison à l'identique.
        if let Some(eq) = t.prod_eq.as_mut() {
            eq.discard_last();
            t.isi_hist.pop_back();
            t.cmp[2] += 1;
        }
    }
    if t.zonal {
        for (i, (&l, &nobs)) in llr.iter().zip(&st.nobs).enumerate() {
            if nobs == 0 {
                continue;
            }
            let s = if truth.bit(i) == 1 {
                -i32::from(l)
            } else {
                i32::from(l)
            };
            let zx = usize::from(z8[i]);
            let a = &mut t.sign[zx];
            a[2] += 1;
            if s < 0 {
                a[0] += 1;
            } else if s == 0 {
                a[1] += 1;
            }
            if i % 4 == 0 {
                let sv = s as f32 / LLR_SCALE;
                t.gmi[zx].add(sv);
                t.gmi_all.add(sv);
            }
        }
    }
    let stream: Vec<i8> = perm[..used]
        .iter()
        .map(|&c| {
            let v = llr[c as usize];
            if truth.bit(c as usize) == 1 {
                v.saturating_neg()
            } else {
                v
            }
        })
        .collect();
    let blocks: Vec<&[i8]> = stream.chunks(cs.n).collect();
    let res = decode_int(&cs.code, &blocks);
    if std::env::var_os("FF1EDGE_DEBUG").is_some() && t.states == 0 {
        let neg = stream.iter().filter(|&&x| x < 0).count();
        let zero = stream.iter().filter(|&&x| x == 0).count();
        let mag =
            stream.iter().map(|&x| i64::from(x).abs()).sum::<i64>() as f64 / stream.len() as f64;
        eprintln!(
            "debug {} code {} : {} cellules, négatifs {neg}, nuls {zero}, |LLR| moyen {mag:.1}, n {} k {} code.n {} ; ok {}",
            v.name, cs.id, stream.len(), cs.n, cs.k, cs.code.n(), res.iter().filter(|r| r.0).count()
        );
    }
    t.per_state.push([
        res.len() as u32,
        res.iter().filter(|r| r.0).count() as u32,
        res.iter().filter(|r| r.1).count() as u32,
    ]);
    t.states += 1;
    t.blocks += res.len() as u64;
    t.ok += res.iter().filter(|r| r.0).count() as u64;
    t.und += res.iter().filter(|r| r.1).count() as u64;
    t.iters += res.iter().map(|r| u64::from(r.2)).sum::<u64>();
}

// ---------------------------------------------------------------------------------------------
// Captures de cadrage (trame du labo, lab-frame v2).

/// Commande `ff1-edge-lab` : bords des règles et des marqueurs, échelles, sur des captures de la
/// trame du labo (géométrie lab-frame v2 de l'écran `--screen`).
pub fn run_lab(args: &[String]) -> Res<()> {
    let mut caps: Vec<PathBuf> = Vec::new();
    let mut screen = (3200u32, 2000u32);
    let mut out = PathBuf::new();
    let mut i = 0;
    while i < args.len() {
        let v = args.get(i + 1).cloned().ok_or("valeur manquante")?;
        match args[i].as_str() {
            "--capture" => caps.push(v.into()),
            "--screen" => screen = parse_pair(&v, "--screen")?,
            "--out" => out = v.into(),
            x => return Err(format!("option inconnue {x}")),
        }
        i += 2;
    }
    if caps.is_empty() || out.as_os_str().is_empty() {
        return Err("--capture (au moins un) et --out exigés".into());
    }
    let layout = FrameLayout::lab_v2(screen.0, screen.1).ok_or("écran")?;
    let mut flat_csv = String::from(
        "jeu,images_uniformes,zx,zy,rapport_au_centre_q1,rapport_au_centre_med,rapport_au_centre_q3
",
    );
    let mut csv = String::from(
        "jeu,images,verrouillees,mesure,n,largeur_capteur_q1,largeur_capteur_med,largeur_capteur_q3,\
         largeur_ecran_med,milieu_ecran_med,plateau_noir_med,plateau_blanc_med,sx_med,sy_med\n",
    );
    for cap in &caps {
        let name = cap
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let frames = crate::read_frames(cap)?;
        let meta: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(cap.join("meta.json")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let (w, h) = (
            meta["width"].as_u64().ok_or("width")? as usize,
            meta["height"].as_u64().ok_or("height")? as usize,
        );
        let mut luma = crate::LumaReader {
            f: File::open(cap.join("luma.raw")).map_err(|e| e.to_string())?,
            plane: w * h,
        };
        let mut loc = Locator::default();
        let mut buf = Vec::new();
        let mut all: BTreeMap<String, Vec<Edge>> = BTreeMap::new();
        let mut sc: BTreeMap<&'static str, Vec<(f64, f64, f64, f64)>> = BTreeMap::new();
        let mut locked = 0;
        // Aplats : profil de luminance (zones 8 × 5 de la zone de données) des images uniformes.
        let mut flats: Vec<[f64; 40]> = Vec::new();
        for rec in &frames {
            luma.read(rec, &mut buf)?;
            let sensor = Sensor::new(&buf, w, h).ok_or("image")?;
            let Some(fg) = loc.locate(&sensor, &layout) else {
                continue;
            };
            locked += 1;
            for (n, _, e) in frame_edges(&sensor, &fg, &layout) {
                all.entry(n).or_default().push(e);
            }
            for (n, a, b, u, v) in frame_scales(&fg, &layout) {
                sc.entry(n).or_default().push((a, b, u, v));
            }
            let dz = layout.data;
            let mut zm = [0f64; 40];
            let mut uniform = true;
            for zy in 0..5u32 {
                for zx in 0..8u32 {
                    let (mut s1, mut s2, mut n) = (0f64, 0f64, 0f64);
                    let (xa, ya) = (dz.x0 + zx * dz.w() / 8, dz.y0 + zy * dz.h() / 5);
                    let (xb, yb) = (dz.x0 + (zx + 1) * dz.w() / 8, dz.y0 + (zy + 1) * dz.h() / 5);
                    let mut y = ya + 8;
                    while y + 8 < yb {
                        let mut x = xa + 8;
                        while x + 8 < xb {
                            if let Some(v) = fg
                                .map(f64::from(x), f64::from(y))
                                .and_then(|(u, v)| sensor.y(u, v))
                            {
                                let v = f64::from(v);
                                s1 += v;
                                s2 += v * v;
                                n += 1.0;
                            }
                            x += 8;
                        }
                        y += 8;
                    }
                    let mu = s1 / n.max(1.0);
                    let sd = (s2 / n.max(1.0) - mu * mu).max(0.0).sqrt();
                    zm[(zy * 8 + zx) as usize] = mu;
                    // Uniforme : dispersion propre à la zone faible devant son niveau.
                    uniform &= n > 10.0 && sd < 6.0 + 0.04 * mu;
                }
            }
            if uniform && zm[2 * 8 + 3] > 60.0 {
                flats.push(zm);
            }
        }
        if !flats.is_empty() {
            let mut fcsv = String::new();
            for zy in 0..5usize {
                for zx in 0..8usize {
                    let mut r: Vec<f64> = flats
                        .iter()
                        .map(|z| z[zy * 8 + zx] / (0.5 * (z[2 * 8 + 3] + z[2 * 8 + 4])))
                        .collect();
                    let (q1, q2, q3) = quantiles(&mut r);
                    writeln!(
                        fcsv,
                        "{name},{},{zx},{zy},{q1:.4},{q2:.4},{q3:.4}",
                        flats.len()
                    )
                    .ok();
                }
            }
            flat_csv.push_str(&fcsv);
        }
        let sx_of = |k: &str| -> (f64, f64) {
            let v = sc.get(k).cloned().unwrap_or_default();
            let mut a: Vec<f64> = v.iter().map(|p| p.0).collect();
            let mut b: Vec<f64> = v.iter().map(|p| p.1).collect();
            (quantiles(&mut a).1, quantiles(&mut b).1)
        };
        for (n, v) in &all {
            let mut ws: Vec<f64> = v.iter().map(|e| e.w_sensor).collect();
            let mut we: Vec<f64> = v.iter().map(|e| e.w_screen).collect();
            let mut tm: Vec<f64> = v.iter().map(|e| e.t50).collect();
            let mut lo: Vec<f64> = v.iter().map(|e| e.lo.min(e.hi)).collect();
            let mut hi: Vec<f64> = v.iter().map(|e| e.lo.max(e.hi)).collect();
            let (a1, a2, a3) = quantiles(&mut ws);
            let key = if n.contains("gauche") || n == "marqueur0_g" || n == "marqueur3_g" {
                "gauche"
            } else if n.contains("droite") || n == "marqueur1_d" || n == "marqueur2_d" {
                "droite"
            } else {
                "centre"
            };
            let (sxv, syv) = sx_of(key);
            writeln!(
                csv,
                "{name},{},{locked},{n},{},{a1:.3},{a2:.3},{a3:.3},{:.3},{:.3},{:.1},{:.1},{sxv:.5},{syv:.5}",
                frames.len(),
                v.len(),
                quantiles(&mut we).1,
                quantiles(&mut tm).1,
                quantiles(&mut lo).1,
                quantiles(&mut hi).1
            )
            .ok();
        }
        for (n, v) in &sc {
            let mut a: Vec<f64> = v.iter().map(|p| p.0).collect();
            let mut b: Vec<f64> = v.iter().map(|p| p.1).collect();
            writeln!(
                csv,
                "{name},{},{locked},echelle_{n},{},,,,,,{:.1},{:.1},{:.5},{:.5}",
                frames.len(),
                v.len(),
                quantiles(&mut v.iter().map(|p| p.2).collect::<Vec<f64>>()).1,
                quantiles(&mut v.iter().map(|p| p.3).collect::<Vec<f64>>()).1,
                quantiles(&mut a).1,
                quantiles(&mut b).1
            )
            .ok();
        }
        eprintln!("{name} : {locked} / {} images verrouillées", frames.len());
    }
    std::fs::write(&out, csv).map_err(|e| e.to_string())?;
    let mut fo = out.clone().into_os_string();
    fo.push(".aplats.csv");
    std::fs::write(PathBuf::from(fo), flat_csv).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Réglages par défaut de l'égaliseur du produit = prototype (zones, fenêtre) ; variantes
    /// moins chères du produit lues après `isi-produit:`.
    #[test]
    fn product_variants() {
        assert_eq!(product_eq_config(), NeighborEqConfig::default());
        let v = parse_variant("isi-produit+produit").unwrap();
        assert!(v.transform == Transform::IsiProduit);
        assert_eq!(v.neq, product_eq_config());
        let v = parse_variant("isi-produit:f32:k2+produit").unwrap();
        assert!(v.transform == Transform::IsiProduit);
        assert!(v.neq.apply_f32);
        assert_eq!(v.neq.learn_every, 2);
        assert_eq!(v.name, "isi-produit:f32:k2+produit");
        assert!(parse_variant("isi-produit:k0+produit").is_err());
        assert!(parse_variant("isi-produitx+produit").is_err());
        assert_eq!(
            parse_variant("isi-aveugle+produit").unwrap().neq,
            product_eq_config()
        );
    }
}
