//! Critère (e) du § 6 bis de la révision FF1-H AU-DELÀ D'UNE FENÊTRE (ADR 0012, précisions du
//! lot A5, reste n° 2 ; tranché par le lot G0, tâche « critère (e) »).
//!
//! MODÈLE DE COMPTAGE du carrousel d'une session mêlée (0 % de pertes, un chunk est complet à
//! `K + 2` symboles, comme `fast-logical --receiver count`) et VARIANTES du carrousel essayées
//! avant de trancher. Rien ici n'est une mesure : c'est un CALCUL par simulation logique.
//!
//! - `model_matches_the_carousel` : la variante « actuel » du modèle produit, état par état, les
//!   mêmes groupes (chunk, nombre de symboles) que [`FastCarousel`] (sans rattrapage) : le
//!   modèle est donc le carrousel du produit, et les variantes n'en changent que la règle de fin
//!   de passage.
//! - `prediction_follows_the_model` : la prédiction [`FastCarousel::criterion_e_prediction`]
//!   (avertissement de `vorqalux-tx send --program`) suit le modèle sur G-A, G-C, P-C et un
//!   tirage de programmes.
//! - `criterion_e_variants_table` (ignoré : plusieurs minutes en `--release`) : le tableau
//!   variante × programme × fenêtres × récepteur publié dans le rapport du lot A5 (§ 5 point 5).

use vq_fast::ff1::program::ProgramEntry;
use vq_fast::ff1::{Ff1CodeSet, Ff1Program, Ff1Type};
use vq_sched::{
    BlockSpec, FastCarousel, FastConfig, FastProgram, TypeShape, CRITERION_E_ARRIVALS,
    CRITERION_E_LIMIT,
};

/// Symboles sources par chunk (chunk de 256 Kio).
const K: u32 = 1025;
/// Réserve ε du produit (10 %).
const EPS_PPM: u32 = 100_000;

const G_A: &str = "c2:3x10,c2:0x6";
const G_C: &str = "c2:3x4,c2:2x3,c4:3x4,c8:0x5";
const P_C: &str = "c2:3x10,c3:3x3,c4:3x1,c8:3x1,c12:3x1";

/// Écran du registre de G (3200 × 2000, M = 20).
const SCREEN: (u16, u16, u8) = (3200, 2000, 20);

fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Programme du carrousel : formes réelles sur l'écran du registre et table `T`.
#[derive(Clone, Debug)]
struct Prog {
    name: String,
    shapes: Vec<(u32, u32)>,
    slots: Vec<u8>,
    most_robust: usize,
}

impl Prog {
    fn of(name: &str, program: &Ff1Program) -> Option<Prog> {
        let caps = program.capacities(SCREEN.0, SCREEN.1, SCREEN.2).ok()?;
        Some(Prog {
            name: name.to_string(),
            shapes: caps
                .iter()
                .map(|c| (c.symbols_per_block as u32, c.blocks as u32))
                .collect(),
            slots: program.slots().to_vec(),
            most_robust: program.most_robust(),
        })
    }

    fn parse(name: &str, text: &str) -> Prog {
        Prog::of(name, &Ff1Program::parse(text, Ff1CodeSet::Decided).unwrap()).unwrap()
    }

    fn fast_program(&self) -> FastProgram {
        FastProgram {
            types: self
                .shapes
                .iter()
                .map(|&(m, b)| TypeShape {
                    m,
                    blocks_per_state: b,
                })
                .collect(),
            slots: self.slots.clone(),
        }
    }

    /// États du type `t` par période.
    fn count(&self, t: usize) -> u32 {
        self.slots.iter().filter(|&&s| usize::from(s) == t).count() as u32
    }

    /// Symboles de données par état en moyenne sur la période, pour les types de `mask`.
    fn rate(&self, mask: &[bool]) -> f64 {
        let p = self.slots.len() as f64;
        (0..self.shapes.len())
            .filter(|&t| mask[t])
            .map(|t| {
                let (m, b) = self.shapes[t];
                f64::from(self.count(t)) * f64::from(b * m - 1) / p
            })
            .sum()
    }

    /// Part `s_t` des symboles de données portée par le type `t`.
    fn share(&self, t: usize) -> f64 {
        let mut one = vec![false; self.shapes.len()];
        one[t] = true;
        self.rate(&one) / self.rate(&vec![true; self.shapes.len()])
    }
}

/// Programme valide tiré (graine `draw`) : 2 à 6 types distincts, cellules {2, 3, 4, 6, 8, 12},
/// codes 0 à 3, période 16, 32 ou 64 ; chaque type a au moins un bloc sur l'écran du registre.
fn drawn_program(draw: u64) -> Prog {
    let mut attempt = 0u64;
    loop {
        let a = attempt;
        attempt += 1;
        let r = |i: u64| mix64(draw.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ (a << 32) ^ i);
        let p = [16usize, 32, 64][(r(0) % 3) as usize];
        let n = 2 + (r(1) % 5) as usize;
        let mut kinds: Vec<Ff1Type> = Vec::new();
        let mut i = 100u64;
        while kinds.len() < n {
            let kind = Ff1Type {
                cell_px: [2u8, 3, 4, 6, 8, 12][(r(i) % 6) as usize],
                code: (r(i + 1) % 4) as u8,
            };
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
            i += 2;
        }
        let mut cuts: Vec<usize> = Vec::new();
        let mut i = 2u64;
        while cuts.len() < n - 1 {
            let c = 1 + (r(i) % (p as u64 - 1)) as usize;
            if !cuts.contains(&c) {
                cuts.push(c);
            }
            i += 1;
        }
        cuts.sort_unstable();
        cuts.insert(0, 0);
        cuts.push(p);
        let entries: Vec<ProgramEntry> = kinds
            .iter()
            .zip(cuts.windows(2))
            .map(|(&kind, w)| ProgramEntry {
                kind,
                count: (w[1] - w[0]) as u32,
            })
            .collect();
        let Ok(program) = Ff1Program::new(&entries, Ff1CodeSet::Decided) else {
            continue;
        };
        if let Some(prog) = Prog::of(&format!("tirage {draw} ({program})"), &program) {
            return prog;
        }
    }
}

/// Variantes du carrousel essayées (seule la règle de fin de passage change).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    /// Carrousel du produit : passage fini quand chaque chunk a `Q = ⌈(K + 2)(1 + ε)⌉` symboles.
    Actuel,
    /// Passage allongé (au plus 2 %) pour que le type le plus robuste finisse en un nombre
    /// entier de visites : il lui en faut `n = ⌈(K + 2)/(s_r·Q − m_r)⌉` au pire chunk ;
    /// `Q' = ⌈((K + 2)/(n − 1) + m_r)/s_r⌉` si `Q' ≤ 1,02·Q`.
    PassageRobuste,
    /// Passage `Q' ∈ [Q, 1,02·Q]` qui minimise le pire rapport prédit sur tous les types.
    PassageOptimal,
    /// Quota par type proportionnel (révision FF1-H § 6 bis) : en plus de `Q`, chaque chunk
    /// reçoit au moins `⌈(K + 2)(1 + ε)·s_t⌉` symboles du type `t`.
    QuotaProportionnel,
    /// Quota par type en visites entières : au moins `⌈(K + 2)/n_t⌉ + m_t` symboles du type `t`,
    /// `n_t = max(1, ⌊1/(s_t(1 + ε))⌋)`.
    QuotaEntier,
    /// Fenêtres par type : chaque type parcourt les fenêtres à son rythme, quota `Q` de ses
    /// propres symboles (jusqu'à N fenêtres ouvertes à la fois).
    FenetresParType,
    /// Visites courtes : chaque tour visite huit fois chaque fenêtre, `⌈Q/8⌉` symboles par
    /// chunk et par visite (le reste d'une visite ne coûte plus qu'un huitième de tour).
    VisitesCourtes,
}

const VARIANTS: [Variant; 7] = [
    Variant::Actuel,
    Variant::PassageRobuste,
    Variant::PassageOptimal,
    Variant::QuotaProportionnel,
    Variant::QuotaEntier,
    Variant::FenetresParType,
    Variant::VisitesCourtes,
];

/// Visites de chaque fenêtre par tour, variante « visites courtes ».
const SHORT_VISITS: u32 = 8;

fn window_bounds(c: u32, g_count: u32, g: u32) -> (u32, u32) {
    let base = c / g_count;
    let extra = c % g_count;
    (g * base + g.min(extra), base + u32::from(g < extra))
}

/// Carrousel modèle (sans rattrapage ni ESI : chaque symbole émis est neuf).
struct Model {
    c: u32,
    windows: u32,
    shapes: Vec<(u32, u32)>,
    slots: Vec<u8>,
    variant: Variant,
    quota: u32,
    /// Visites de chaque fenêtre par tour.
    visits: u32,
    q_t: Vec<u32>,
    // Fenêtres communes.
    window: u32,
    sent: Vec<u32>,
    sent_t: Vec<Vec<u32>>,
    sat_t: Vec<u32>,
    done: u32,
    cursor: Vec<u32>,
    cursor1: Vec<u32>,
    // Fenêtres par type.
    win_t: Vec<u32>,
    own: Vec<Vec<u32>>,
    full_t: Vec<u32>,
    /// Passages achevés (fenêtres communes) ; tours du type 0 (fenêtres par type).
    passes: u64,
}

impl Model {
    fn new(prog: &Prog, c: u32, w: u32, variant: Variant) -> Model {
        let n = prog.shapes.len();
        let windows = c.div_ceil(w);
        let need = u64::from(K + 2);
        let q0 = (need * (1_000_000 + u64::from(EPS_PPM))).div_ceil(1_000_000) as u32;
        let eps = f64::from(EPS_PPM) / 1e6;
        let kk = f64::from(K + 2);
        let mut quota = q0;
        let mut q_t = vec![0u32; n];
        let max_q = (f64::from(q0) * 1.02).floor() as u32;
        match variant {
            Variant::PassageRobuste => {
                // Visites au pire chunk (un bloc de `m_r` de moins par visite) ; passage allongé
                // pour en économiser une.
                let r = prog.most_robust;
                let s = prog.share(r);
                let m = f64::from(prog.shapes[r].0);
                let low = s * f64::from(q0) - m;
                if low > 0.0 && low < kk {
                    let visits = (kk / low - 1e-9).ceil() as u32;
                    if visits >= 2 {
                        let q = ((kk / f64::from(visits - 1) + m) / s).ceil() as u32;
                        if q <= max_q {
                            quota = q.max(q0);
                        }
                    }
                }
            }
            Variant::PassageOptimal => {
                let worst = |q: u32| {
                    (0..n)
                        .map(|t| {
                            let s = prog.share(t);
                            let m = f64::from(prog.shapes[t].0);
                            // Visites au pire chunk (un bloc de moins par visite), rapport
                            // rapporté à la part moyenne.
                            let low = (s * f64::from(q) - m).max(1.0);
                            (kk / low - 1e-9).ceil().max(1.0) * s * f64::from(q) / kk
                        })
                        .fold(0.0f64, f64::max)
                };
                quota = (q0..=max_q)
                    .min_by(|&a, &b| worst(a).partial_cmp(&worst(b)).unwrap())
                    .unwrap();
            }
            Variant::QuotaProportionnel => {
                for (t, q) in q_t.iter_mut().enumerate() {
                    *q = (kk * (1.0 + eps) * prog.share(t)).ceil() as u32;
                }
            }
            Variant::QuotaEntier => {
                for (t, q) in q_t.iter_mut().enumerate() {
                    let x = prog.share(t) * (1.0 + eps);
                    let visits = if x >= 1.0 {
                        1.0
                    } else {
                        (1.0 / x).floor().max(1.0)
                    };
                    *q = (kk / visits).ceil() as u32 + prog.shapes[t].0;
                }
            }
            Variant::VisitesCourtes => quota = q0.div_ceil(SHORT_VISITS),
            Variant::Actuel | Variant::FenetresParType => {}
        }
        let (_, size0) = window_bounds(c, windows, 0);
        let mut model = Model {
            c,
            windows,
            shapes: prog.shapes.clone(),
            slots: prog.slots.clone(),
            variant,
            quota,
            visits: if variant == Variant::VisitesCourtes {
                SHORT_VISITS
            } else {
                1
            },
            q_t,
            window: 0,
            sent: vec![0; size0 as usize],
            sent_t: vec![vec![0; size0 as usize]; n],
            sat_t: vec![0; n],
            done: 0,
            cursor: vec![0; n],
            cursor1: vec![0; n],
            win_t: vec![0; n],
            own: vec![vec![0; size0 as usize]; n],
            full_t: vec![0; n],
            passes: 0,
        };
        model.reset_sat(size0);
        model
    }

    fn chunk_done(&self, i: usize) -> bool {
        self.sent[i] >= self.quota
            && (0..self.shapes.len()).all(|u| self.sent_t[u][i] >= self.q_t[u])
    }

    fn advance(&mut self) {
        self.window = (self.window + 1) % self.windows;
        self.passes += 1;
        let (_, size) = window_bounds(self.c, self.windows, self.window);
        self.sent = vec![0; size as usize];
        for s in &mut self.sent_t {
            *s = vec![0; size as usize];
        }
        self.reset_sat(size);
        self.done = 0;
    }

    /// Types satisfaits sur la fenêtre : aucun au début d'un passage, sauf ceux sans quota.
    fn reset_sat(&mut self, size: u32) {
        for (sat, &q) in self.sat_t.iter_mut().zip(&self.q_t) {
            *sat = if q == 0 { size } else { 0 };
        }
    }

    /// Groupe suivant (chunk, symboles) pour le type `t`.
    fn next_main(&mut self, count: u32, type1: bool, t: usize) -> (u32, u32) {
        if self.variant == Variant::FenetresParType {
            let (start, size) = window_bounds(self.c, self.windows, self.win_t[t]);
            loop {
                let cur = if type1 {
                    &mut self.cursor1[t]
                } else {
                    &mut self.cursor[t]
                };
                let i = (*cur % size) as usize;
                *cur = cur.wrapping_add(1);
                if self.own[t][i] >= self.quota {
                    continue;
                }
                self.own[t][i] += count;
                if self.own[t][i] >= self.quota {
                    self.full_t[t] += 1;
                    if self.full_t[t] == size {
                        self.win_t[t] = (self.win_t[t] + 1) % self.windows;
                        if t == 0 && self.win_t[t] == 0 {
                            self.passes += 1;
                        }
                        let (_, s2) = window_bounds(self.c, self.windows, self.win_t[t]);
                        self.own[t] = vec![0; s2 as usize];
                        self.full_t[t] = 0;
                    }
                }
                return (start + i as u32, count);
            }
        }
        let (start, size) = window_bounds(self.c, self.windows, self.window);
        let per_type = self.q_t.iter().any(|&q| q > 0);
        loop {
            let cur = if type1 {
                &mut self.cursor1[t]
            } else {
                &mut self.cursor[t]
            };
            let i = (*cur % size) as usize;
            *cur = cur.wrapping_add(1);
            if per_type {
                let all_sat = self.sat_t[t] == size;
                if self.chunk_done(i) || (!all_sat && self.sent_t[t][i] >= self.q_t[t]) {
                    continue;
                }
            } else if self.sent[i] >= self.quota {
                continue;
            }
            let was_done = per_type && self.chunk_done(i);
            let before_t = self.sent_t[t][i];
            self.sent[i] += count;
            self.sent_t[t][i] += count;
            if per_type {
                if before_t < self.q_t[t] && self.sent_t[t][i] >= self.q_t[t] {
                    self.sat_t[t] += 1;
                }
                if !was_done && self.chunk_done(i) {
                    self.done += 1;
                    if self.done == size {
                        self.advance();
                    }
                }
            } else if self.sent[i] >= self.quota && self.sent[i] - count < self.quota {
                self.done += 1;
                if self.done == size {
                    self.advance();
                }
            }
            return (start + i as u32, count);
        }
    }

    /// Groupes du prochain état (compteur `counter`) ; rend son type.
    fn next_state(&mut self, counter: u32, out: &mut Vec<(u32, u32)>) -> usize {
        let t = usize::from(self.slots[counter as usize % self.slots.len()]);
        let (m, b) = self.shapes[t];
        out.clear();
        out.push(self.next_main(m - 1, true, t));
        for _ in 1..b {
            out.push(self.next_main(m, false, t));
        }
        t
    }
}

/// Récepteur limité à un ensemble de types, arrivé à l'état `arrival`.
struct Rx {
    kind: Option<usize>,
    mask: Vec<bool>,
    arrival: u64,
    got: Vec<u32>,
    complete: u32,
    open: u32,
    max_open: u32,
    finish: Option<u64>,
    ideal: f64,
}

/// Résultat d'une simulation : par récepteur, rapport à la durée idéale (`None` : jamais dans la
/// limite) ; chunks ouverts au plus (reçus en partie, pas encore complets) du récepteur de tous
/// les types et des récepteurs limités à un type ; longueur mesurée d'un tour (états).
struct Run {
    outcomes: Vec<(Option<usize>, Option<f64>)>,
    open_all: u32,
    open_types: u32,
    tour: Option<f64>,
}

/// Simule `model` depuis le compteur `c0` pour des récepteurs (chaque type seul et tous les
/// types) arrivés aux instants `arrival_tours` (en tours estimés `C·Q / symboles par état`,
/// comme [`FastCarousel::criterion_e_prediction`]).
fn simulate(prog: &Prog, mut model: Model, c0: u32, arrival_tours: &[f64]) -> Run {
    let n = prog.shapes.len();
    let c = model.c;
    let all = vec![true; n];
    let tour = f64::from(c) * f64::from(model.quota) * f64::from(model.visits) / prog.rate(&all);
    let mut rxs: Vec<Rx> = Vec::new();
    for &a in arrival_tours {
        let arrival = (a * tour) as u64;
        for kind in (0..n).map(Some).chain([None]) {
            let mask: Vec<bool> = (0..n).map(|t| kind.is_none_or(|k| k == t)).collect();
            let ideal = f64::from(c) * f64::from(K + 2) / prog.rate(&mask);
            rxs.push(Rx {
                kind,
                mask,
                arrival,
                got: vec![0; c as usize],
                complete: 0,
                open: 0,
                max_open: 0,
                finish: None,
                ideal,
            });
        }
    }
    let limit = rxs
        .iter()
        .map(|r| r.arrival as f64 + 3.0 * r.ideal)
        .fold(0.0f64, f64::max) as u64
        + 64;
    let need = K + 2;
    let mut out = Vec::new();
    let mut left = rxs.len();
    let mut s = 0u64;
    let mut tour_end: Option<u64> = None;
    let per_tour = u64::from(model.windows) * u64::from(model.visits);
    while left > 0 && s < limit {
        let counter = c0.wrapping_add(s as u32);
        let t = model.next_state(counter, &mut out);
        if tour_end.is_none() && model.passes >= per_tour {
            tour_end = Some(s + 1);
        }
        for rx in rxs.iter_mut() {
            if rx.finish.is_some() || !rx.mask[t] || s < rx.arrival {
                continue;
            }
            for &(chunk, count) in &out {
                let g = &mut rx.got[chunk as usize];
                if *g >= need {
                    continue;
                }
                if *g == 0 {
                    rx.open += 1;
                    rx.max_open = rx.max_open.max(rx.open);
                }
                *g += count;
                if *g >= need {
                    rx.complete += 1;
                    rx.open -= 1;
                }
            }
            if rx.complete == c {
                rx.finish = Some(s);
                left -= 1;
            }
        }
        s += 1;
    }
    Run {
        outcomes: rxs
            .iter()
            .map(|rx| {
                (
                    rx.kind,
                    rx.finish.map(|f| (f - rx.arrival + 1) as f64 / rx.ideal),
                )
            })
            .collect(),
        open_all: rxs
            .iter()
            .filter(|rx| rx.kind.is_none())
            .map(|rx| rx.max_open)
            .max()
            .unwrap_or(0),
        open_types: rxs
            .iter()
            .filter(|rx| rx.kind.is_some())
            .map(|rx| rx.max_open)
            .max()
            .unwrap_or(0),
        // Fenêtres par type : pas de tour commun.
        tour: (model.variant != Variant::FenetresParType)
            .then(|| tour_end.map(|e| e as f64))
            .flatten(),
    }
}

/// Le modèle (variante « actuel ») reproduit le carrousel du produit, état par état.
#[test]
fn model_matches_the_carousel() {
    let progs = [
        Prog::parse("G-A", G_A),
        Prog::parse("G-C", G_C),
        Prog::parse("P-C", P_C),
        drawn_program(3),
        drawn_program(17),
    ];
    for prog in &progs {
        for (c, w) in [(2u32, 128u32), (2, 1), (40, 16), (130, 64)] {
            for c0 in [0u32, 0xFFFF_FFF7] {
                let config = FastConfig {
                    epsilon_ppm: EPS_PPM,
                    window: w,
                    catchup_permille: 0,
                    max_tours: None,
                };
                let mut fc =
                    FastCarousel::new_mixed(c, K, config, prog.fast_program(), c0).unwrap();
                let mut model = Model::new(prog, c, w, Variant::Actuel);
                assert_eq!(model.quota, fc.quota_symbols());
                let mut specs = Vec::new();
                let mut groups = Vec::new();
                for i in 0..3_000u32 {
                    let counter = c0.wrapping_add(i);
                    let a = fc.next_state_at(counter, &mut specs);
                    let b = model.next_state(counter, &mut groups);
                    assert_eq!(a, b);
                    let want: Vec<(u32, u32)> = specs
                        .iter()
                        .map(|s: &BlockSpec| {
                            let g = s.group().unwrap();
                            (g.chunk, g.count)
                        })
                        .collect();
                    assert_eq!(want, groups, "{} C = {c} W = {w} état {i}", prog.name);
                    assert_eq!(model.window, fc.current_window());
                }
            }
        }
    }
}

/// Cas de fenêtres : (étiquette, C, W). Fenêtre du produit (`vorqalux-tx`) : 128 jusqu'à 128
/// chunks, 64 au-delà ; deux fenêtres seulement avec `--window` explicite.
const WINDOW_CASES: [(&str, u32, u32); 7] = [
    (
        "1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C)",
        2,
        128,
    ),
    (
        "1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A)",
        48,
        128,
    ),
    ("2 fenêtres (C = 128, W = 64)", 128, 64),
    ("3 fenêtres (C = 192, W = 64)", 192, 64),
    ("5 fenêtres (C = 320, W = 64)", 320, 64),
    ("13 fenêtres (C = 832, W = 64)", 832, 64),
    ("W = 1 (C = 2, 2 fenêtres)", 2, 1),
];

fn name_of(prog: &Prog, kind: Option<usize>) -> String {
    match kind {
        None => "tous".into(),
        Some(t) => {
            let p = Ff1Program::parse(&prog_text(prog), Ff1CodeSet::Decided).ok();
            p.map_or(format!("type {t}"), |p| p.entries()[t].kind.to_string())
        }
    }
}

fn prog_text(prog: &Prog) -> String {
    match prog.name.as_str() {
        "G-A" => G_A.into(),
        "G-C" => G_C.into(),
        "P-C" => P_C.into(),
        other => other
            .split_once('(')
            .map_or(String::new(), |(_, r)| r.trim_end_matches(')').to_string()),
    }
}

/// Pire rapport par récepteur sur les arrivées et les compteurs initiaux ; chunks ouverts au
/// plus ; Q de la variante ; longueur mesurée d'un tour.
struct Worst {
    by_receiver: Vec<(Option<usize>, f64)>,
    open_all: u32,
    open_types: u32,
    quota: u32,
    tour: Option<f64>,
}

impl Worst {
    fn all(&self) -> f64 {
        self.by_receiver
            .iter()
            .find(|(k, _)| k.is_none())
            .unwrap()
            .1
    }

    fn types(&self) -> f64 {
        self.by_receiver
            .iter()
            .filter(|(k, _)| k.is_some())
            .map(|(_, r)| *r)
            .fold(0.0f64, f64::max)
    }
}

fn worst_by_receiver(
    prog: &Prog,
    c: u32,
    w: u32,
    variant: Variant,
    counters: &[u32],
    arrivals: &[f64],
) -> Worst {
    let n = prog.shapes.len();
    let mut worst = Worst {
        by_receiver: (0..n).map(Some).chain([None]).map(|k| (k, 0.0)).collect(),
        open_all: 0,
        open_types: 0,
        quota: 0,
        tour: None,
    };
    for &c0 in counters {
        let model = Model::new(prog, c, w, variant);
        worst.quota = model.quota;
        let run = simulate(prog, model, c0, arrivals);
        worst.tour = run.tour;
        worst.open_all = worst.open_all.max(run.open_all);
        worst.open_types = worst.open_types.max(run.open_types);
        for (kind, ratio) in run.outcomes {
            let slot = worst
                .by_receiver
                .iter_mut()
                .find(|(k, _)| *k == kind)
                .unwrap();
            slot.1 = slot.1.max(ratio.unwrap_or(f64::INFINITY));
        }
    }
    worst
}

/// La prédiction de l'émetteur ([`FastCarousel::criterion_e_prediction`], avertissement de
/// `vorqalux-tx send --program`) est le modèle : mêmes rapports, au milliardième, sur G-A,
/// G-C, P-C (1 à 13 fenêtres) et 16 programmes tirés (1 à 5 fenêtres), W = 1 compris, aux
/// arrivées du produit ;
/// budget d'états atteint : arrêt, rapports minorants marqués incomplets ; session à un type.
#[test]
fn prediction_follows_the_model() {
    let mut progs = vec![
        Prog::parse("G-A", G_A),
        Prog::parse("G-C", G_C),
        Prog::parse("P-C", P_C),
    ];
    progs.extend((0..16).map(drawn_program));
    for (i, prog) in progs.iter().enumerate() {
        // 13 fenêtres pour les programmes du registre (durée du test en profil de débogage).
        let cases: &[(u32, u32)] = if i < 3 {
            &[(48, 128), (48, 16), (80, 16), (208, 16), (2, 1)]
        } else {
            &[(48, 128), (48, 16), (80, 16), (2, 1)]
        };
        for &(c, w) in cases {
            let c0 = 0xFFFF_FF00u32;
            let worst =
                worst_by_receiver(prog, c, w, Variant::Actuel, &[c0], &CRITERION_E_ARRIVALS);
            let config = FastConfig {
                epsilon_ppm: EPS_PPM,
                window: w,
                catchup_permille: 0,
                max_tours: None,
            };
            let fc = FastCarousel::new_mixed(c, K, config, prog.fast_program(), c0).unwrap();
            let p = fc.criterion_e_prediction(c0, u64::MAX);
            for (kind, ratio) in &worst.by_receiver {
                let pred = kind.map_or(p.all_types, |t| p.per_type[t]);
                assert!(pred.complete, "{} {kind:?}", prog.name);
                assert!(
                    (pred.ratio - ratio).abs() < 1e-9,
                    "{} C = {c} W = {w} {kind:?} : prédit {}, modèle {ratio}",
                    prog.name,
                    pred.ratio
                );
            }
            // Budget : arrêt, rapports minorants.
            let short = fc.criterion_e_prediction(c0, 3);
            assert_eq!(short.states_simulated, 3);
            assert!(!short.all_types.complete);
        }
    }
    // Session à un type : un seul récepteur, égal à celui de tous les types.
    let single = FastCarousel::new(vq_sched::FastParams {
        chunk_count: 200,
        k: K,
        m: 6,
        blocks_per_state: 59,
        config: FastConfig::default(),
    })
    .unwrap();
    let p = single.criterion_e_prediction(0, u64::MAX);
    assert_eq!(p.per_type, vec![p.all_types]);
    assert!(p.all_types.complete && p.all_types.ratio <= 1.11, "{p:?}");
}

/// Tableau publié (CALCUL, modèle de comptage, 0 % de pertes) : pour chaque variante, chaque
/// programme (G-A, G-C, P-C) et chaque cas de fenêtres, le pire rapport à la durée idéale de
/// chaque récepteur (chaque type seul, tous les types) sur les arrivées du produit (0, 0,37 et
/// 1,71 tour) et deux compteurs initiaux, et les chunks ouverts au plus d'un récepteur ; puis
/// des programmes tirés (graines 0 à N − 1), 1 à 13 fenêtres de 16 chunks, mêmes arrivées.
///
/// `cargo test --release -p vq-sched --test criterion_e -- --ignored --nocapture`
/// (variable `CRITERE_E_TIRAGES` : nombre de programmes tirés, 200 par défaut).
#[test]
#[ignore]
fn criterion_e_variants_table() {
    let progs = [
        Prog::parse("G-A", G_A),
        Prog::parse("G-C", G_C),
        Prog::parse("P-C", P_C),
    ];
    println!(
        "| Variante | Programme | Fenêtres | Q par visite | Tour / actuel | Ouverts au plus \
         (tous ; un type) | Rapport par récepteur (pire) |"
    );
    println!("|---|---|---|---|---|---|---|");
    for variant in VARIANTS {
        for prog in &progs {
            for (label, c, w) in WINDOW_CASES {
                let worst =
                    worst_by_receiver(prog, c, w, variant, &[11, 123_456], &CRITERION_E_ARRIVALS);
                let base = worst_by_receiver(prog, c, w, Variant::Actuel, &[11], &[0.0]);
                let cells: Vec<String> = worst
                    .by_receiver
                    .iter()
                    .map(|(k, r)| {
                        let mark = if *r > CRITERION_E_LIMIT { " **>**" } else { "" };
                        format!("{} {r:.3}{mark}", name_of(prog, *k))
                    })
                    .collect();
                let tour = match (worst.tour, base.tour) {
                    (Some(a), Some(b)) => format!("{:.3}", a / b),
                    _ => "-".into(),
                };
                println!(
                    "| {variant:?} | {} | {label} | {} | {tour} | {} ; {} | {} |",
                    prog.name,
                    worst.quota,
                    worst.open_all,
                    worst.open_types,
                    cells.join(" ; ")
                );
            }
        }
    }
    let draws: u64 = std::env::var("CRITERE_E_TIRAGES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(200);
    let drawn: Vec<Prog> = (0..draws).map(drawn_program).collect();
    println!();
    println!(
        "| Variante | Fenêtres (W = 16) | Programmes sous 1,15 (tous récepteurs) | Pire type seul | \
         Pire « tous les types » | Pire « tous » / actuel | Ouverts au plus (tous ; un type) |"
    );
    println!("|---|---|---|---|---|---|---|");
    let gs = [1u32, 2, 3, 5, 13];
    // Quatre fils (programmes répartis) : `Worst` de chaque (variante, programme, fenêtres).
    let runs: Vec<Vec<Vec<Worst>>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..4)
            .map(|k| {
                let drawn = &drawn;
                scope.spawn(move || {
                    drawn
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| i % 4 == k)
                        .map(|(i, prog)| {
                            let row: Vec<Vec<Worst>> = VARIANTS
                                .iter()
                                .map(|&variant| {
                                    gs.iter()
                                        .map(|&g| {
                                            worst_by_receiver(
                                                prog,
                                                16 * g,
                                                16,
                                                variant,
                                                &[11],
                                                &CRITERION_E_ARRIVALS,
                                            )
                                        })
                                        .collect()
                                })
                                .collect();
                            (i, row)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let mut all: Vec<(usize, Vec<Vec<Worst>>)> = handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect();
        all.sort_by_key(|(i, _)| *i);
        all.into_iter().map(|(_, r)| r).collect()
    });
    for (vi, variant) in VARIANTS.iter().enumerate() {
        for (gi, &g) in gs.iter().enumerate() {
            let (mut ok, mut worst_type, mut worst_all, mut degr) =
                (0usize, 0.0f64, 0.0f64, 0.0f64);
            let (mut open_all, mut open_types) = (0u32, 0u32);
            for row in &runs {
                let b = &row[0][gi];
                let worst = &row[vi][gi];
                if worst.all() <= CRITERION_E_LIMIT && worst.types() <= CRITERION_E_LIMIT {
                    ok += 1;
                }
                worst_type = worst_type.max(worst.types());
                worst_all = worst_all.max(worst.all());
                degr = degr.max(worst.all() / b.all());
                open_all = open_all.max(worst.open_all);
                open_types = open_types.max(worst.open_types);
            }
            println!(
                "| {variant:?} | {g} | {ok} / {} | {worst_type:.3} | {worst_all:.3} | {degr:.3} \
                 | {open_all} ; {open_types} |",
                drawn.len()
            );
        }
    }
}
