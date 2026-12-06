//! Sessions à types mêlés côté outils (ADR 0012, révision FF1-H § 4.6, lot A5) : analyse de
//! `fast-decode --types` et `--skip-policy`, et rapport PAR TYPE de la session du fichier
//! (`types.csv`, section « types » de `summary.txt`, clé `types` de `summary.json`).
//!
//! Le récepteur ne connaît pas le programme de l'émetteur : la table `T` du rapport est apprise
//! des bandeaux lus de l'étiquette du fichier (type de l'octet \[7\] rangé sous le résidu
//! `compteur mod p` ; la dernière lecture d'un résidu l'emporte). Définitions (une ligne par type
//! de cette session, dans l'ordre des résidus) :
//!
//! - `etats_affiches` : états du type entre le premier et le dernier compteur lus dans les
//!   bandeaux du fichier (par `T` ; session à un type : tous) ;
//! - `etats_observes` : états du type vus par le front, passés au décodeur ou écartés avant
//!   démodulation (exclus par `--types`, sautés par la politique de saut) ;
//! - `etats_decodes` : états du type passés au décodeur (comme « états décodés » du résumé,
//!   qu'un bloc y soit décodé ou non) ; `etats_sautes` : sautés (§ 4.5) ;
//! - `blocs_affiches` = `etats_affiches × B_t` ; `blocs_decodes` : blocs rendus (CRC juste) ;
//!   `pertes_pct` = 100 × (1 − blocs décodés / blocs affichés) : un état affiché jamais
//!   observé compte ses `B_t` blocs perdus (ADR 0013 D-k2 (b)) ;
//! - `iterations` : itérations LDPC cumulées ; `symboles_livres` : symboles neufs livrés à la
//!   fontaine par les états du type ;
//! - `net_d5_kio_s` = `S_t × 256 × f_t / 1,10 × 0,998 / 1 024`, `f_t` = cadence d'états
//!   mesurée × part du type dans `T` ; `debit_livre_kio_s` : symboles livrés × 256 / 1 024 /
//!   (temps capteur de la première image utile au fichier complet, ou à la dernière image) ;
//! - `etats_4_marqueurs` : états décodés dont TOUTES les observations viennent d'images à
//!   quatre marqueurs (critère par image de l'ADR 0013 D-k2, `apres_c0_regle.py` : aucune
//!   condition sur les cellules observées, qu'une capture réelle ne voit jamais toutes) ;
//!   `blocs_4_marqueurs`, `perdus_4_marqueurs` : leurs blocs et leurs blocs perdus (règle C3).
//!
//! États affichés dont le résidu n'a JAMAIS été lu dans un bandeau (état jamais vu, par exemple
//! quand la caméra filme moins d'images par seconde que l'émetteur n'affiche d'états) : leur type
//! est inconnu du récepteur ; ils forment une ligne `inconnu` (cellule et code vides) en session
//! mêlée.
//!
//! Bornes : 64 étiquettes, 4 096 lignes (étiquette, type), 256 états écartés en attente et
//! 64 états en cours d'observation ; aucune allocation qui dépende d'un octet de bandeau
//! au-delà.

use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write as _;

use serde::Serialize;
use vq_fast::ff1::front::{TypeDrop, TypeDropCause};
use vq_fast::ff1::program::{MAX_PERIOD, PROGRAM_CELLS};
use vq_fast::ff1::{Ff1CodeSet, Ff1Header, Ff1Type, StateDecoded, TypeFilter, MAX_TYPES};

use crate::fastdecode::{NET_EPSILON, NET_USEFUL_FRACTION};

/// Valeur de `--types`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum TypesArg {
    /// Tous les types (défaut).
    #[default]
    All,
    /// Tous sauf le plus dense (condition 5 du critère de G).
    ExcludeDensest,
    /// Le seul type le plus robuste (diagnostic).
    Robust,
    /// Liste de types `c<cellule>:<code>` (1 à 6, distincts).
    List(Vec<Ff1Type>),
}

/// Longueur maximale du texte de `--types` (octets).
const MAX_TYPES_TEXT: usize = 128;

impl TypesArg {
    /// Analyse `all`, `exclude-densest`, `robust` ou une liste `c8:3,c12:3`.
    pub fn parse(s: &str) -> Result<TypesArg, String> {
        let t = s.trim();
        if t.len() > MAX_TYPES_TEXT {
            return Err(format!(
                "--types : texte trop long ({} octets, au plus {MAX_TYPES_TEXT})",
                t.len()
            ));
        }
        match t {
            "all" => return Ok(TypesArg::All),
            "exclude-densest" => return Ok(TypesArg::ExcludeDensest),
            "robust" => return Ok(TypesArg::Robust),
            _ => {}
        }
        let mut v: Vec<Ff1Type> = Vec::new();
        for part in t.split(',') {
            let p = part.trim();
            let bad = || {
                format!(
                    "--types : « {p} » mal formé (all, exclude-densest, robust ou liste \
                     c<cellule>:<code>, ex. c8:3,c12:3)"
                )
            };
            let (cell, code) = p
                .strip_prefix('c')
                .and_then(|r| r.split_once(':'))
                .ok_or_else(bad)?;
            let num = |x: &str| -> Option<u8> {
                (!x.is_empty() && x.len() <= 3 && x.bytes().all(|b| b.is_ascii_digit()))
                    .then(|| x.parse().ok())
                    .flatten()
            };
            let (cell, code) = (num(cell).ok_or_else(bad)?, num(code).ok_or_else(bad)?);
            if !PROGRAM_CELLS.contains(&cell) {
                return Err(format!(
                    "--types : cellule {cell} px refusée (admises : 2, 3, 4, 6, 8, 12)"
                ));
            }
            if code > 15 {
                return Err(format!("--types : code {code} refusé"));
            }
            let k = Ff1Type {
                cell_px: cell,
                code,
            };
            if v.contains(&k) {
                return Err(format!("--types : type répété {k}"));
            }
            if v.len() == MAX_TYPES {
                return Err(format!("--types : plus de {MAX_TYPES} types"));
            }
            v.push(k);
        }
        Ok(TypesArg::List(v))
    }

    /// Filtre du récepteur ; les codes de la liste doivent appartenir au jeu `set`.
    pub fn filter(&self, set: Ff1CodeSet) -> Result<TypeFilter, String> {
        Ok(match self {
            TypesArg::All => TypeFilter::All,
            TypesArg::ExcludeDensest => TypeFilter::ExcludeDensest,
            TypesArg::Robust => TypeFilter::Robust,
            TypesArg::List(v) => {
                if let Some(k) = v.iter().find(|k| set.params(k.code).is_none()) {
                    return Err(format!(
                        "--types : code {} hors du jeu admis (codes 4 à 6 : --experimental-codes)",
                        k.code
                    ));
                }
                TypeFilter::only(v).ok_or("--types : liste vide ou trop longue")?
            }
        })
    }

    /// Forme lisible (rapport).
    pub fn label(&self) -> String {
        match self {
            TypesArg::All => "all".into(),
            TypesArg::ExcludeDensest => "exclude-densest".into(),
            TypesArg::Robust => "robust".into(),
            TypesArg::List(v) => v
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(","),
        }
    }
}

/// Analyse `on` ou `off` (`--skip-policy`).
pub fn parse_on_off(s: &str) -> Result<bool, String> {
    match s.trim() {
        "on" => Ok(true),
        "off" => Ok(false),
        o => Err(format!("« {o} » : on ou off attendu")),
    }
}

/// Rapport d'un type de la session du fichier (une ligne de `types.csv`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TypeStats {
    /// Type (`c2:3`), ou `inconnu` : états affichés de résidus jamais lus.
    #[serde(rename = "type")]
    pub label: String,
    /// Type connu (faux pour la ligne `inconnu`).
    pub known: bool,
    /// Cellule (px).
    pub cell_px: u8,
    /// Identifiant de code.
    pub code: u8,
    /// Résidus de `T` portant ce type (session à un type : `p` = 1, 1 résidu).
    pub residues: u32,
    /// Période apprise de `T` (1 à un type).
    pub period: u32,
    /// Blocs par état `B_t` sur l'écran de la session (0 si le format est refusé).
    pub blocks_per_state: usize,
    /// Symboles de données par état `S_t`.
    pub data_symbols_per_state: usize,
    /// `etats_affiches`.
    pub states_shown: u64,
    /// `etats_observes`.
    pub states_observed: u64,
    /// `etats_decodes`.
    pub states_decoded: u64,
    /// `etats_sautes` (politique de saut).
    pub states_skipped: u64,
    /// États exclus par `--types` (ou tant que le filtre n'est pas décidable).
    pub states_excluded: u64,
    /// `blocs_affiches`.
    pub blocks_shown: u64,
    /// `blocs_decodes`.
    pub blocks_decoded: u64,
    /// `pertes_pct` (`None` : aucun bloc affiché connu).
    pub loss_pct: Option<f64>,
    /// Itérations LDPC cumulées.
    pub iterations: u64,
    /// `symboles_livres`.
    pub symbols_delivered: u64,
    /// `net_d5_kio_s` (`None` : cadence inconnue).
    pub net_d5_kio_s: Option<f64>,
    /// `debit_livre_kio_s` (`None` : durée nulle ou inconnue).
    pub delivered_kio_s: Option<f64>,
    /// `etats_4_marqueurs`.
    pub states_4_markers: u64,
    /// `blocs_4_marqueurs`.
    pub blocks_4_markers: u64,
    /// `perdus_4_marqueurs`.
    pub lost_4_markers: u64,
}

/// En-tête de `types.csv` (révision FF1-H § 4.6).
pub const TYPES_CSV_HEADER: &str = "type,cellule,code,etats_affiches,etats_observes,etats_decodes,\
etats_sautes,blocs_affiches,blocs_decodes,pertes_pct,iterations,symboles_livres,net_d5_kio_s,\
debit_livre_kio_s,etats_4_marqueurs,blocs_4_marqueurs,perdus_4_marqueurs";

/// Contenu de `types.csv`.
pub fn types_csv(rows: &[TypeStats]) -> String {
    let mut s = String::from(TYPES_CSV_HEADER);
    s.push('\n');
    let f = |v: Option<f64>, d: usize| v.map_or(String::new(), |x| format!("{x:.d$}"));
    for r in rows {
        let (cell, code) = if r.known {
            (r.cell_px.to_string(), r.code.to_string())
        } else {
            (String::new(), String::new())
        };
        let _ = writeln!(
            s,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            r.label,
            cell,
            code,
            r.states_shown,
            r.states_observed,
            r.states_decoded,
            r.states_skipped,
            r.blocks_shown,
            r.blocks_decoded,
            f(r.loss_pct, 4),
            r.iterations,
            r.symbols_delivered,
            f(r.net_d5_kio_s, 2),
            f(r.delivered_kio_s, 2),
            r.states_4_markers,
            r.blocks_4_markers,
            r.lost_4_markers
        );
    }
    s
}

/// Débit NET D5 d'un type (Kio/s) : `S_t × 256 × f_t / (1 + ε) × 0,998 / 1 024`, ε = 10 %
/// (ADR 0013 D1).
pub fn net_d5_kio_s(data_symbols: usize, type_states_per_s: f64) -> f64 {
    data_symbols as f64 * 256.0 * type_states_per_s / (1.0 + NET_EPSILON) * NET_USEFUL_FRACTION
        / 1024.0
}

/// Étiquettes suivies au plus.
const MAX_TAGS: usize = 64;
/// Lignes (étiquette, type) au plus.
const MAX_ROWS: usize = 4096;
/// États écartés gardés en attente (un état peut encore être décodé ensuite).
const MAX_PENDING_DROPS: usize = 256;
/// États suivis pour la règle des quatre marqueurs.
const MAX_WATCHED: usize = 64;

/// Types lus dans les bandeaux d'une étiquette.
#[derive(Clone, Debug)]
struct TagTypes {
    tag: [u8; 8],
    /// Écran `(L, H, M)` du dernier bandeau lu.
    screen: (u16, u16, u8),
    /// Période (0 : session à un type).
    period: u32,
    /// `T` apprise (dernière lecture par résidu).
    slots: [Option<Ff1Type>; MAX_PERIOD],
    /// Type de la session à un type (dernier bandeau sans `FLAG_MIXED`).
    single: Option<Ff1Type>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Row {
    decoded: u64,
    blocks_decoded: u64,
    iterations: u64,
    symbols: u64,
    skipped: u64,
    excluded: u64,
    states_4: u64,
    blocks_4: u64,
    lost_4: u64,
}

/// Comptes par type d'une capture (voir l'en-tête du module).
#[derive(Debug, Default)]
pub struct TypeLedger {
    tags: Vec<TagTypes>,
    rows: BTreeMap<([u8; 8], Ff1Type), Row>,
    /// États écartés avant démodulation, pas encore comptés : (étiquette, compteur, type,
    /// cause).
    pending: VecDeque<([u8; 8], u32, Ff1Type, TypeDropCause)>,
    /// États observés : compteur → toutes leurs images avaient-elles leurs quatre marqueurs ?
    watched: VecDeque<(u32, bool)>,
    /// Un bandeau de session mêlée a été lu.
    pub mixed_seen: bool,
    /// Un état d'une session mêlée a été décodé (colonne `type` de `etats.csv`).
    pub mixed_states: bool,
}

impl TypeLedger {
    /// Comptes vides.
    pub fn new() -> TypeLedger {
        TypeLedger::default()
    }

    fn row(&mut self, tag: [u8; 8], kind: Ff1Type) -> Option<&mut Row> {
        if !self.rows.contains_key(&(tag, kind)) && self.rows.len() >= MAX_ROWS {
            return None;
        }
        Some(self.rows.entry((tag, kind)).or_default())
    }

    /// Bandeau lu (et accepté par le front).
    pub fn note_header(&mut self, h: &Ff1Header) {
        if h.mire() {
            return;
        }
        let screen = (h.format.width, h.format.height, h.format.module);
        let i = match self.tags.iter().position(|t| t.tag == h.tag) {
            Some(i) => i,
            None if self.tags.len() < MAX_TAGS => {
                self.tags.push(TagTypes {
                    tag: h.tag,
                    screen,
                    period: 0,
                    slots: [None; MAX_PERIOD],
                    single: None,
                });
                self.tags.len() - 1
            }
            None => return,
        };
        let t = &mut self.tags[i];
        t.screen = screen;
        match h.period() {
            Some(p) if h.mixed() => {
                self.mixed_seen = true;
                if t.period != p {
                    t.period = p;
                    t.slots = [None; MAX_PERIOD];
                }
                t.slots[(h.counter % p) as usize] = Some(h.kind());
            }
            _ => t.single = Some(h.kind()),
        }
    }

    /// Bilan d'une image : session du front, positions observées (passées à l'assemblage),
    /// états écartés à cause de leur type, image vue sur ses quatre marqueurs.
    pub fn note_frame(
        &mut self,
        session: Option<&Ff1Header>,
        observed: &[(u64, u64)],
        drops: &[TypeDrop],
        four_markers: bool,
    ) {
        for &(pos, _) in observed {
            let c = pos as u32;
            match self.watched.iter_mut().find(|(x, _)| *x == c) {
                Some(e) => e.1 &= four_markers,
                None => {
                    if self.watched.len() >= MAX_WATCHED {
                        self.watched.pop_front();
                    }
                    self.watched.push_back((c, four_markers));
                }
            }
        }
        let Some(s) = session else { return };
        for d in drops {
            let c = d.pos as u32;
            if self
                .pending
                .iter()
                .any(|(t, x, _, _)| *t == s.tag && *x == c)
            {
                continue;
            }
            if self.pending.len() >= MAX_PENDING_DROPS {
                if let Some(old) = self.pending.pop_front() {
                    self.count_drop(old);
                }
            }
            self.pending.push_back((s.tag, c, d.kind, d.cause));
        }
    }

    fn count_drop(&mut self, (tag, _, kind, cause): ([u8; 8], u32, Ff1Type, TypeDropCause)) {
        if let Some(r) = self.row(tag, kind) {
            match cause {
                TypeDropCause::Skipped => r.skipped += 1,
                TypeDropCause::Excluded => r.excluded += 1,
            }
        }
    }

    /// État décodé (passé au LDPC) et symboles neufs qu'il a livrés à la fontaine.
    pub fn note_state(&mut self, st: &StateDecoded, new_symbols: u64) {
        let c = st.report.counter;
        let tag = st.session.tag;
        self.mixed_states |= st.session.mixed();
        // Un état écarté par une image puis décodé grâce à une autre n'est pas un état écarté.
        self.pending.retain(|(t, x, _, _)| !(*t == tag && *x == c));
        let all4 = match self.watched.iter().position(|(x, _)| *x == c) {
            Some(i) => self.watched.remove(i).is_some_and(|(_, b)| b),
            None => false,
        };
        if st.session.mire() {
            return;
        }
        let r = &st.report;
        let decoded = st.blocks.len() as u64;
        if let Some(row) = self.row(tag, st.session.kind()) {
            row.decoded += 1;
            row.blocks_decoded += decoded;
            row.iterations += r.iterations;
            row.symbols += new_symbols;
            // Critère par image (ADR 0013 D-k2) : sans condition sur les cellules observées
            // (relecture A5 : sur F-r3, 0 état sur 621 les voit toutes).
            if all4 {
                row.states_4 += 1;
                row.blocks_4 += r.blocks as u64;
                row.lost_4 += (r.blocks as u64).saturating_sub(decoded);
            }
        }
    }

    /// Clôt la capture : les états écartés encore en attente sont comptés.
    pub fn close(&mut self) {
        while let Some(d) = self.pending.pop_front() {
            self.count_drop(d);
        }
    }

    /// Rapport par type de l'étiquette `tag` : `counters` = premier et dernier compteurs lus
    /// dans ses bandeaux, `states_per_s` = cadence d'états mesurée, `seconds` = durée du débit
    /// livré, `set` = jeu de codes.
    pub fn report(
        &self,
        tag: [u8; 8],
        counters: Option<(u32, u32)>,
        states_per_s: Option<f64>,
        seconds: Option<f64>,
        set: Ff1CodeSet,
    ) -> Vec<TypeStats> {
        let Some(t) = self.tags.iter().find(|t| t.tag == tag) else {
            return Vec::new();
        };
        // Types de la session : ordre des résidus de `T` (ou type unique), puis ceux qui n'ont
        // été vus que décodés ou écartés (entrée contestée, autre période).
        let p = t.period;
        let mut kinds: Vec<Ff1Type> = Vec::new();
        if p > 0 {
            for k in t.slots[..p as usize].iter().flatten() {
                if !kinds.contains(k) {
                    kinds.push(*k);
                }
            }
        } else if let Some(k) = t.single {
            kinds.push(k);
        }
        let lowest = Ff1Type {
            cell_px: 0,
            code: 0,
        };
        for ((rt, k), _) in self.rows.range((tag, lowest)..) {
            if *rt != tag {
                break;
            }
            if !kinds.contains(k) {
                kinds.push(*k);
            }
        }
        let span = counters.and_then(|(a, b)| {
            let n = u64::from(b.wrapping_sub(a)) + 1;
            (n < 1 << 20).then_some((a, n))
        });
        let (w, h, m) = t.screen;
        let mut rows: Vec<TypeStats> = kinds
            .into_iter()
            .map(|k| {
                let row = self.rows.get(&(tag, k)).copied().unwrap_or_default();
                let residues: Vec<u32> = if p > 0 {
                    (0..p).filter(|&r| t.slots[r as usize] == Some(k)).collect()
                } else if t.single == Some(k) {
                    vec![0]
                } else {
                    Vec::new()
                };
                let period = p.max(1);
                let shown = span.map_or(0, |(a, n)| {
                    residues
                        .iter()
                        .map(|&r| count_residue(a, n, r, period))
                        .sum()
                });
                let cap = k.format(w, h, m).capacity_in(set).ok();
                let (b, s) = cap.map_or((0, 0), |c| (c.blocks, c.data_symbols));
                let blocks_shown = shown * b as u64;
                let share = residues.len() as f64 / f64::from(period);
                TypeStats {
                    label: k.to_string(),
                    known: true,
                    cell_px: k.cell_px,
                    code: k.code,
                    residues: residues.len() as u32,
                    period,
                    blocks_per_state: b,
                    data_symbols_per_state: s,
                    states_shown: shown,
                    states_observed: row.decoded + row.skipped + row.excluded,
                    states_decoded: row.decoded,
                    states_skipped: row.skipped,
                    states_excluded: row.excluded,
                    blocks_shown,
                    blocks_decoded: row.blocks_decoded,
                    loss_pct: (blocks_shown > 0).then(|| {
                        (100.0 * (1.0 - row.blocks_decoded as f64 / blocks_shown as f64)).max(0.0)
                    }),
                    iterations: row.iterations,
                    symbols_delivered: row.symbols,
                    net_d5_kio_s: states_per_s.map(|f| net_d5_kio_s(s, f * share)),
                    delivered_kio_s: seconds
                        .filter(|d| *d > 0.0)
                        .map(|d| row.symbols as f64 * 256.0 / 1024.0 / d),
                    states_4_markers: row.states_4,
                    blocks_4_markers: row.blocks_4,
                    lost_4_markers: row.lost_4,
                }
            })
            .collect();
        // Session mêlée : états affichés dont le résidu n'a jamais été lu (type inconnu).
        if p > 0 {
            let free: Vec<u32> = (0..p).filter(|&r| t.slots[r as usize].is_none()).collect();
            let shown: u64 = span.map_or(0, |(a, n)| {
                free.iter().map(|&r| count_residue(a, n, r, p)).sum()
            });
            if shown > 0 {
                rows.push(TypeStats {
                    label: "inconnu".into(),
                    residues: free.len() as u32,
                    period: p,
                    states_shown: shown,
                    ..TypeStats::default()
                });
            }
        }
        rows
    }
}

/// Compteurs de `[a, a + n)` (modulo 2³²) congrus à `r` modulo `p` (`p` divise 2³²).
fn count_residue(a: u32, n: u64, r: u32, p: u32) -> u64 {
    let p64 = u64::from(p);
    // Premier rang j ≥ 0 tel que (a + j) mod p = r.
    let first = u64::from((r + p - a % p) % p);
    if first >= n {
        0
    } else {
        (n - first - 1) / p64 + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vq_fast::ff1::FLAG_MIXED;

    fn t(cell_px: u8, code: u8) -> Ff1Type {
        Ff1Type { cell_px, code }
    }

    #[test]
    fn types_argument_grammar_and_refusals() {
        assert_eq!(TypesArg::parse("all").unwrap(), TypesArg::All);
        assert_eq!(
            TypesArg::parse(" exclude-densest ").unwrap(),
            TypesArg::ExcludeDensest
        );
        assert_eq!(TypesArg::parse("robust").unwrap(), TypesArg::Robust);
        assert_eq!(
            TypesArg::parse("c8:3, c12:3").unwrap(),
            TypesArg::List(vec![t(8, 3), t(12, 3)])
        );
        for bad in [
            "",
            "c5:3",
            "c2",
            "c2:x",
            "2:3",
            "c2:3,c2:3",
            "c2:16",
            "c2:3,c3:3,c4:3,c6:3,c8:3,c12:3,c2:0",
            "c0002:3",
            &"c2:3,".repeat(40),
        ] {
            assert!(TypesArg::parse(bad).is_err(), "{bad:?}");
        }
        assert_eq!(TypesArg::parse("c2:3,c12:0").unwrap().label(), "c2:3,c12:0");
        // Code expérimental : refusé sans --experimental-codes.
        let l = TypesArg::parse("c2:5").unwrap();
        assert!(l.filter(Ff1CodeSet::Decided).is_err());
        assert!(l.filter(Ff1CodeSet::WithExperimental).is_ok());
        assert!(parse_on_off("on").unwrap() && !parse_on_off("off").unwrap());
        assert!(parse_on_off("oui").is_err());
    }

    #[test]
    fn residues_are_counted_across_the_counter_wrap() {
        // [a, a + n) brut contre formule, rebouclage compris.
        for &(a, n) in &[
            (0u32, 1u64),
            (5, 40),
            (u32::MAX - 20, 100),
            (17, 16),
            (3, 0),
        ] {
            for p in [16u32, 32, 64] {
                for r in 0..p {
                    let brute = (0..n)
                        .filter(|&j| a.wrapping_add(j as u32) % p == r)
                        .count() as u64;
                    assert_eq!(count_residue(a, n, r, p), brute, "{a} {n} {r} {p}");
                }
            }
        }
    }

    fn header(counter: u32, kind: Ff1Type, mixed: bool) -> Ff1Header {
        Ff1Header {
            format: kind.format(1280, 800, 8),
            flags: if mixed { FLAG_MIXED } else { 0 },
            counter,
            tag: *b"TYPESTAG",
        }
    }

    /// `T` apprise des bandeaux, états affichés par résidu, écartés en attente puis comptés,
    /// état écarté puis décodé compté une seule fois, bornes des files.
    #[test]
    fn ledger_learns_t_and_counts_shown_and_dropped_states() {
        let (a, b) = (t(2, 3), t(4, 0));
        let mut l = TypeLedger::new();
        // Programme de période 16 : résidus pairs → c2:3, impairs → c4:0.
        for c in 0..16u32 {
            l.note_header(&header(c, if c % 2 == 0 { a } else { b }, true));
        }
        assert!(l.mixed_seen);
        let s = Ff1Header {
            format: a.format(1280, 800, 8),
            flags: FLAG_MIXED,
            counter: 0,
            tag: *b"TYPESTAG",
        };
        let drop = |pos: u64, kind, cause| TypeDrop { pos, kind, cause };
        l.note_frame(
            Some(&s),
            &[],
            &[
                drop(20, a, TypeDropCause::Excluded),
                drop(21, b, TypeDropCause::Skipped),
            ],
            true,
        );
        // Même état revu dans l'image suivante : une seule fois.
        l.note_frame(Some(&s), &[], &[drop(20, a, TypeDropCause::Excluded)], true);
        l.close();
        let rows = l.report(
            *b"TYPESTAG",
            Some((0, 99)),
            Some(20.0),
            Some(10.0),
            Ff1CodeSet::Decided,
        );
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (rows[0].label.as_str(), rows[1].label.as_str()),
            ("c2:3", "c4:0")
        );
        assert_eq!((rows[0].states_shown, rows[1].states_shown), (50, 50));
        assert_eq!((rows[0].residues, rows[0].period), (8, 16));
        assert_eq!((rows[0].states_excluded, rows[1].states_skipped), (1, 1));
        assert_eq!(rows[0].states_observed, 1);
        let cap = a
            .format(1280, 800, 8)
            .capacity_in(Ff1CodeSet::Decided)
            .unwrap();
        assert_eq!(rows[0].blocks_shown, 50 * cap.blocks as u64);
        assert_eq!(rows[0].loss_pct, Some(100.0));
        let net = net_d5_kio_s(cap.data_symbols, 10.0);
        assert!((rows[0].net_d5_kio_s.unwrap() - net).abs() < 1e-9);
        let csv = types_csv(&rows);
        assert!(csv.starts_with(TYPES_CSV_HEADER));
        assert_eq!(csv.lines().count(), 3);
        assert_eq!(
            csv.lines().nth(1).unwrap().split(',').count(),
            TYPES_CSV_HEADER.split(',').count()
        );
        // Session à un type : une seule ligne, tous les états affichés.
        let mut one = TypeLedger::new();
        one.note_header(&header(7, a, false));
        let r = one.report(*b"TYPESTAG", Some((7, 16)), None, None, Ff1CodeSet::Decided);
        assert_eq!((r.len(), r[0].states_shown, r[0].period), (1, 10, 1));
        assert!(r[0].net_d5_kio_s.is_none());
        // Bornes : étiquettes et états écartés en attente.
        let mut h = TypeLedger::new();
        for i in 0..200u32 {
            let mut hd = header(i, a, true);
            hd.tag = i.to_le_bytes().repeat(2).try_into().unwrap();
            h.note_header(&hd);
        }
        assert_eq!(h.tags.len(), MAX_TAGS);
        let drops: Vec<TypeDrop> = (0..1000)
            .map(|p| drop(p, a, TypeDropCause::Excluded))
            .collect();
        h.note_frame(Some(&s), &[], &drops, false);
        assert_eq!(h.pending.len(), MAX_PENDING_DROPS);
        let obs: Vec<(u64, u64)> = (0..1000).map(|p| (p, 1)).collect();
        h.note_frame(Some(&s), &obs, &[], false);
        assert_eq!(h.watched.len(), MAX_WATCHED);
    }

    /// États affichés de résidus jamais lus (caméra plus lente que l'émetteur) : ligne `inconnu`
    /// (cellule et code vides) ; un état vu sur une image privée d'un marqueur ne compte pas
    /// dans les colonnes « 4 marqueurs ».
    #[test]
    fn never_read_residues_form_the_unknown_row() {
        let a = t(2, 3);
        let mut l = TypeLedger::new();
        // Résidus 0 à 11 lus, 12 à 15 jamais.
        for c in 0..12u32 {
            l.note_header(&header(c, a, true));
        }
        let rows = l.report(*b"TYPESTAG", Some((0, 31)), None, None, Ff1CodeSet::Decided);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].states_shown, rows[0].residues), (24, 12));
        let u = &rows[1];
        assert_eq!((u.label.as_str(), u.known), ("inconnu", false));
        assert_eq!((u.states_shown, u.residues, u.period), (8, 4, 16));
        let csv = types_csv(&rows);
        assert!(
            csv.lines().nth(2).unwrap().starts_with("inconnu,,,8,0,"),
            "{csv}"
        );
        // Session à un type : jamais de ligne « inconnu ».
        let mut one = TypeLedger::new();
        one.note_header(&header(3, a, false));
        let r = one.report(*b"TYPESTAG", Some((0, 99)), None, None, Ff1CodeSet::Decided);
        assert_eq!(r.len(), 1);
    }

    /// Non-régression (relecture A5) : les colonnes « 4 marqueurs » suivent le critère PAR
    /// IMAGE de l'ADR 0013 D-k2. Un état décodé dont les cellules de bord n'ont pas toutes été
    /// observées (cas de TOUS les états d'une capture réelle, F-r3 : 0,9913 à 0,9987 des
    /// cellules) compte quand toutes ses images avaient les quatre marqueurs ; un état vu sur une
    /// image à trois marqueurs ne compte pas.
    #[test]
    fn four_marker_columns_follow_the_per_image_rule() {
        let a = t(2, 3);
        let mut l = TypeLedger::new();
        l.note_header(&header(0, a, false));
        let s = header(0, a, false);
        let state = |counter: u32, observed: usize, decoded: usize| {
            let session = Ff1Header { counter, ..s };
            let mut st = StateDecoded {
                session,
                report: vq_fast::ff1::StateReport::default(),
                calib: Default::default(),
                blocks: Vec::new(),
            };
            st.report.counter = counter;
            st.report.blocks = 59;
            st.report.data_cells = 1000;
            st.report.observed_cells = observed;
            st.report.decoded = decoded;
            st
        };
        // États 1 et 2 : images à quatre marqueurs, cellules de bord manquantes ; état 3 : une
        // de ses deux images n'avait que trois marqueurs.
        l.note_frame(Some(&s), &[(1, 990), (2, 995)], &[], true);
        l.note_frame(Some(&s), &[(3, 900)], &[], true);
        l.note_frame(Some(&s), &[(3, 50)], &[], false);
        for (c, obs) in [(1u32, 990usize), (2, 995), (3, 950)] {
            l.note_state(&state(c, obs, 0), 0);
        }
        let rows = l.report(*b"TYPESTAG", Some((1, 3)), None, None, Ff1CodeSet::Decided);
        assert_eq!(rows.len(), 1);
        let r = &rows[0];
        assert_eq!(r.states_decoded, 3);
        assert_eq!(
            r.states_4_markers, 2,
            "états vus sur 4 marqueurs malgré des cellules manquantes"
        );
        assert_eq!(r.blocks_4_markers, 2 * 59);
        assert_eq!(r.lost_4_markers, 2 * 59);
    }
}
