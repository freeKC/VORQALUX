//! Évaluation HORS LIGNE de codes à décision souple sur les captures (CODES.md).
//!
//! Principe (« rejeu du codage ») : une condition affiche des bits CONNUS (flux pseudo-aléatoire
//! `STREAM_DATA` des conditions non codées, mots RS des conditions codées). Un code linéaire
//! binaire `C` dont les mots sont brouillés par une séquence connue `s` (code en coset : on émet
//! `c ⊕ s`) peut avoir émis exactement ces bits `t` : il suffit que `s = t ⊕ c`. Le décodeur
//! du récepteur retire `s` en multipliant chaque LLR par `1 − 2 s_i` ; pour un décodeur
//! symétrique (min-somme, RS à syndromes), décoder `c` sous ce brouillage revient EXACTEMENT à
//! décoder le mot nul à partir des LLR `λ_i · (1 − 2 t_i)` : le succès ne dépend pas du mot `c`
//! choisi. On mesure donc, sur les captures, le taux d'erreur de bloc de n'importe quel code
//! sans l'avoir affiché ; les mêmes captures servent à tous les codes.
//!
//! Chaîne : [`soft_sink`] reçoit de l'analyse ([`crate::analyze::analyze_capture_with`]) les
//! décisions de chaque observation et garde la meilleure observation de chaque occurrence
//! (visite, état) — même règle que `brut_recu_correct` (METRIQUES.md §2) ; [`evaluate`]
//! calibre les LLR ([`crate::llr`]) sur les états de parité opposée (données disjointes),
//! estime GMI et information, puis décode chaque code sur chaque entrelacement.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use rayon::prelude::*;
use serde::Serialize;
pub use vq_wire::RsCodec;

use crate::analyze::{
    cluster_wilson95, states_wilson95, wilson95, AnalysisReport, CondReport, SoftObservation,
    SoftSink,
};
use crate::error::LabResult;
use crate::ldpc::{permutation, DecodeScratch, LdpcCode, MinSum};
use crate::llr::{GmiAccum, GmiResult, LlrKind, ModelFit, SymbolModel};
use crate::metrics::MiHistogram;
use crate::modulation::SymbolClass;
use crate::output::{context_values, CONTEXT_COLUMNS};
use crate::prng::mix64;

/// Bit effacé (symbole non observé).
pub const ERASED: u8 = 2;

/// Meilleure observation d'une occurrence (visite, état).
#[derive(Clone, Debug)]
struct Occ {
    valid: usize,
    /// Valeur souple par symbole (`NaN` = non observé).
    soft: Vec<f32>,
    /// `émis | ((décidé ⊕ émis) << 4)` par symbole (bits ≤ 4).
    sym: Vec<u8>,
}

/// Décisions conservées d'une condition.
#[derive(Clone, Debug, Default)]
pub struct CondSoft {
    /// Bits par symbole.
    pub bits: u32,
    /// Condition codée (bits émis = mots RS).
    pub coded: bool,
    /// Classes du démodulateur.
    pub classes: Vec<SymbolClass>,
    /// Plage souple du démodulateur.
    pub soft_range: (f32, f32),
    /// Symboles par état.
    pub symbols: usize,
    /// Observations reçues.
    pub observations: u64,
    occ: BTreeMap<(u32, u32), Occ>,
}

/// Magasin des décisions (meilleure observation par occurrence).
#[derive(Clone, Debug, Default)]
pub struct SoftStore {
    /// Conditions retenues (toutes si `None`).
    pub filter: Option<BTreeSet<u16>>,
    /// Décisions par condition.
    pub conds: BTreeMap<u16, CondSoft>,
    /// Conditions ignorées (symboles de plus de 4 bits).
    pub skipped: BTreeSet<u16>,
}

impl SoftStore {
    /// Magasin limité aux conditions `filter` (toutes si `None`).
    pub fn new(filter: Option<BTreeSet<u16>>) -> SoftStore {
        SoftStore {
            filter,
            ..Default::default()
        }
    }

    /// Ajoute une observation (garde la meilleure de chaque occurrence, choisie sans la vérité
    /// terrain : le plus de symboles observés, la première à égalité).
    pub fn add(&mut self, o: &SoftObservation<'_>) {
        if self.filter.as_ref().is_some_and(|f| !f.contains(&o.cond)) {
            return;
        }
        if o.bits > 4 || o.decisions.len() != o.truth.len() {
            self.skipped.insert(o.cond);
            return;
        }
        let c = self.conds.entry(o.cond).or_insert_with(|| CondSoft {
            bits: o.bits,
            coded: o.coded,
            classes: o.classes.to_vec(),
            soft_range: o.soft_range,
            symbols: o.truth.len(),
            ..Default::default()
        });
        c.observations += 1;
        let valid = o
            .decisions
            .iter()
            .filter(|d| d.valid && d.soft.is_finite())
            .count();
        if c.occ
            .get(&(o.visit, o.state))
            .is_some_and(|x| x.valid >= valid)
        {
            return;
        }
        let mask = ((1u32 << o.bits) - 1) as u16;
        let mut soft = Vec::with_capacity(o.truth.len());
        let mut sym = Vec::with_capacity(o.truth.len());
        for (d, &t) in o.decisions.iter().zip(o.truth) {
            let ok = d.valid && d.soft.is_finite();
            soft.push(if ok { d.soft } else { f32::NAN });
            let t = t & mask;
            sym.push((t | (((d.symbol ^ t) & mask) << 4)) as u8);
        }
        c.occ.insert((o.visit, o.state), Occ { valid, soft, sym });
    }

    /// Mémoire des décisions conservées (octets) : 5 octets (`f32` souple + `u8` symbole) par
    /// symbole et par occurrence, pour TOUTES les conditions retenues à la fois. Croît avec la
    /// durée du jeu : pour une longue séance, évaluer par lots (`vqlab codes --batch`).
    pub fn bytes(&self) -> u64 {
        self.conds
            .values()
            .map(|c| c.occ.len() as u64 * c.symbols as u64 * 5)
            .sum()
    }

    /// Mémoire de travail supplémentaire de l'évaluation, pour la plus grosse condition (octets) :
    /// LLR `f32` et erreur `u8` par bit et par occurrence (5 octets par bit), plus une copie des
    /// flux pour un entrelacement permuté ou concaténé (5 octets par bit).
    pub fn eval_bytes(&self) -> u64 {
        self.conds
            .values()
            .map(|c| c.occ.len() as u64 * c.symbols as u64 * u64::from(c.bits) * 10)
            .max()
            .unwrap_or(0)
    }
}

/// Réunit les rapports de plusieurs lots de conditions (`vqlab codes --batch`) : chaque lot a
/// relu le jeu avec son propre filtre, les conditions sont disjointes.
pub fn merge_reports(parts: Vec<CodesReport>) -> Option<CodesReport> {
    let mut it = parts.into_iter();
    let mut r = it.next()?;
    for p in it {
        r.classes.extend(p.classes);
        r.codes.extend(p.codes);
        r.states.extend(p.states);
        r.notes.extend(p.notes);
        r.wall_s += p.wall_s;
        for l in p.ldpc {
            if !r.ldpc.iter().any(|x| x.name == l.name) {
                r.ldpc.push(l);
            }
        }
    }
    Some(r)
}

/// Observateur à brancher sur l'analyse ; le magasin se relit après `analyze_capture_with`.
pub fn soft_sink(store: Arc<Mutex<SoftStore>>) -> SoftSink {
    Box::new(move |o: &SoftObservation<'_>| {
        if let Ok(mut s) = store.lock() {
            s.add(o);
        }
    })
}

/// Entrelacement des bits d'un mot de code.
///
/// Deux empaquetages : par état (`aucun`, `etat` : les bits de fin d'état, moins d'un mot, sont
/// perdus à chaque état) et par groupe de `K` états concaténés (`suiteK`, `etatsK` : perte une
/// fois par groupe). Pour isoler l'effet de la PERMUTATION, comparer à empaquetage égal :
/// `aucun` contre `etat`, `suiteK` contre `etatsK` (CODES.md §2.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Interleave {
    /// Bits consécutifs dans l'ordre des symboles.
    None,
    /// Permutation pseudo-aléatoire fixe des bits de l'état.
    State,
    /// Bits de `K` états consécutifs d'une même visite concaténés, SANS permutation (témoin
    /// d'empaquetage de `States(K)`).
    Concat(u32),
    /// Permutation des bits de `K` états consécutifs d'une même visite.
    States(u32),
}

impl Interleave {
    /// Nom (`aucun`, `etat`, `suiteK`, `etatsK`).
    pub fn name(self) -> String {
        match self {
            Interleave::None => "aucun".into(),
            Interleave::State => "etat".into(),
            Interleave::Concat(k) => format!("suite{k}"),
            Interleave::States(k) => format!("etats{k}"),
        }
    }

    /// Analyse `aucun`, `etat`, `suiteK`, `etatsK` (K ≥ 2).
    pub fn parse(s: &str) -> Option<Interleave> {
        match s {
            "aucun" | "none" => Some(Interleave::None),
            "etat" | "état" | "state" => Some(Interleave::State),
            _ => {
                if let Some(k) = s.strip_prefix("suite").or_else(|| s.strip_prefix("concat")) {
                    let k: u32 = k.parse().ok()?;
                    return (k >= 2).then_some(Interleave::Concat(k));
                }
                let k: u32 = s
                    .strip_prefix("etats")
                    .or_else(|| s.strip_prefix("états"))
                    .or_else(|| s.strip_prefix("states"))?
                    .parse()
                    .ok()?;
                (k >= 2).then_some(Interleave::States(k))
            }
        }
    }

    /// Variante de même empaquetage sans permutation (`etat` → `aucun`, `etatsK` → `suiteK`).
    pub fn packing_twin(self) -> Interleave {
        match self {
            Interleave::State => Interleave::None,
            Interleave::States(k) => Interleave::Concat(k),
            x => x,
        }
    }
}

/// Code évalué.
#[derive(Clone, Debug)]
pub enum CodeSpec {
    /// LDPC, décodage min-somme normalisé souple.
    Ldpc(Arc<LdpcCode>),
    /// RS(255, k) octets, décision dure du démodulateur (comme le mode codé).
    RsHard(RsCodec),
    /// RS(255, k), décision dure + effacements des octets les moins fiables (essais successifs,
    /// CRC supposé parfait pour rejeter une mauvaise correction).
    RsErasures(RsCodec),
}

impl CodeSpec {
    /// Nom.
    pub fn name(&self) -> String {
        match self {
            CodeSpec::Ldpc(c) => c.name(),
            CodeSpec::RsHard(c) => format!("RS({},{}) dur", c.n(), c.k()),
            CodeSpec::RsErasures(c) => format!("RS({},{}) eff", c.n(), c.k()),
        }
    }

    /// Famille (`ldpc`, `rs_dur`, `rs_eff`).
    pub fn family(&self) -> &'static str {
        match self {
            CodeSpec::Ldpc(_) => "ldpc",
            CodeSpec::RsHard(_) => "rs_dur",
            CodeSpec::RsErasures(_) => "rs_eff",
        }
    }

    /// Bits par mot.
    pub fn n_bits(&self) -> usize {
        match self {
            CodeSpec::Ldpc(c) => c.n,
            CodeSpec::RsHard(c) | CodeSpec::RsErasures(c) => 8 * c.n(),
        }
    }

    /// Bits d'information par mot.
    pub fn k_bits(&self) -> usize {
        match self {
            CodeSpec::Ldpc(c) => c.k,
            CodeSpec::RsHard(c) | CodeSpec::RsErasures(c) => 8 * c.k(),
        }
    }
}

/// Liste de codes par défaut : LDPC des longueurs × rendements, RS(255, k) dur et à
/// effacements pour chaque `k`.
pub fn build_codes(
    lengths: &[usize],
    rates: &[(u32, u32)],
    rs_k: &[usize],
) -> Result<Vec<CodeSpec>, String> {
    let mut v = Vec::new();
    for &n in lengths {
        for &(a, b) in rates {
            let c = LdpcCode::standard(n, a, b).map_err(|e| e.to_string())?;
            v.push(CodeSpec::Ldpc(Arc::new(c)));
        }
    }
    for &k in rs_k {
        let c = RsCodec::new(255, k).map_err(|e| e.to_string())?;
        v.push(CodeSpec::RsHard(c.clone()));
        v.push(CodeSpec::RsErasures(c));
    }
    Ok(v)
}

/// Options de l'évaluation.
#[derive(Clone, Debug)]
pub struct CodesOptions {
    /// Modèle des LLR utilisés pour décoder.
    pub llr: LlrKind,
    /// Entrelacements comparés.
    pub interleaves: Vec<Interleave>,
    /// Décodeur LDPC.
    pub decoder: MinSum,
    /// Blocs décodés au plus par (condition, classe, code, entrelacement) ; échantillon
    /// régulier au-delà.
    pub max_blocks: usize,
    /// Premier lot : si aucun de ses blocs n'est décodé, l'évaluation s'arrête (taux de succès
    /// borné par l'intervalle de Wilson de ce lot).
    pub first_batch: usize,
    /// Graine des permutations d'entrelacement.
    pub seed: u64,
}

impl Default for CodesOptions {
    fn default() -> Self {
        CodesOptions {
            llr: LlrKind::Gauss,
            interleaves: vec![
                Interleave::None,
                Interleave::State,
                Interleave::Concat(3),
                Interleave::States(3),
            ],
            decoder: MinSum::default(),
            max_blocks: 4000,
            first_batch: 256,
            seed: 0x434F_4445_5300_0001,
        }
    }
}

/// Bilan d'une classe de symboles d'une condition (calibration, GMI, information).
#[derive(Clone, Debug, Serialize)]
pub struct ClassEval {
    /// Indice de condition.
    pub cond: u16,
    /// Étiquette.
    pub label: String,
    /// Modulation.
    pub modulation: String,
    /// Démodulateur.
    pub decoder: String,
    /// `prbs` (non codée) ou `rs` (bits émis = mots RS de la condition codée).
    pub data: &'static str,
    /// Classe (`*` = tous les symboles).
    pub class: String,
    /// Symboles de la classe par état.
    pub symbols_per_state: usize,
    /// Bits par symbole.
    pub bits: u32,
    /// Occurrences (visite, état) observées.
    pub occurrences: u64,
    /// États affichés (base de temps, METRIQUES.md §1).
    pub states_displayed: u64,
    /// Durée d'affichage (s).
    pub duration_s: f64,
    /// Symboles observés (meilleure observation de chaque occurrence).
    pub symbols_observed: u64,
    /// Partage étalonnage / évaluation : `etats` (parité de l'état) ou `symboles` (repli).
    pub calib_split: &'static str,
    /// Taux d'erreur binaire des décisions dures du démodulateur (meilleures observations).
    pub ber_hard: f64,
    /// Information mutuelle plug-in (bits / symbole, METRIQUES.md §5).
    pub mi_plugin_bits: f64,
    /// Information mutuelle Miller-Madow (bits / symbole).
    pub mi_bits: f64,
    /// Information plug-in à la résolution du modèle `hist` (`llr::hist_bins` cases, deux fois
    /// plus fine que METRIQUES.md §5 : la quantification grossière perd de l'information).
    pub mi_fine_plugin_bits: f64,
    /// Même information, Miller-Madow (bits / symbole).
    pub mi_fine_bits: f64,
    /// Borne d'information retenue : `max(I, I fine, GMI gauss et hist à s = 1 et s_opt)`
    /// (bits / symbole). Chacune de ces grandeurs minore l'information vraie (aux erreurs
    /// d'estimation près) : leur maximum est la meilleure estimation disponible.
    pub bound_bits: f64,
    /// GMI des LLR gaussiens.
    pub gmi_gauss: GmiResult,
    /// GMI des LLR par histogramme.
    pub gmi_hist: GmiResult,
    /// GMI (s = 1) des LLR utilisés pour décoder (bits / symbole).
    pub gmi_bits: f64,
    /// Débit brut affiché de la classe (bit/s).
    pub brut_affiche_bit_s: f64,
    /// `mi_bits × symboles observés / T` (bit/s).
    pub information_bit_s: f64,
    /// `bound_bits × symboles observés / T` (bit/s).
    pub bound_bit_s: f64,
    /// `gmi_bits × symboles observés / T` (bit/s).
    pub gmi_bit_s: f64,
}

/// Résultat d'un code sur une classe et un entrelacement.
#[derive(Clone, Debug, Serialize)]
pub struct CodeEval {
    /// Indice de condition.
    pub cond: u16,
    /// Étiquette.
    pub label: String,
    /// Classe.
    pub class: String,
    /// Entrelacement.
    pub interleave: String,
    /// Code.
    pub code: String,
    /// Famille.
    pub family: &'static str,
    /// Bits par mot.
    pub n_bits: usize,
    /// Bits d'information par mot.
    pub k_bits: usize,
    /// Blocs affichés pendant la capture.
    pub blocks_displayed: u64,
    /// Blocs d'occurrences jamais observées (perdus sans décodage).
    pub blocks_lost: u64,
    /// Blocs décodables (occurrences observées).
    pub blocks_eval: u64,
    /// Blocs effectivement décodés (échantillon).
    pub blocks_decoded: u64,
    /// Blocs décodés rendus au mot nul.
    pub ok_decoded: u64,
    /// Blocs convergés vers un AUTRE mot de code (erreur non détectée par le code seul).
    pub undetected: u64,
    /// Itérations moyennes (LDPC).
    pub iter_mean: f64,
    /// Blocs corrects estimés (`ok_decoded × blocks_eval / blocks_decoded`).
    pub blocks_ok: f64,
    /// Taux d'erreur de bloc `1 − blocs corrects / blocs affichés`.
    pub bler: f64,
    /// Intervalle à 95 % du taux d'erreur de bloc, par grappes d'états (`cluster_wilson95` :
    /// les blocs d'un même état réussissent ou échouent ensemble).
    pub bler_ci95: (f64, f64),
    /// Même intervalle, blocs supposés indépendants (Wilson ; trop étroit si corrélés).
    pub bler_ci95_blocks: (f64, f64),
    /// Intervalle CONSERVATEUR à 95 % du taux d'erreur de bloc ([`states_wilson95`] : chaque
    /// grappe compte pour un tirage, quelle que soit la corrélation de ses blocs).
    pub bler_ci95_states: (f64, f64),
    /// Grappes (flux : un état, ou K états) des blocs décodés.
    pub clusters: u64,
    /// Effectif efficace de l'intervalle par grappes (Kish, borné à `[m, Σn]`).
    pub n_eff: f64,
    /// Effectif de l'intervalle conservateur (`(Σn)² / Σn²`, = `clusters` à grappes égales).
    pub m_eff: f64,
    /// Débit utile atteignable `blocs corrects × k / T` (octet/s).
    pub utile_octet_s: f64,
    /// Intervalle à 95 % du débit utile (octet/s), par grappes.
    pub utile_ci95_octet_s: (f64, f64),
    /// Intervalle CONSERVATEUR à 95 % du débit utile (octet/s, [`states_wilson95`]).
    pub utile_ci95_states_octet_s: (f64, f64),
    /// Débit de décodage par fil (Mbit codés / s de calcul, ce PC).
    pub decode_mbit_s: f64,
}

/// Résultat d'un code sur UN flux d'une classe : une occurrence (visite, état) pour `aucun` et
/// `etat`, un groupe d'états consécutifs d'une visite pour `suiteK` et `etatsK`, ou un état
/// affiché jamais observé (`observed = false`, état inconnu, blocs perdus sans décodage).
#[derive(Clone, Debug, Serialize)]
pub struct StateEval {
    /// Indice de condition.
    pub cond: u16,
    /// Étiquette.
    pub label: String,
    /// Classe.
    pub class: String,
    /// Entrelacement.
    pub interleave: String,
    /// Code.
    pub code: String,
    /// Famille.
    pub family: &'static str,
    /// Bits par mot.
    pub n_bits: usize,
    /// Bits d'information par mot.
    pub k_bits: usize,
    /// `(visite, premier état, dernier état)` du flux ; `None` pour un état jamais observé.
    pub key: Option<(u32, u32, u32)>,
    /// Blocs du flux (affichés).
    pub blocks: u64,
    /// Blocs décodés (échantillon des LDPC).
    pub decoded: u64,
    /// Blocs décodés rendus au mot nul.
    pub ok: u64,
}

/// Caractéristiques d'un code LDPC évalué.
#[derive(Clone, Debug, Serialize)]
pub struct LdpcInfo {
    /// Nom.
    pub name: String,
    /// Longueur.
    pub n: usize,
    /// Information.
    pub k: usize,
    /// Profil des colonnes d'information.
    pub profile: String,
    /// Graine.
    pub seed: u64,
    /// Arêtes.
    pub edges: usize,
    /// Normalisation du min-somme effectivement utilisée.
    pub alpha: f32,
    /// Sans cycle de longueur 4 (vérifié).
    pub girth_at_least_6: bool,
}

/// Rapport de `vqlab codes`.
#[derive(Clone, Debug, Serialize)]
pub struct CodesReport {
    /// Modèle des LLR.
    pub llr: LlrKind,
    /// Facteur du min-somme imposé (`None` : celui de chaque code, voir `ldpc`).
    pub alpha: Option<f32>,
    /// Itérations au plus.
    pub max_iter: u32,
    /// Blocs au plus par évaluation.
    pub max_blocks: usize,
    /// Codes LDPC.
    pub ldpc: Vec<LdpcInfo>,
    /// Bilans par classe.
    pub classes: Vec<ClassEval>,
    /// Résultats par code.
    pub codes: Vec<CodeEval>,
    /// Résultats par flux (occurrence, ou groupe de K états) de chaque code : matière première
    /// de la validation croisée par moitiés d'états (MODULATIONS.md §6.1, amendement 4) ;
    /// `codes_states.csv`, absent de `codes.json` (volumineux).
    #[serde(skip)]
    pub states: Vec<StateEval>,
    /// Remarques.
    pub notes: Vec<String>,
    /// Durée de l'évaluation (s).
    pub wall_s: f64,
}

/// Classe à évaluer.
#[derive(Clone, Debug)]
struct ClassSpec {
    name: String,
    start: usize,
    end: usize,
    range: (f32, f32),
}

/// LLR (ramenés au mot nul) et erreurs dures par bit, par occurrence.
struct CondBits {
    keys: Vec<(u32, u32)>,
    llr: Vec<Vec<f32>>,
    err: Vec<Vec<u8>>,
}

/// Statistiques d'une classe.
struct ClassStats {
    observed: u64,
    bit_err: u64,
    bit_obs: u64,
    gmi: [GmiAccum; 2],
    /// Information plug-in à la résolution de METRIQUES.md §5 (`clamp(16·2ᵇ, 64, 256)` cases).
    mi: MiHistogram,
    /// Même information à la résolution du modèle `hist` et de sa GMI
    /// (`llr::hist_bins` = `clamp(32·2ᵇ, 128, 512)` cases).
    mi_fine: MiHistogram,
    split: &'static str,
}

const CHUNK: usize = 1 << 15;

/// Calcule LLR et statistiques d'une classe ; écrit dans `bits` (plage de la classe).
fn class_llrs(
    cs: &CondSoft,
    spec: &ClassSpec,
    kind: LlrKind,
    bits_out: &mut CondBits,
) -> Option<ClassStats> {
    let b = cs.bits as usize;
    let alphabet = 1usize << cs.bits;
    let parities: BTreeSet<u32> = cs.occ.keys().map(|&(_, s)| s % 2).collect();
    let by_state = parities.len() == 2;
    let fold = |state: u32, i: usize| -> usize {
        if by_state {
            (state % 2) as usize
        } else {
            i % 2
        }
    };
    let mut fits = [
        ModelFit::new(cs.bits, spec.range),
        ModelFit::new(cs.bits, spec.range),
    ];
    for (&(_, state), o) in &cs.occ {
        for i in spec.start..spec.end.min(o.soft.len()) {
            let y = o.soft[i];
            if y.is_finite() {
                fits[fold(state, i)].add(y, u16::from(o.sym[i] & 15));
            }
        }
    }
    // Modèle appliqué au pli f : estimé sur l'autre pli.
    let models: Vec<[SymbolModel; 2]> = [LlrKind::Gauss, LlrKind::Hist]
        .iter()
        .map(|&k| Some([fits[1].model(k)?, fits[0].model(k)?]))
        .collect::<Option<Vec<_>>>()?;
    let sel = usize::from(kind == LlrKind::Hist);
    let nbins = (16 * alphabet).clamp(64, 256);
    let nfine = crate::llr::hist_bins(alphabet);
    let mut stats = ClassStats {
        observed: 0,
        bit_err: 0,
        bit_obs: 0,
        gmi: [GmiAccum::new(cs.bits), GmiAccum::new(cs.bits)],
        mi: MiHistogram::new(alphabet, nbins, spec.range.0, spec.range.1),
        mi_fine: MiHistogram::new(alphabet, nfine, spec.range.0, spec.range.1),
        split: if by_state { "etats" } else { "symboles" },
    };
    for (oi, (&(_, state), o)) in cs.occ.iter().enumerate() {
        let (a, e) = (spec.start, spec.end.min(o.soft.len()));
        if a >= e {
            continue;
        }
        let llr = &mut bits_out.llr[oi][a * b..e * b];
        let err = &mut bits_out.err[oi][a * b..e * b];
        type Part = (u64, u64, u64, GmiAccum, GmiAccum, MiHistogram, MiHistogram);
        let parts: Vec<Part> = llr
            .par_chunks_mut(CHUNK * b)
            .zip(err.par_chunks_mut(CHUNK * b))
            .enumerate()
            .map(|(c, (lc, ec))| {
                let mut g = [GmiAccum::new(cs.bits), GmiAccum::new(cs.bits)];
                let mut mi = MiHistogram::new(alphabet, nbins, spec.range.0, spec.range.1);
                let mut mf = MiHistogram::new(alphabet, nfine, spec.range.0, spec.range.1);
                let (mut obs, mut be) = (0u64, 0u64);
                let mut tmp = [0f32; 8];
                let mut signed = [0f32; 8];
                for (k, (lb, eb)) in lc.chunks_mut(b).zip(ec.chunks_mut(b)).enumerate() {
                    let i = a + c * CHUNK + k;
                    let y = o.soft[i];
                    if !y.is_finite() {
                        lb.fill(0.0);
                        eb.fill(ERASED);
                        continue;
                    }
                    obs += 1;
                    let t = o.sym[i] & 15;
                    let er = o.sym[i] >> 4;
                    mi.add(usize::from(t), y);
                    mf.add(usize::from(t), y);
                    let f = fold(state, i);
                    for (kk, m) in models.iter().enumerate() {
                        m[f].llr(y, &mut tmp[..b]);
                        for j in 0..b {
                            let bit = (t >> (b - 1 - j)) & 1;
                            signed[j] = if bit == 1 { -tmp[j] } else { tmp[j] };
                        }
                        g[kk].add(&signed[..b]);
                        if kk == sel {
                            lb.copy_from_slice(&signed[..b]);
                        }
                    }
                    for (j, x) in eb.iter_mut().enumerate() {
                        *x = (er >> (b - 1 - j)) & 1;
                        be += u64::from(*x);
                    }
                }
                let [g0, g1] = g;
                (obs, be, obs * b as u64, g0, g1, mi, mf)
            })
            .collect();
        for (obs, be, bo, g0, g1, mi, mf) in parts {
            stats.observed += obs;
            stats.bit_err += be;
            stats.bit_obs += bo;
            stats.gmi[0].merge(&g0);
            stats.gmi[1].merge(&g1);
            stats.mi.merge(&mi);
            stats.mi_fine.merge(&mf);
        }
    }
    Some(stats)
}

/// Flux de bits d'un entrelacement : (LLR, erreurs dures).
struct Stream<'a> {
    llr: Cow<'a, [f32]>,
    err: Cow<'a, [u8]>,
}

fn permute<T: Copy>(src: &[T], perm: &[u32]) -> Vec<T> {
    perm.iter().map(|&p| src[p as usize]).collect()
}

/// Flux d'une classe (bits `[a, e)` de chaque occurrence) pour un entrelacement, avec la clé
/// `(visite, premier état, dernier état)` de chaque flux ; rend aussi le nombre d'états affichés
/// jamais observés (perdus, `⌊(e − a) / n⌋` blocs chacun).
fn streams<'a>(
    cb: &'a CondBits,
    a: usize,
    e: usize,
    il: Interleave,
    states_displayed: u64,
    seed: u64,
    perms: &mut HashMap<usize, Arc<Vec<u32>>>,
) -> (Vec<Stream<'a>>, Vec<(u32, u32, u32)>, u64) {
    let len = e - a;
    let mut perm = |n: usize| -> Arc<Vec<u32>> {
        perms
            .entry(n)
            .or_insert_with(|| Arc::new(permutation(n, mix64(seed ^ n as u64))))
            .clone()
    };
    match il {
        Interleave::None | Interleave::State => {
            let p = (il == Interleave::State).then(|| perm(len));
            let v = cb
                .llr
                .iter()
                .zip(&cb.err)
                .map(|(l, r)| match &p {
                    None => Stream {
                        llr: Cow::Borrowed(&l[a..e]),
                        err: Cow::Borrowed(&r[a..e]),
                    },
                    Some(p) => Stream {
                        llr: Cow::Owned(permute(&l[a..e], p)),
                        err: Cow::Owned(permute(&r[a..e], p)),
                    },
                })
                .collect();
            let lost = states_displayed.saturating_sub(cb.keys.len() as u64);
            let keys = cb.keys.iter().map(|&(v, s)| (v, s, s)).collect();
            (v, keys, lost)
        }
        Interleave::Concat(k) | Interleave::States(k) => {
            let shuffle = matches!(il, Interleave::States(_));
            let k = k.max(1);
            let mut visits: BTreeMap<u32, BTreeMap<u32, usize>> = BTreeMap::new();
            for (i, &(v, s)) in cb.keys.iter().enumerate() {
                visits.entry(v).or_default().insert(s, i);
            }
            let mut covered = 0u64;
            let mut out = Vec::new();
            let mut keys = Vec::new();
            for (&visit, states) in &visits {
                let (first, last) = (
                    *states.keys().next().expect("non vide"),
                    *states.keys().next_back().expect("non vide"),
                );
                covered += u64::from(last - first + 1);
                let mut g = first / k;
                while g * k <= last {
                    let lo = (g * k).max(first);
                    let hi = (g * k + k - 1).min(last);
                    keys.push((visit, lo, hi));
                    let mut llr = Vec::with_capacity((hi - lo + 1) as usize * len);
                    let mut err = Vec::with_capacity(llr.capacity());
                    for s in lo..=hi {
                        match states.get(&s) {
                            Some(&i) => {
                                llr.extend_from_slice(&cb.llr[i][a..e]);
                                err.extend_from_slice(&cb.err[i][a..e]);
                            }
                            None => {
                                llr.extend(std::iter::repeat_n(0.0, len));
                                err.extend(std::iter::repeat_n(ERASED, len));
                            }
                        }
                    }
                    if shuffle {
                        let p = perm(llr.len());
                        out.push(Stream {
                            llr: Cow::Owned(permute(&llr, &p)),
                            err: Cow::Owned(permute(&err, &p)),
                        });
                    } else {
                        out.push(Stream {
                            llr: Cow::Owned(llr),
                            err: Cow::Owned(err),
                        });
                    }
                    g += 1;
                }
            }
            let lost = states_displayed.saturating_sub(covered);
            (out, keys, lost)
        }
    }
}

/// Issue brute d'un bloc : (correct, non détecté, itérations, secondes).
pub type BlockOut = (bool, bool, u32, f64);

/// Décode un bloc ramené au mot nul : `llr` signés par les bits émis, `err` = erreurs des
/// décisions dures (0/1) ou [`ERASED`]. « Correct » = le décodeur rend le mot nul.
pub fn decode_block(
    code: &CodeSpec,
    llr: &[f32],
    err: &[u8],
    dec: &MinSum,
    scratch: &mut DecodeScratch,
) -> BlockOut {
    let t = Instant::now();
    let (ok, und, it) = match code {
        CodeSpec::Ldpc(c) => {
            let o = dec.decode(c, llr, scratch);
            (o.converged && o.zero, o.converged && !o.zero, o.iterations)
        }
        CodeSpec::RsHard(c) => {
            let (mut w, er, _) = rs_word(err, llr);
            if er.len() > c.parity_len() {
                (false, false, 0)
            } else {
                match c.decode(&mut w, &er) {
                    Ok(_) if w.iter().all(|&x| x == 0) => (true, false, 0),
                    Ok(_) => (false, true, 0),
                    Err(_) => (false, false, 0),
                }
            }
        }
        CodeSpec::RsErasures(c) => {
            let (w, er, rel) = rs_word(err, llr);
            let d = c.parity_len();
            let mut ok = false;
            if er.len() <= d {
                let mut order: Vec<usize> = (0..w.len()).filter(|i| !er.contains(i)).collect();
                order.sort_by(|&x, &y| rel[x].total_cmp(&rel[y]));
                let room = d - er.len();
                let mut tried = BTreeSet::new();
                for f in [0usize, 1, 2, 3, 4] {
                    let extra = room * f / 4;
                    if !tried.insert(extra) {
                        continue;
                    }
                    let mut e2 = er.clone();
                    e2.extend_from_slice(&order[..extra.min(order.len())]);
                    let mut ww = w.clone();
                    if c.decode(&mut ww, &e2).is_ok() && ww.iter().all(|&x| x == 0) {
                        ok = true;
                        break;
                    }
                }
            }
            (ok, false, 0)
        }
    };
    (ok, und, it, t.elapsed().as_secs_f64())
}

/// Mot RS (octets d'erreur MSB d'abord), positions effacées, fiabilité par octet (min |LLR|).
fn rs_word(err: &[u8], llr: &[f32]) -> (Vec<u8>, Vec<usize>, Vec<f32>) {
    let n = err.len() / 8;
    let mut w = vec![0u8; n];
    let mut er = Vec::new();
    let mut rel = vec![f32::INFINITY; n];
    for i in 0..n {
        let mut erased = false;
        for t in 0..8 {
            let e = err[8 * i + t];
            if e == ERASED {
                erased = true;
            } else if e == 1 {
                w[i] |= 1 << (7 - t);
            }
            rel[i] = rel[i].min(llr[8 * i + t].abs());
        }
        if erased {
            er.push(i);
            w[i] = 0;
        }
    }
    (w, er, rel)
}

/// Résultat brut d'un code sur des flux.
struct RawEval {
    displayed: u64,
    lost: u64,
    eval: u64,
    dec: u64,
    ok: u64,
    und: u64,
    iter_mean: f64,
    mbit: f64,
    /// Intervalle à 95 % de la fraction de blocs corrects parmi les décodés, par grappes (un
    /// flux = un état, ou K états pour `etatsK`).
    ci: (f64, f64),
    n_eff: f64,
    /// Intervalle conservateur ([`states_wilson95`]) et son effectif.
    ci_states: (f64, f64),
    m_eff: f64,
    clusters: u64,
    /// Par flux : (blocs, décodés, corrects).
    per_stream: Vec<(u64, u64, u64)>,
}

/// Évalue un code sur des flux ; `lost_states` états affichés jamais observés comptent
/// `⌊state_bits / n⌋` blocs perdus chacun. Les LDPC sont échantillonnés (au plus
/// `max_blocks`, arrêt après un premier lot sans succès) ; les RS, peu coûteux, sont décodés en
/// entier.
fn eval_code(
    code: &CodeSpec,
    st: &[Stream<'_>],
    lost_states: u64,
    state_bits: usize,
    opts: &CodesOptions,
) -> RawEval {
    let n = code.n_bits();
    let mut blocks: Vec<(usize, usize)> = Vec::new();
    for (si, s) in st.iter().enumerate() {
        for j in 0..s.llr.len() / n {
            blocks.push((si, j));
        }
    }
    let eval = blocks.len() as u64;
    let lost = lost_states * (state_bits / n) as u64;
    let sampled = matches!(code, CodeSpec::Ldpc(_));
    let sel: Vec<(usize, usize)> = if sampled && blocks.len() > opts.max_blocks {
        (0..opts.max_blocks)
            .map(|i| blocks[i * blocks.len() / opts.max_blocks])
            .collect()
    } else {
        blocks
    };
    let step = if sampled {
        (sel.len() / opts.first_batch.max(1)).max(1)
    } else {
        1
    };
    let first: Vec<(usize, usize)> = sel.iter().copied().step_by(step).collect();
    let rest: Vec<(usize, usize)> = sel
        .iter()
        .enumerate()
        .filter(|(i, _)| i % step != 0)
        .map(|(_, b)| *b)
        .collect();
    let run = |list: &[(usize, usize)]| -> Vec<(usize, BlockOut)> {
        list.par_iter()
            .map_init(DecodeScratch::default, |sc, &(si, j)| {
                let s = &st[si];
                let o = decode_block(
                    code,
                    &s.llr[j * n..(j + 1) * n],
                    &s.err[j * n..(j + 1) * n],
                    &opts.decoder,
                    sc,
                );
                (si, o)
            })
            .collect()
    };
    let mut res = run(&first);
    if res.iter().any(|r| r.1 .0) {
        res.extend(run(&rest));
    }
    let dec = res.len() as u64;
    let ok = res.iter().filter(|r| r.1 .0).count() as u64;
    let und = res.iter().filter(|r| r.1 .1).count() as u64;
    let it: u64 = res.iter().map(|r| u64::from(r.1 .2)).sum();
    let t: f64 = res.iter().map(|r| r.1 .3).sum();
    let mut per: BTreeMap<usize, (u64, u64)> = BTreeMap::new();
    let mut per_stream: Vec<(u64, u64, u64)> = st
        .iter()
        .map(|s| ((s.llr.len() / n) as u64, 0, 0))
        .collect();
    for (si, o) in &res {
        let e = per.entry(*si).or_default();
        e.0 += u64::from(o.0);
        e.1 += 1;
        per_stream[*si].1 += 1;
        per_stream[*si].2 += u64::from(o.0);
    }
    let clusters: Vec<(u64, u64)> = per.values().copied().collect();
    let ci = cluster_wilson95(&clusters);
    let (slo, shi, m_eff) = states_wilson95(&clusters);
    RawEval {
        displayed: eval + lost,
        lost,
        eval,
        dec,
        ok,
        und,
        iter_mean: ratio(it as f64, dec as f64),
        mbit: if t > 0.0 {
            dec as f64 * n as f64 / t / 1e6
        } else {
            f64::NAN
        },
        ci: if dec > 0 { (ci.lo, ci.hi) } else { (0.0, 0.0) },
        n_eff: ci.n_eff,
        ci_states: if dec > 0 { (slo, shi) } else { (0.0, 0.0) },
        m_eff,
        clusters: clusters.len() as u64,
        per_stream,
    }
}

fn ratio(a: f64, b: f64) -> f64 {
    if b > 0.0 {
        a / b
    } else {
        f64::NAN
    }
}

/// Évalue tous les codes sur les décisions conservées.
pub fn evaluate(
    report: &AnalysisReport,
    store: &SoftStore,
    codes: &[CodeSpec],
    opts: &CodesOptions,
    mut progress: impl FnMut(&str),
) -> CodesReport {
    let t0 = Instant::now();
    let mut classes_out = Vec::new();
    let mut codes_out = Vec::new();
    let mut states_out = Vec::new();
    let mut notes = Vec::new();
    for &c in &store.skipped {
        notes.push(format!(
            "condition {c} ignorée : symboles de plus de 4 bits (non pris en charge)"
        ));
    }
    let mut perms: HashMap<usize, Arc<Vec<u32>>> = HashMap::new();
    for (&ci, cs) in &store.conds {
        let Some(cr) = report.conditions.iter().find(|c| c.index == ci) else {
            continue;
        };
        progress(&cr.label);
        let b = cs.bits as usize;
        let mut specs: Vec<ClassSpec> = cs
            .classes
            .iter()
            .filter(|c| c.end > c.start && c.end <= cs.symbols)
            .map(|c| ClassSpec {
                name: c.name.clone(),
                start: c.start,
                end: c.end,
                range: c.soft_range,
            })
            .collect();
        if specs.is_empty() {
            specs.push(ClassSpec {
                name: "*".into(),
                start: 0,
                end: cs.symbols,
                range: cs.soft_range,
            });
        }
        let mut cb = CondBits {
            keys: cs.occ.keys().copied().collect(),
            llr: cs
                .occ
                .values()
                .map(|_| vec![0f32; cs.symbols * b])
                .collect(),
            err: cs
                .occ
                .values()
                .map(|_| vec![ERASED; cs.symbols * b])
                .collect(),
        };
        let duration = cr.duration_s;
        let mut stats = Vec::new();
        let mut ok_all = true;
        for s in &specs {
            match class_llrs(cs, s, opts.llr, &mut cb) {
                Some(st) => stats.push(st),
                None => {
                    ok_all = false;
                    notes.push(format!(
                        "{} classe {} : étalonnage impossible (symbole émis absent d'un pli)",
                        cr.label, s.name
                    ));
                }
            }
        }
        if !ok_all {
            continue;
        }
        let mut eval_classes: Vec<(ClassSpec, ClassEval)> = Vec::new();
        for (s, st) in specs.iter().zip(&stats) {
            eval_classes.push((s.clone(), class_eval(cr, cs, s, std::slice::from_ref(st))));
        }
        if specs.len() > 1 {
            let all = ClassSpec {
                name: "*".into(),
                start: 0,
                end: cs.symbols,
                range: cs.soft_range,
            };
            eval_classes.push((all.clone(), class_eval(cr, cs, &all, &stats)));
        }
        for (spec, ce) in eval_classes {
            let (a, e) = (spec.start * b, spec.end * b);
            for &il in &opts.interleaves {
                let (st, keys, lost_states) =
                    streams(&cb, a, e, il, cr.states_displayed, opts.seed, &mut perms);
                for code in codes {
                    let r = eval_code(code, &st, lost_states, e - a, opts);
                    let row = |key, blocks, decoded, ok| StateEval {
                        cond: ci,
                        label: cr.label.clone(),
                        class: spec.name.clone(),
                        interleave: il.name(),
                        code: code.name(),
                        family: code.family(),
                        n_bits: code.n_bits(),
                        k_bits: code.k_bits(),
                        key,
                        blocks,
                        decoded,
                        ok,
                    };
                    for (&key, &(blocks, decoded, ok)) in keys.iter().zip(&r.per_stream) {
                        states_out.push(row(Some(key), blocks, decoded, ok));
                    }
                    let lost_blocks = ((e - a) / code.n_bits()) as u64;
                    for _ in 0..lost_states {
                        states_out.push(row(None, lost_blocks, 0, 0));
                    }
                    let (disp, eval, dec, ok) = (r.displayed, r.eval, r.dec, r.ok);
                    let ok_est = if dec > 0 {
                        ok as f64 * eval as f64 / dec as f64
                    } else {
                        0.0
                    };
                    let (blo, bhi) = if dec > 0 {
                        wilson95(ok, dec)
                    } else {
                        (0.0, 0.0)
                    };
                    let (plo, phi) = r.ci;
                    let (slo, shi) = r.ci_states;
                    let scale = ratio(eval as f64, disp as f64);
                    let kb = code.k_bits() as f64;
                    let per = |frac: f64| ratio(frac * disp as f64 * kb, duration) / 8.0;
                    codes_out.push(CodeEval {
                        cond: ci,
                        label: cr.label.clone(),
                        class: spec.name.clone(),
                        interleave: il.name(),
                        code: code.name(),
                        family: code.family(),
                        n_bits: code.n_bits(),
                        k_bits: code.k_bits(),
                        blocks_displayed: disp,
                        blocks_lost: r.lost,
                        blocks_eval: eval,
                        blocks_decoded: dec,
                        ok_decoded: ok,
                        undetected: r.und,
                        iter_mean: r.iter_mean,
                        blocks_ok: ok_est,
                        bler: 1.0 - ratio(ok_est, disp as f64),
                        bler_ci95: (1.0 - phi * scale, 1.0 - plo * scale),
                        bler_ci95_blocks: (1.0 - bhi * scale, 1.0 - blo * scale),
                        bler_ci95_states: (1.0 - shi * scale, 1.0 - slo * scale),
                        clusters: r.clusters,
                        n_eff: r.n_eff,
                        m_eff: r.m_eff,
                        utile_octet_s: ratio(ok_est * kb, duration) / 8.0,
                        utile_ci95_octet_s: (per(plo * scale), per(phi * scale)),
                        utile_ci95_states_octet_s: (per(slo * scale), per(shi * scale)),
                        decode_mbit_s: r.mbit,
                    });
                }
            }
            classes_out.push(ce);
        }
        perms.clear();
    }
    let mut ldpc = Vec::new();
    for c in codes {
        if let CodeSpec::Ldpc(l) = c {
            ldpc.push(LdpcInfo {
                name: l.name(),
                n: l.n,
                k: l.k,
                profile: crate::ldpc::profile_string(&l.profile),
                seed: l.seed,
                edges: l.edges(),
                alpha: opts.decoder.alpha.unwrap_or(l.alpha),
                girth_at_least_6: !l.has_four_cycles(),
            });
        }
    }
    CodesReport {
        llr: opts.llr,
        alpha: opts.decoder.alpha,
        max_iter: opts.decoder.max_iter,
        max_blocks: opts.max_blocks,
        ldpc,
        classes: classes_out,
        codes: codes_out,
        states: states_out,
        notes,
        wall_s: t0.elapsed().as_secs_f64(),
    }
}

fn class_eval(cr: &CondReport, cs: &CondSoft, s: &ClassSpec, st: &[ClassStats]) -> ClassEval {
    let mut g = [GmiAccum::new(cs.bits), GmiAccum::new(cs.bits)];
    let (mut obs, mut be, mut bo) = (0u64, 0u64, 0u64);
    let (mut mi_p, mut mi_mm, mut w) = (0.0, 0.0, 0u64);
    let (mut mf_p, mut mf_mm) = (0.0, 0.0);
    for x in st {
        g[0].merge(&x.gmi[0]);
        g[1].merge(&x.gmi[1]);
        obs += x.observed;
        be += x.bit_err;
        bo += x.bit_obs;
        let (p, mm) = x.mi.mutual_information();
        let (fp, fmm) = x.mi_fine.mutual_information();
        let n = x.mi.n();
        if n > 0 {
            mi_p += p * n as f64;
            mi_mm += mm.max(0.0) * n as f64;
            mf_p += fp * n as f64;
            mf_mm += fmm.max(0.0) * n as f64;
            w += n;
        }
    }
    let (gg, gh) = (g[0].result(), g[1].result());
    let duration = cr.duration_s;
    let mi = ratio(mi_mm, w as f64);
    let mi_fine = ratio(mf_mm, w as f64);
    let bound = [
        mi,
        mi_fine,
        gg.gmi_bits,
        gg.gmi_opt_bits,
        gh.gmi_bits,
        gh.gmi_opt_bits,
    ]
    .into_iter()
    .filter(|x| x.is_finite())
    .fold(f64::NAN, f64::max);
    ClassEval {
        cond: cr.index,
        label: cr.label.clone(),
        modulation: cr.modulation.clone(),
        decoder: cr.decoder.clone(),
        data: if cs.coded { "rs" } else { "prbs" },
        class: s.name.clone(),
        symbols_per_state: s.end - s.start,
        bits: cs.bits,
        occurrences: cs.occ.len() as u64,
        states_displayed: cr.states_displayed,
        duration_s: duration,
        symbols_observed: obs,
        calib_split: st.first().map_or("etats", |x| x.split),
        ber_hard: ratio(be as f64, bo as f64),
        mi_plugin_bits: ratio(mi_p, w as f64),
        mi_bits: mi,
        mi_fine_plugin_bits: ratio(mf_p, w as f64),
        mi_fine_bits: mi_fine,
        bound_bits: bound,
        gmi_bits: f64::NAN,
        brut_affiche_bit_s: (s.end - s.start) as f64 * f64::from(cs.bits) * cr.states_per_s,
        information_bit_s: ratio(mi * obs as f64, duration),
        bound_bit_s: ratio(bound * obs as f64, duration),
        gmi_bit_s: f64::NAN,
        gmi_gauss: gg,
        gmi_hist: gh,
    }
}

/// Complète les champs dépendant du modèle choisi.
fn finalize(r: &mut CodesReport) {
    let hist = r.llr == LlrKind::Hist;
    for c in &mut r.classes {
        c.gmi_bits = if hist {
            c.gmi_hist.gmi_bits
        } else {
            c.gmi_gauss.gmi_bits
        };
        c.gmi_bit_s = ratio(c.gmi_bits * c.symbols_observed as f64, c.duration_s);
    }
}

/// Évalue et complète le rapport (point d'entrée de `vqlab codes`).
pub fn run_codes(
    report: &AnalysisReport,
    store: &SoftStore,
    codes: &[CodeSpec],
    opts: &CodesOptions,
    progress: impl FnMut(&str),
) -> CodesReport {
    let mut r = evaluate(report, store, codes, opts, progress);
    finalize(&mut r);
    r
}

/// Meilleur résultat d'une condition (et somme des meilleurs par classe pour une modulation à
/// étages).
#[derive(Clone, Debug, Serialize)]
pub struct BestEval {
    /// Indice de condition.
    pub cond: u16,
    /// Étiquette.
    pub label: String,
    /// Modulation.
    pub modulation: String,
    /// `prbs` ou `rs`.
    pub data: &'static str,
    /// Information (bit/s) de la condition (somme des classes).
    pub information_bit_s: f64,
    /// GMI (bit/s).
    pub gmi_bit_s: f64,
    /// Borne d'information (bit/s, somme des classes de `bound_bit_s`).
    pub bound_bit_s: f64,
    /// Référence RS(255,191) dur sans entrelacement, toute la condition.
    pub rs191: Option<CodeEval>,
    /// Meilleur code sur toute la condition (code, entrelacement, utile, intervalles, grappes).
    pub best: Option<CodeEval>,
    /// Somme des meilleurs codes par classe (code adapté à chaque étage), octet/s.
    pub best_per_class_octet_s: Option<f64>,
    /// Détail : (classe, code, entrelacement, utile).
    pub per_class: Vec<(String, String, String, f64)>,
    /// `max(best, best_per_class) × 8 / information`.
    pub efficiency: f64,
    /// `max(best, best_per_class) × 8 / borne d'information`.
    pub efficiency_bound: f64,
}

/// Meilleurs codes par condition.
pub fn best_per_condition(r: &CodesReport) -> Vec<BestEval> {
    let mut out = Vec::new();
    let conds: BTreeSet<u16> = r.classes.iter().map(|c| c.cond).collect();
    for ci in conds {
        let cls: Vec<&ClassEval> = r.classes.iter().filter(|c| c.cond == ci).collect();
        let all = cls.iter().find(|c| c.class == "*").copied();
        let parts: Vec<&ClassEval> = cls.iter().filter(|c| c.class != "*").copied().collect();
        let info = if parts.is_empty() {
            all.map_or(f64::NAN, |c| c.information_bit_s)
        } else {
            parts.iter().map(|c| c.information_bit_s).sum()
        };
        let gmi = all.map_or(f64::NAN, |c| c.gmi_bit_s);
        let bound = if parts.is_empty() {
            all.map_or(f64::NAN, |c| c.bound_bit_s)
        } else {
            parts.iter().map(|c| c.bound_bit_s).sum()
        };
        // Meilleur débit utile ; à égalité, le premier (code et entrelacement les plus simples
        // dans l'ordre d'évaluation).
        let best_of = |class: &str| -> Option<&CodeEval> {
            r.codes
                .iter()
                .filter(|x| x.cond == ci && x.class == class && x.utile_octet_s > 0.0)
                .fold(None, |b: Option<&CodeEval>, x| match b {
                    Some(b) if b.utile_octet_s >= x.utile_octet_s => Some(b),
                    _ => Some(x),
                })
        };
        let best = best_of("*").cloned();
        let rs191 = r
            .codes
            .iter()
            .find(|x| {
                x.cond == ci
                    && x.class == "*"
                    && x.interleave == "aucun"
                    && x.code == "RS(255,191) dur"
            })
            .cloned();
        let mut per_class = Vec::new();
        for p in &parts {
            if let Some(x) = best_of(&p.class) {
                per_class.push((
                    p.class.clone(),
                    x.code.clone(),
                    x.interleave.clone(),
                    x.utile_octet_s,
                ));
            }
        }
        let best_per_class =
            (!per_class.is_empty()).then(|| per_class.iter().map(|x| x.3).sum::<f64>());
        let top = best
            .as_ref()
            .map_or(0.0, |b| b.utile_octet_s)
            .max(best_per_class.unwrap_or(0.0));
        let first = cls.first().expect("classe");
        out.push(BestEval {
            cond: ci,
            label: first.label.clone(),
            modulation: first.modulation.clone(),
            data: first.data,
            information_bit_s: info,
            gmi_bit_s: gmi,
            bound_bit_s: bound,
            rs191,
            best,
            best_per_class_octet_s: best_per_class,
            per_class,
            efficiency: ratio(top * 8.0, info),
            efficiency_bound: ratio(top * 8.0, bound),
        });
    }
    out
}

/// Choix de code faits sur un AUTRE jeu de captures (`best.json` d'un passage précédent de
/// `vqlab codes`) : le « meilleur » d'une condition est un maximum sur ≈ 100 évaluations
/// bruitées, biaisé vers le haut ; l'évaluer sur un jeu indépendant retire ce biais de sélection.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Selection {
    /// Étiquette de condition.
    pub label: String,
    /// Meilleur (code, entrelacement) sur toute la condition.
    pub best: Option<(String, String)>,
    /// Meilleurs (classe, code, entrelacement) par classe.
    pub per_class: Vec<(String, String, String)>,
}

/// Lit les choix d'un `best.json` écrit par [`write_codes`].
pub fn parse_selection(json: &str) -> Result<Vec<Selection>, String> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("best.json illisible : {e}"))?;
    let arr = v
        .as_array()
        .ok_or("best.json : tableau de conditions attendu")?;
    let s = |x: &serde_json::Value| x.as_str().map(str::to_string);
    arr.iter()
        .map(|b| {
            let label = b
                .get("label")
                .and_then(s)
                .ok_or("best.json : « label » manquant")?;
            let best = b
                .get("best")
                .and_then(|x| Some((x.get("code").and_then(s)?, x.get("interleave").and_then(s)?)));
            let per_class = b
                .get("per_class")
                .and_then(|x| x.as_array())
                .map(|pc| {
                    pc.iter()
                        .filter_map(|t| {
                            let t = t.as_array()?;
                            Some((s(t.first()?)?, s(t.get(1)?)?, s(t.get(2)?)?))
                        })
                        .collect()
                })
                .unwrap_or_default();
            Ok(Selection {
                label,
                best,
                per_class,
            })
        })
        .collect()
}

/// Résultat, sur CE jeu, des codes choisis sur un autre jeu.
#[derive(Clone, Debug, Serialize)]
pub struct HeldOut {
    /// Étiquette.
    pub label: String,
    /// Code et entrelacement choisis sur l'autre jeu (toute la condition).
    pub chosen: Option<(String, String)>,
    /// Leur résultat sur ce jeu (`None` : non évalué ici).
    pub eval: Option<CodeEval>,
    /// Somme sur ce jeu des codes choisis par classe sur l'autre jeu (octet/s).
    pub per_class_octet_s: Option<f64>,
    /// Classes dont le code choisi n'a pas été évalué ici.
    pub per_class_missing: usize,
    /// Meilleur code choisi sur CE jeu (biaisé vers le haut ; pour comparaison).
    pub own_best_octet_s: f64,
}

/// Évalue sur `r` les choix `sel` faits sur un autre jeu.
pub fn held_out(r: &CodesReport, sel: &[Selection]) -> Vec<HeldOut> {
    let best = best_per_condition(r);
    let find = |label: &str, class: &str, code: &str, il: &str| -> Option<&CodeEval> {
        r.codes
            .iter()
            .find(|x| x.label == label && x.class == class && x.code == code && x.interleave == il)
    };
    let mut out = Vec::new();
    for b in &best {
        let Some(s) = sel.iter().find(|s| s.label == b.label) else {
            continue;
        };
        let eval = s
            .best
            .as_ref()
            .and_then(|(c, il)| find(&b.label, "*", c, il))
            .cloned();
        let mut missing = 0;
        let mut sum = 0.0;
        for (cl, c, il) in &s.per_class {
            match find(&b.label, cl, c, il) {
                Some(x) => sum += x.utile_octet_s,
                None => missing += 1,
            }
        }
        out.push(HeldOut {
            label: b.label.clone(),
            chosen: s.best.clone(),
            eval,
            per_class_octet_s: (!s.per_class.is_empty()).then_some(sum),
            per_class_missing: missing,
            own_best_octet_s: b
                .best
                .as_ref()
                .map_or(0.0, |x| x.utile_octet_s)
                .max(b.best_per_class_octet_s.unwrap_or(0.0)),
        });
    }
    out
}

/// Écrit `heldout.csv` (choix d'un autre jeu évalués sur celui-ci) et rend le résumé texte.
pub fn write_held_out(h: &[HeldOut], a: &AnalysisReport, dir: &Path) -> LabResult<String> {
    use std::fmt::Write as _;
    std::fs::create_dir_all(dir)?;
    let ctx = context_values(a).join(",");
    let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("heldout.csv"))?);
    writeln!(
        f,
        "{},label,chosen_code,chosen_interleave,blocks_displayed,blocks_decoded,ok_decoded,\
         clusters,n_eff,m_eff,bler,utile_octet_s,utile_ci_lo_octet_s,utile_ci_hi_octet_s,\
         utile_ci_lo_states_octet_s,utile_ci_hi_states_octet_s,per_class_octet_s,\
         per_class_missing,own_best_octet_s",
        CONTEXT_COLUMNS.join(",")
    )?;
    let mut s = String::new();
    let _ = writeln!(
        s,
        "\nCodes choisis sur un AUTRE jeu, évalués sur celui-ci (sans biais de sélection ; Kio/s ; \
         IC à 95 % conservateur par états, m = grappes)"
    );
    for x in h {
        let (c, il) = x.chosen.clone().unwrap_or_default();
        let e = x.eval.as_ref();
        let g = |f: fn(&CodeEval) -> f64| e.map_or(f64::NAN, f);
        writeln!(
            f,
            "{ctx},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            csv_text(&x.label),
            csv_text(&c),
            il,
            e.map_or(0, |e| e.blocks_displayed),
            e.map_or(0, |e| e.blocks_decoded),
            e.map_or(0, |e| e.ok_decoded),
            e.map_or(0, |e| e.clusters),
            num(g(|e| e.n_eff)),
            num(g(|e| e.m_eff)),
            num(g(|e| e.bler)),
            num(g(|e| e.utile_octet_s)),
            num(g(|e| e.utile_ci95_octet_s.0)),
            num(g(|e| e.utile_ci95_octet_s.1)),
            num(g(|e| e.utile_ci95_states_octet_s.0)),
            num(g(|e| e.utile_ci95_states_octet_s.1)),
            num(x.per_class_octet_s.unwrap_or(f64::NAN)),
            x.per_class_missing,
            num(x.own_best_octet_s)
        )?;
        let _ = writeln!(
            s,
            "  {:<22} {:<28} {:>8} [{} ; {}] m = {:<3} par étage {:>8}   (meilleur de ce jeu {})",
            x.label,
            format!("{c} {il}"),
            kio(g(|e| e.utile_octet_s)),
            kio(g(|e| e.utile_ci95_states_octet_s.0)),
            kio(g(|e| e.utile_ci95_states_octet_s.1)),
            e.map_or(0, |e| e.clusters),
            x.per_class_octet_s.map_or("—".into(), kio),
            kio(x.own_best_octet_s)
        );
    }
    f.flush()?;
    Ok(s)
}

fn num(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.6e}")
    } else {
        "NaN".into()
    }
}

fn csv_text(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Écrit `codes.csv`, `codes_states.csv`, `gmi.csv`, `best.csv`, `codes.json` et
/// `summary_codes.txt` dans `dir`.
pub fn write_codes(r: &CodesReport, a: &AnalysisReport, dir: &Path) -> LabResult<()> {
    std::fs::create_dir_all(dir)?;
    let ctx = context_values(a).join(",");
    let head = format!("{},llr", CONTEXT_COLUMNS.join(","));
    let llr = r.llr.name();
    let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("codes.csv"))?);
    writeln!(
        f,
        "{head},cond,label,class,interleave,code,family,n_bits,k_bits,rate,blocks_displayed,\
         blocks_lost,blocks_eval,blocks_decoded,ok_decoded,undetected,iter_mean,blocks_ok,bler,\
         bler_ci_lo,bler_ci_hi,bler_ci_lo_indep,bler_ci_hi_indep,bler_ci_lo_states,\
         bler_ci_hi_states,clusters,n_eff,m_eff,utile_octet_s,utile_ci_lo_octet_s,\
         utile_ci_hi_octet_s,utile_ci_lo_states_octet_s,utile_ci_hi_states_octet_s,\
         decode_mbit_s_per_thread"
    )?;
    for c in &r.codes {
        writeln!(
            f,
            "{ctx},{llr},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            c.cond,
            csv_text(&c.label),
            csv_text(&c.class),
            c.interleave,
            csv_text(&c.code),
            c.family,
            c.n_bits,
            c.k_bits,
            num(c.k_bits as f64 / c.n_bits as f64),
            c.blocks_displayed,
            c.blocks_lost,
            c.blocks_eval,
            c.blocks_decoded,
            c.ok_decoded,
            c.undetected,
            num(c.iter_mean),
            num(c.blocks_ok),
            num(c.bler),
            num(c.bler_ci95.0),
            num(c.bler_ci95.1),
            num(c.bler_ci95_blocks.0),
            num(c.bler_ci95_blocks.1),
            num(c.bler_ci95_states.0),
            num(c.bler_ci95_states.1),
            c.clusters,
            num(c.n_eff),
            num(c.m_eff),
            num(c.utile_octet_s),
            num(c.utile_ci95_octet_s.0),
            num(c.utile_ci95_octet_s.1),
            num(c.utile_ci95_states_octet_s.0),
            num(c.utile_ci95_states_octet_s.1),
            num(c.decode_mbit_s)
        )?;
    }
    f.flush()?;
    // Par flux (validation croisée par moitiés d'états, MODULATIONS.md §6.1, amendement 4).
    let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("codes_states.csv"))?);
    writeln!(
        f,
        "{head},cond,label,class,interleave,code,family,n_bits,k_bits,observed,visit,\
         state_first,state_last,blocks,blocks_decoded,ok_decoded"
    )?;
    for s in &r.states {
        let (obs, v, a, b) = match s.key {
            Some((v, a, b)) => ("1", v.to_string(), a.to_string(), b.to_string()),
            None => ("0", String::new(), String::new(), String::new()),
        };
        writeln!(
            f,
            "{ctx},{llr},{},{},{},{},{},{},{},{},{obs},{v},{a},{b},{},{},{}",
            s.cond,
            csv_text(&s.label),
            csv_text(&s.class),
            s.interleave,
            csv_text(&s.code),
            s.family,
            s.n_bits,
            s.k_bits,
            s.blocks,
            s.decoded,
            s.ok
        )?;
    }
    f.flush()?;
    let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("gmi.csv"))?);
    writeln!(
        f,
        "{head},cond,label,modulation,decoder,data,class,symbols_per_state,bits,occurrences,\
         states_displayed,duration_s,symbols_observed,calib_split,ber_hard,mi_plugin_bits,mi_bits,\
         mi_fine_plugin_bits,mi_fine_bits,bound_bits,\
         gmi_gauss_bits,s_opt_gauss,gmi_opt_gauss_bits,gmi_hist_bits,s_opt_hist,gmi_opt_hist_bits,\
         gmi_per_bit,gmi_bits,brut_affiche_bit_s,information_bit_s,bound_bit_s,gmi_bit_s"
    )?;
    for c in &r.classes {
        let per_bit = if llr == "hist" {
            &c.gmi_hist.per_bit
        } else {
            &c.gmi_gauss.per_bit
        };
        let pb: Vec<String> = per_bit.iter().map(|x| format!("{x:.4}")).collect();
        writeln!(
            f,
            "{ctx},{llr},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            c.cond,
            csv_text(&c.label),
            csv_text(&c.modulation),
            csv_text(&c.decoder),
            c.data,
            csv_text(&c.class),
            c.symbols_per_state,
            c.bits,
            c.occurrences,
            c.states_displayed,
            num(c.duration_s),
            c.symbols_observed,
            c.calib_split,
            num(c.ber_hard),
            num(c.mi_plugin_bits),
            num(c.mi_bits),
            num(c.mi_fine_plugin_bits),
            num(c.mi_fine_bits),
            num(c.bound_bits),
            num(c.gmi_gauss.gmi_bits),
            num(c.gmi_gauss.s_opt),
            num(c.gmi_gauss.gmi_opt_bits),
            num(c.gmi_hist.gmi_bits),
            num(c.gmi_hist.s_opt),
            num(c.gmi_hist.gmi_opt_bits),
            pb.join(";"),
            num(c.gmi_bits),
            num(c.brut_affiche_bit_s),
            num(c.information_bit_s),
            num(c.bound_bit_s),
            num(c.gmi_bit_s)
        )?;
    }
    f.flush()?;
    let best = best_per_condition(r);
    let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("best.csv"))?);
    writeln!(
        f,
        "{head},cond,label,modulation,data,information_octet_s,bound_octet_s,gmi_octet_s,\
         rs191_dur_octet_s,rs191_ci_lo,rs191_ci_hi,rs191_ci_lo_states,rs191_ci_hi_states,\
         rs191_clusters,best_code,best_interleave,best_octet_s,best_ci_lo,best_ci_hi,\
         best_ci_lo_states,best_ci_hi_states,best_clusters,best_n_eff,best_m_eff,best_bler,\
         best_per_class_octet_s,per_class,efficiency,efficiency_bound"
    )?;
    for b in &best {
        let nan2 = (f64::NAN, f64::NAN);
        let rs = b.rs191.as_ref();
        let be = b.best.as_ref();
        let pc: Vec<String> = b
            .per_class
            .iter()
            .map(|(c, code, il, v)| format!("{c}:{code}:{il}:{v:.1}"))
            .collect();
        let (rci, rcs) = rs.map_or((nan2, nan2), |x| {
            (x.utile_ci95_octet_s, x.utile_ci95_states_octet_s)
        });
        let (bci, bcs) = be.map_or((nan2, nan2), |x| {
            (x.utile_ci95_octet_s, x.utile_ci95_states_octet_s)
        });
        writeln!(
            f,
            "{ctx},{llr},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            b.cond,
            csv_text(&b.label),
            csv_text(&b.modulation),
            b.data,
            num(b.information_bit_s / 8.0),
            num(b.bound_bit_s / 8.0),
            num(b.gmi_bit_s / 8.0),
            num(rs.map_or(f64::NAN, |x| x.utile_octet_s)),
            num(rci.0),
            num(rci.1),
            num(rcs.0),
            num(rcs.1),
            rs.map_or(0, |x| x.clusters),
            csv_text(be.map_or("", |x| x.code.as_str())),
            be.map_or("", |x| x.interleave.as_str()),
            num(be.map_or(f64::NAN, |x| x.utile_octet_s)),
            num(bci.0),
            num(bci.1),
            num(bcs.0),
            num(bcs.1),
            be.map_or(0, |x| x.clusters),
            num(be.map_or(f64::NAN, |x| x.n_eff)),
            num(be.map_or(f64::NAN, |x| x.m_eff)),
            num(be.map_or(f64::NAN, |x| x.bler)),
            num(b.best_per_class_octet_s.unwrap_or(f64::NAN)),
            csv_text(&pc.join(" ")),
            num(b.efficiency),
            num(b.efficiency_bound)
        )?;
    }
    f.flush()?;
    std::fs::write(dir.join("best.json"), serde_json::to_string_pretty(&best)?)?;
    std::fs::write(dir.join("codes.json"), serde_json::to_string_pretty(r)?)?;
    std::fs::write(dir.join("summary_codes.txt"), codes_summary(r, a))?;
    Ok(())
}

fn kio(x: f64) -> String {
    if x.is_finite() {
        format!("{:.1}", x / 1024.0)
    } else {
        "—".into()
    }
}

/// Résumé texte.
pub fn codes_summary(r: &CodesReport, a: &AnalysisReport) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    let _ = writeln!(
        s,
        "ÉVALUATION HORS LIGNE DES CODES (rejeu des bits connus ; simulation ou mesure selon le jeu)\n\
         campagne {} ({}), recalage {:?}, égalisation {}, pureté {:.2}, fenêtre {:.2}\n\
         LLR {} étalonnés sur les états de parité opposée ; min-somme normalisé α = {}, {} itérations au plus ; \
         au plus {} blocs décodés par évaluation ; {:.1} s",
        a.campaign,
        a.campaign_tag,
        a.align,
        a.eq,
        a.purity,
        a.window,
        r.llr.name(),
        r.alpha
            .map_or("celui de chaque code".to_string(), |a| a.to_string()),
        r.max_iter,
        r.max_blocks,
        r.wall_s
    );
    for w in &a.warnings {
        let _ = writeln!(s, "AVERTISSEMENT (analyse) : {w}");
    }
    for n in &r.notes {
        let _ = writeln!(s, "remarque : {n}");
    }
    let _ = writeln!(
        s,
        "\nGMI et information par classe (bits / symbole ; s_opt ≈ 1 : LLR bien étalonnés)"
    );
    let _ = writeln!(
        s,
        "{:<22} {:<5} {:>9} {:>8} {:>8} {:>8} {:>8} {:>7} {:>8} {:>8} {:>7} {:>10} {:>10}",
        "condition",
        "cl.",
        "BER dur",
        "I MM",
        "I fine",
        "GMI g",
        "GMI h",
        "s_opt g",
        "GMI h*",
        "borne",
        "split",
        "I Kio/s",
        "GMI Kio/s"
    );
    for c in &r.classes {
        let _ = writeln!(
            s,
            "{:<22} {:<5} {:>9.2e} {:>8.4} {:>8.4} {:>8.4} {:>8.4} {:>7.3} {:>8.4} {:>8.4} {:>7} {:>10} {:>10}",
            c.label,
            c.class,
            c.ber_hard,
            c.mi_bits,
            c.mi_fine_bits,
            c.gmi_gauss.gmi_bits,
            c.gmi_hist.gmi_bits,
            c.gmi_gauss.s_opt,
            c.gmi_hist.gmi_opt_bits,
            c.bound_bits,
            c.calib_split,
            kio(c.information_bit_s / 8.0),
            kio(c.gmi_bit_s / 8.0)
        );
    }
    let best = best_per_condition(r);
    let _ = writeln!(
        s,
        "\nMeilleur débit utile atteignable par condition (Kio/s) contre RS(255,191) dur sans entrelacement.\n\
         IC à 95 % CONSERVATEUR (Wilson sur les grappes d'états, m = nombre de grappes) ; le « meilleur » est \
         un maximum sur toutes les évaluations, biaisé vers le haut (valider sur un autre jeu : --select-from)"
    );
    let _ = writeln!(
        s,
        "{:<22} {:<5} {:>10} {:>10} {:>26} {:>44} {:>12} {:>7} {:>7}",
        "condition",
        "don.",
        "info",
        "borne",
        "RS(255,191) dur",
        "meilleur code (toute la condition)",
        "par étage",
        "util/I",
        "util/B"
    );
    for b in &best {
        let show = |x: &CodeEval| {
            format!(
                "{} [{} ; {}] m={}",
                kio(x.utile_octet_s),
                kio(x.utile_ci95_states_octet_s.0),
                kio(x.utile_ci95_states_octet_s.1),
                x.clusters
            )
        };
        let rs = b.rs191.as_ref().map_or("—".into(), show);
        let bb = b.best.as_ref().map_or("—".into(), |x| {
            format!("{} {} {}", show(x), x.code, x.interleave)
        });
        let _ = writeln!(
            s,
            "{:<22} {:<5} {:>10} {:>10} {:>26} {:>44} {:>12} {:>7.3} {:>7.3}",
            b.label,
            b.data,
            kio(b.information_bit_s / 8.0),
            kio(b.bound_bit_s / 8.0),
            rs,
            bb,
            b.best_per_class_octet_s.map_or("—".into(), kio),
            b.efficiency,
            b.efficiency_bound
        );
        for (c, code, il, v) in &b.per_class {
            let _ = writeln!(
                s,
                "{:<28}   étage {c} : {} Kio/s ({code}, {il})",
                "",
                kio(*v)
            );
        }
    }
    let _ = writeln!(
        s,
        "\nObjectifs utiles (meilleur code, toutes conditions de ce jeu ; estimation ponctuelle biaisée \
         vers le haut, puis borne basse conservatrice du meilleur code sur toute la condition) :"
    );
    for target in [100.0, 500.0, 1024.0] {
        let hit: Vec<String> = best
            .iter()
            .filter(|b| {
                b.best
                    .as_ref()
                    .map_or(0.0, |x| x.utile_octet_s)
                    .max(b.best_per_class_octet_s.unwrap_or(0.0))
                    >= target * 1024.0
            })
            .map(|b| b.label.clone())
            .collect();
        let sure: Vec<String> = best
            .iter()
            .filter(|b| {
                b.best
                    .as_ref()
                    .is_some_and(|x| x.utile_ci95_states_octet_s.0 >= target * 1024.0)
            })
            .map(|b| b.label.clone())
            .collect();
        let list = |v: Vec<String>| {
            if v.is_empty() {
                "aucune".to_string()
            } else {
                v.join(", ")
            }
        };
        let _ = writeln!(
            s,
            "  ≥ {target} Kio/s : {} ; borne basse ≥ {target} : {}",
            list(hit),
            list(sure)
        );
    }
    // Non-régression : RS dur de `codes` contre le mode codé d'`analyze`.
    let mut lines = Vec::new();
    for cr in &a.conditions {
        let Some(cd) = &cr.coded else { continue };
        let name = format!("RS({},{}) dur", cd.rs_n, cd.rs_k);
        if let Some(x) = r.codes.iter().find(|x| {
            x.cond == cr.index && x.class == "*" && x.interleave == "aucun" && x.code == name
        }) {
            lines.push(format!(
                "  {:<22} analyze : {}/{} blocs uniques vérifiés, utile_final {} Kio/s ; codes : {:.0}/{} blocs, {} Kio/s ({} décodés) ; rapport des charges (k−4)/k = {:.4}",
                cr.label,
                cd.unique_verified,
                cd.blocks_displayed,
                kio(cr.throughput.utile_final_octet_s.unwrap_or(f64::NAN)),
                x.blocks_ok,
                x.blocks_displayed,
                kio(x.utile_octet_s),
                x.blocks_decoded,
                (cd.rs_k as f64 - 4.0) / cd.rs_k as f64
            ));
        }
    }
    if !lines.is_empty() {
        let _ = writeln!(
            s,
            "\nNon-régression : RS dur de `codes` contre les conditions codées d'`analyze` (même code, mêmes bits)"
        );
        for l in lines {
            let _ = writeln!(s, "{l}");
        }
    }
    // Coût de décodage.
    let mut cost: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for c in &r.codes {
        if c.decode_mbit_s.is_finite() && c.blocks_decoded > 0 {
            let e = cost.entry(c.code.clone()).or_insert((0.0, 0.0));
            let bits = c.blocks_decoded as f64 * c.n_bits as f64;
            e.0 += bits;
            e.1 += bits / (c.decode_mbit_s * 1e6);
        }
    }
    let _ = writeln!(
        s,
        "\nCoût de décodage INDICATIF (temps par bloc mesuré pendant le décodage parallèle sur tous les fils, \
         blocs réussis et échoués ; référence sur un fil : `vqlab codes-bench`, CODES.md §4) :"
    );
    for (k, (bits, t)) in cost {
        let _ = writeln!(s, "  {:<22} {:8.2} Mbit/s", k, bits / t / 1e6);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ldpc::SplitMix;

    #[test]
    fn interleave_names_roundtrip() {
        for il in [
            Interleave::None,
            Interleave::State,
            Interleave::Concat(3),
            Interleave::States(3),
        ] {
            assert_eq!(Interleave::parse(&il.name()), Some(il));
        }
        assert_eq!(Interleave::parse("etats1"), None);
        assert_eq!(Interleave::parse("suite1"), None);
        assert_eq!(Interleave::States(3).packing_twin(), Interleave::Concat(3));
        assert_eq!(Interleave::State.packing_twin(), Interleave::None);
    }

    /// Flux de 3 occurrences d'une même visite, `len` bits chacune, LLR = indice global.
    fn bits3(len: usize) -> CondBits {
        CondBits {
            keys: vec![(0, 0), (0, 1), (0, 2)],
            llr: (0..3)
                .map(|o| (0..len).map(|i| (o * len + i) as f32).collect())
                .collect(),
            err: (0..3).map(|_| vec![0u8; len]).collect(),
        }
    }

    #[test]
    fn concat_has_the_packing_of_states_without_permutation() {
        // Défaut relevé en relecture : `etats3` concatène 3 états (moins de bits perdus en fin
        // d'état) ET permute ; comparé à `aucun`, il gagnait des blocs sans aucune erreur, par le
        // seul empaquetage. `suite3` isole l'empaquetage : mêmes blocs que `etats3`, ordre naturel.
        let cb = bits3(1000);
        let mut perms = HashMap::new();
        let n = 256;
        let count = |st: &[Stream<'_>]| st.iter().map(|s| s.llr.len() / n).sum::<usize>();
        let (none, kn, _) = streams(&cb, 0, 1000, Interleave::None, 3, 1, &mut perms);
        let (cat, kc, lc) = streams(&cb, 0, 1000, Interleave::Concat(3), 3, 1, &mut perms);
        let (shuf, ks, ls) = streams(&cb, 0, 1000, Interleave::States(3), 3, 1, &mut perms);
        // Clés des flux (codes_states.csv) : une occurrence chacun, ou le groupe des 3 états.
        assert_eq!(kn, vec![(0, 0, 0), (0, 1, 1), (0, 2, 2)]);
        assert_eq!((kc.clone(), ks), (vec![(0, 0, 2)], kc));
        assert_eq!(count(&none), 3 * (1000 / n));
        assert_eq!(count(&cat), 3000 / n);
        assert_eq!(count(&cat), count(&shuf));
        assert!(count(&cat) > count(&none));
        assert_eq!((lc, ls), (0, 0));
        // `suite3` : ordre naturel ; `etats3` : même multiensemble, autre ordre.
        let c: Vec<f32> = cat[0].llr.to_vec();
        assert!(c.iter().enumerate().all(|(i, &x)| x == i as f32));
        let mut s: Vec<f32> = shuf[0].llr.to_vec();
        assert_ne!(s, c);
        s.sort_by(f32::total_cmp);
        assert_eq!(s, c);
    }

    #[test]
    fn states_interval_does_not_fall_back_to_independent_blocks() {
        // Défaut relevé en relecture : 2 grappes de 554 blocs tous corrects donnaient, par
        // `cluster_wilson95`, l'intervalle des blocs indépendants [0,9965 ; 1].
        let k = cluster_wilson95(&[(554, 554); 2]);
        assert_eq!(k.n_eff, 1108.0);
        assert!(k.lo > 0.99);
        let (lo, hi, m) = states_wilson95(&[(554, 554); 2]);
        assert_eq!(m, 2.0);
        assert!((lo - 0.3424).abs() < 1e-3, "{lo}");
        assert_eq!(hi, 1.0);
        let (lo6, _, m6) = states_wilson95(&[(184, 184); 6]);
        assert_eq!(m6, 6.0);
        assert!((lo6 - 0.6097).abs() < 1e-3, "{lo6}");
        // Tout échoue : la borne haute reste celle de 6 tirages, pas de 4 380 blocs.
        let (_, hi0, _) = states_wilson95(&[(0, 730); 6]);
        assert!((hi0 - 0.3903).abs() < 1e-3, "{hi0}");
        // Grappes inégales : effectif de Kish des poids, au plus le nombre de grappes.
        let (_, _, mu) = states_wilson95(&[(10, 10), (1, 1), (1, 1)]);
        assert!(mu < 3.0 && mu > 1.0, "{mu}");
        // Toujours au moins aussi large que l'intervalle par grappes de Kish.
        for cl in [
            vec![(100u64, 120u64), (90, 120), (120, 120), (60, 120)],
            vec![(5, 10), (6, 10), (4, 10)],
        ] {
            let k = cluster_wilson95(&cl);
            let (lo, hi, _) = states_wilson95(&cl);
            assert!(lo <= k.lo + 1e-12 && hi >= k.hi - 1e-12, "{cl:?}");
        }
        assert_eq!(states_wilson95(&[]).2, 0.0);
    }

    #[test]
    fn fine_information_bounds_the_hist_gmi() {
        // Défaut relevé en relecture : l'information de METRIQUES (cases deux fois plus larges que
        // celles du modèle `hist`) pouvait être dépassée par la GMI. Canal binaire gaussien
        // σ = 0,8 sur une plage souple large : la GMI `hist` dépasse l'information grossière mais
        // pas celle calculée à la résolution du modèle.
        let mut rng = SplitMix::new(17);
        let n = 40_000usize;
        let mut cs = CondSoft {
            bits: 1,
            soft_range: (-40.0, 40.0),
            symbols: n,
            ..Default::default()
        };
        for state in 0..4u32 {
            let mut soft = Vec::with_capacity(n);
            let mut sym = Vec::with_capacity(n);
            for _ in 0..n {
                let t = (rng.next_u64() & 1) as u8;
                let y = (2.0 * f64::from(t) - 1.0) + 0.8 * rng.gaussian();
                soft.push(y as f32);
                sym.push(t | ((u8::from(y >= 0.0) ^ t) << 4));
            }
            cs.occ.insert(
                (0, state),
                Occ {
                    valid: n,
                    soft,
                    sym,
                },
            );
        }
        let spec = ClassSpec {
            name: "*".into(),
            start: 0,
            end: n,
            range: cs.soft_range,
        };
        let mut cb = CondBits {
            keys: cs.occ.keys().copied().collect(),
            llr: (0..4).map(|_| vec![0f32; n]).collect(),
            err: (0..4).map(|_| vec![ERASED; n]).collect(),
        };
        let st = class_llrs(&cs, &spec, LlrKind::Hist, &mut cb).unwrap();
        let coarse = st.mi.mutual_information().0;
        let fine = st.mi_fine.mutual_information().0;
        let gmi = st.gmi[1].result().gmi_bits;
        assert!(
            gmi > coarse + 0.005,
            "GMI {gmi} contre I grossière {coarse}"
        );
        assert!(gmi <= fine + 0.003, "GMI {gmi} contre I fine {fine}");
        // Borne publiée : le maximum.
        let report_like = [coarse, fine, gmi].into_iter().fold(f64::NAN, f64::max);
        assert!(report_like >= gmi);
    }

    #[test]
    fn store_memory_is_reported() {
        let mut s = SoftStore::new(None);
        let mut c = CondSoft {
            bits: 2,
            symbols: 1000,
            ..Default::default()
        };
        for st in 0..6 {
            c.occ.insert(
                (0, st),
                Occ {
                    valid: 1000,
                    soft: vec![0.0; 1000],
                    sym: vec![0; 1000],
                },
            );
        }
        s.conds.insert(3, c);
        assert_eq!(s.bytes(), 6 * 1000 * 5);
        assert_eq!(s.eval_bytes(), 6 * 1000 * 2 * 10);
    }

    #[test]
    fn selection_roundtrips_through_best_json() {
        let ce = |label: &str, class: &str, code: &str, il: &str, u: f64| CodeEval {
            cond: 0,
            label: label.into(),
            class: class.into(),
            interleave: il.into(),
            code: code.into(),
            family: "ldpc",
            n_bits: 2016,
            k_bits: 1008,
            blocks_displayed: 10,
            blocks_lost: 0,
            blocks_eval: 10,
            blocks_decoded: 10,
            ok_decoded: 10,
            undetected: 0,
            iter_mean: 1.0,
            blocks_ok: 10.0,
            bler: 0.0,
            bler_ci95: (0.0, 0.1),
            bler_ci95_blocks: (0.0, 0.1),
            bler_ci95_states: (0.0, 0.5),
            clusters: 2,
            n_eff: 10.0,
            m_eff: 2.0,
            utile_octet_s: u,
            utile_ci95_octet_s: (u * 0.9, u),
            utile_ci95_states_octet_s: (u * 0.3, u),
            decode_mbit_s: 1.0,
        };
        let b = BestEval {
            cond: 0,
            label: "p0-c1".into(),
            modulation: "haar".into(),
            data: "prbs",
            information_bit_s: 1.0,
            gmi_bit_s: 1.0,
            bound_bit_s: 1.0,
            rs191: None,
            best: Some(ce("p0-c1", "*", "LDPC(2016,1008)", "etat", 5.0)),
            best_per_class_octet_s: Some(7.0),
            per_class: vec![("B".into(), "RS(255,223) dur".into(), "aucun".into(), 7.0)],
            efficiency: 1.0,
            efficiency_bound: 1.0,
        };
        let json = serde_json::to_string(&vec![b]).unwrap();
        let sel = parse_selection(&json).unwrap();
        assert_eq!(
            sel,
            vec![Selection {
                label: "p0-c1".into(),
                best: Some(("LDPC(2016,1008)".into(), "etat".into())),
                per_class: vec![("B".into(), "RS(255,223) dur".into(), "aucun".into())],
            }]
        );
        // Sur un autre jeu, le code choisi est relu tel quel, même s'il n'y est plus le meilleur.
        let mut r = CodesReport {
            llr: LlrKind::Gauss,
            alpha: None,
            max_iter: 50,
            max_blocks: 4000,
            ldpc: vec![],
            classes: vec![],
            codes: vec![
                ce("p0-c1", "*", "LDPC(2016,1008)", "etat", 3.0),
                ce("p0-c1", "*", "LDPC(2016,504)", "aucun", 4.0),
                ce("p0-c1", "B", "RS(255,223) dur", "aucun", 6.0),
            ],
            states: vec![],
            notes: vec![],
            wall_s: 0.0,
        };
        r.classes.push(ClassEval {
            cond: 0,
            label: "p0-c1".into(),
            modulation: "haar".into(),
            decoder: String::new(),
            data: "prbs",
            class: "*".into(),
            symbols_per_state: 1,
            bits: 1,
            occurrences: 1,
            states_displayed: 1,
            duration_s: 1.0,
            symbols_observed: 1,
            calib_split: "etats",
            ber_hard: 0.0,
            mi_plugin_bits: 1.0,
            mi_bits: 1.0,
            mi_fine_plugin_bits: 1.0,
            mi_fine_bits: 1.0,
            bound_bits: 1.0,
            gmi_gauss: GmiAccum::new(1).result(),
            gmi_hist: GmiAccum::new(1).result(),
            gmi_bits: 1.0,
            brut_affiche_bit_s: 1.0,
            information_bit_s: 1.0,
            bound_bit_s: 1.0,
            gmi_bit_s: 1.0,
        });
        let h = held_out(&r, &sel);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].eval.as_ref().unwrap().utile_octet_s, 3.0);
        assert_eq!(h[0].per_class_octet_s, Some(6.0));
        assert_eq!(h[0].per_class_missing, 0);
        assert_eq!(h[0].own_best_octet_s, 4.0);
        // Réunion de lots.
        let m = merge_reports(vec![r.clone(), r]).unwrap();
        assert_eq!(m.codes.len(), 6);
        assert!(merge_reports(vec![]).is_none());
    }

    #[test]
    fn rs_coset_decoding_equals_true_codeword_decoding() {
        // Décoder « mot nul + erreurs » ≡ décoder « vrai mot + mêmes erreurs » (RS à syndromes).
        let c = RsCodec::new(255, 191).unwrap();
        let mut rng = SplitMix::new(3);
        for trial in 0..200 {
            let msg: Vec<u8> = (0..191).map(|_| rng.next_u64() as u8).collect();
            let word = c.encode(&msg);
            let nerr = 20 + trial % 30;
            let mut e = vec![0u8; 255];
            for _ in 0..nerr {
                e[rng.below(255)] ^= (rng.next_u64() | 1) as u8;
            }
            let mut r: Vec<u8> = word.iter().zip(&e).map(|(a, b)| a ^ b).collect();
            let real = c.decode(&mut r, &[]).is_ok() && r == word;
            let mut z = e.clone();
            let coset = c.decode(&mut z, &[]).is_ok() && z.iter().all(|&x| x == 0);
            assert_eq!(real, coset, "essai {trial}");
        }
    }

    #[test]
    fn rs_word_packs_msb_first_and_erasures() {
        let mut err = vec![0u8; 16];
        err[0] = 1;
        err[15] = 1;
        err[9] = ERASED;
        let llr = vec![1.0f32; 16];
        let (w, er, _) = rs_word(&err, &llr);
        assert_eq!(w, vec![0x80, 0]);
        assert_eq!(er, vec![1]);
    }
}
