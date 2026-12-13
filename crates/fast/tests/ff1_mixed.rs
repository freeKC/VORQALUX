//! Lot A5 (ADR 0012, révision FF1-H « sessions à types mêlés », § 4 et § 7), TEST en format
//! réduit, côté récepteur : boucle sans canal (caméra identité) ou caméra synthétique dégradée.
//!
//! - session mêlée décodée type par type : aucune nouvelle époque, aucun réamorçage, aucune
//!   rangée étrangère, table `T` complète en une période, chaque état décodé sous SON type ;
//! - image à cheval sur deux types (moitié haute 2 px, moitié basse 12 px) : deux observations
//!   de grilles différentes, toutes deux gardées et décodées (test (1)) ;
//! - table `T` remise à zéro à une nouvelle époque (test (6)) ;
//! - enchaînement de deux sessions à un type : images verrouillées et rangées propres
//!   identiques à avant le lot (test (7), empreinte relevée sur le code d'avant A5) ;
//! - politique de saut : le type robuste n'est jamais sauté, aucun saut ne dépasse 2 s
//!   (test (3)) ;
//! - étalonnage par cellule, commun aux codes d'une cellule ;
//! - pipeline temps réel : mêmes états que le récepteur hors ligne sur une session mêlée.

#[path = "common/ff1sim.rs"]
mod ff1sim;

use std::sync::Arc;

use ff1sim::{capture, check_sent, input, payloads, Camera, MixedTx, Sent};
use vq_fast::ff1::front::TypeDropCause;
use vq_fast::ff1::geometry::SESSION_PERM_BYTES_BOUND;
use vq_fast::ff1::{
    DecodeJob, Ff1Assembly, Ff1DecodeStage, Ff1Format, Ff1Front, Ff1Geometry, Ff1Realtime,
    Ff1Receiver, Ff1ReceiverConfig, Ff1Renderer, FramePlane, RealtimeConfig, RealtimeEvent,
    StateDecoded, Submit, TypeEntry,
};

/// Petit écran des tests (1280 × 800, M = 8).
const SMALL: (u16, u16, u8) = (1280, 800, 8);
/// Écran du registre (3200 × 2000, M = 20) : la cellule de 12 px y a un bloc.
const LARGE: (u16, u16, u8) = (3200, 2000, 20);

fn ts(i: u64) -> Option<i64> {
    Some(i as i64 * 50_000_000)
}

/// Boucle idéale d'une session mêlée : chaque état est montré par une image (caméra identité),
/// le compteur reboucle en cours de route.
fn ideal_mixed(text: &str, start: u32, states: u32) {
    let mut tx = MixedTx::new(text, SMALL, *b"MIXED-OK", 3);
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let (w, h) = tx.size();
    let mut sent = Sent::new();
    let mut out: Vec<StateDecoded> = Vec::new();
    for i in 0..states {
        let c = start.wrapping_add(i);
        let img = tx.render(c, &mut sent);
        let s = rx.push_frame(&input(&img, w, h, u64::from(i), ts(u64::from(i))));
        let f = &s.frame;
        assert!(f.locked, "{text} : image {i} non verrouillée");
        assert_eq!(f.session_change.is_some(), i == 0, "{text} : image {i}");
        assert!(!f.rebootstrap_attempt);
        assert_eq!(f.foreign_rows, 0, "{text} : image {i}");
        assert_eq!(
            (f.untyped_rows, f.contested_rows, f.type_conflicts),
            (0, 0, 0)
        );
        assert!(f.type_drops.is_empty());
        assert_eq!(s.report.mixed_type_observations, 0);
        assert_eq!(s.report.new_epoch, i == 0, "{text} : image {i}");
        assert_eq!(s.observed.len(), 1);
        out.extend(s.states);
    }
    out.extend(rx.flush());
    assert_eq!(rx.epoch(), 1, "{text} : une seule époque");
    assert_eq!(out.len(), states as usize);
    let ok = check_sent(&sent, &out);
    let mut want = 0;
    for st in &out {
        let geo = tx.geo_at(st.report.counter);
        assert_eq!(st.session.format, geo.format, "{text} : état sous son type");
        assert!(st.session.mixed());
        assert_eq!(st.report.decoded, geo.capacity.blocks, "{text}");
        want += geo.capacity.blocks;
    }
    assert_eq!(ok, want);
    // Table `T` apprise des bandeaux : celle du programme.
    let tb = rx.front().type_table();
    assert!(tb.is_complete());
    assert_eq!(tb.period() as u32, tx.program.period());
    for r in 0..tx.program.period() {
        assert_eq!(tb.lookup(r), TypeEntry::Known(tx.program.type_at(r)));
    }
    assert!(rx.front().geometry_cache_bytes() <= SESSION_PERM_BYTES_BOUND);
}

/// Révision FF1-H § 4.1, § 4.2, § 4.3 : session mêlée sans canal, programmes à 2 et 4 types
/// (4 cellules), rebouclage du compteur pendant la deuxième période.
#[test]
fn mixed_session_decodes_every_type_without_new_epoch() {
    ideal_mixed("c2:3x10,c2:0x6", u32::MAX - 20, 48);
    ideal_mixed("c2:3x4,c3:3x3,c4:0x4,c6:0x5", u32::MAX - 20, 48);
}

/// Test (1) du § 7 : image normale à cheval sur deux types (moitié haute c2, moitié basse c12) :
/// deux observations de grilles différentes, toutes deux gardées et décodées.
#[test]
fn frame_straddling_two_types_gives_two_observations_both_decoded() {
    // Disposition : c2:3 aux résidus pairs, c12:0 aux impairs.
    let mut tx = MixedTx::new("c2:3x8,c12:0x8", LARGE, *b"CHEVAL!!", 4);
    let (w, h) = tx.size();
    let x = 1000u32;
    assert_eq!((tx.kind_of(x), tx.kind_of(x + 1)), (0, 1));
    let mut sent = Sent::new();
    let imgs: Vec<Vec<u8>> = (0..4).map(|k| tx.render(x + k, &mut sent)).collect();
    let mut mix = imgs[0].clone();
    mix[w * h / 2..].copy_from_slice(&imgs[1][w * h / 2..]);
    let frames = [&imgs[0], &mix, &imgs[1], &imgs[2], &imgs[3]];
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    rx.keep_observations(true);
    let mut states = Vec::new();
    let mut groups = Vec::new();
    for (i, f) in frames.iter().enumerate() {
        let s = rx.push_frame(&input(f, w, h, i as u64, ts(i as u64)));
        if i == 1 {
            let mut seen: Vec<u64> = s.observed.iter().map(|o| o.0).collect();
            seen.sort_unstable();
            assert_eq!(seen, vec![u64::from(x), u64::from(x) + 1], "image à cheval");
            assert_eq!(s.report.mixed_type_observations, 0);
            assert!(!s.report.new_epoch);
        }
        states.extend(s.states);
        groups.extend(rx.take_observations());
    }
    states.extend(rx.flush());
    groups.extend(rx.take_observations());
    check_sent(&sent, &states);
    for (k, cell) in [(0u32, 2u32), (1, 12)] {
        let pos = u64::from(x + k);
        let g = groups
            .iter()
            .find(|g| g[0].pos == pos)
            .expect("état décodé");
        assert_eq!(g.len(), 2, "état {pos} : image pleine et moitié d'image");
        assert!(g.iter().all(|o| o.grid.cell_px == cell), "état {pos}");
        assert!(g.iter().all(|o| o.kind == tx.program.type_at(x + k).byte()));
        let st = states
            .iter()
            .find(|s| s.report.counter == x + k)
            .expect("état");
        assert_eq!(st.report.decoded, st.report.blocks, "état {pos}");
        assert_eq!(st.report.frames, 2);
    }
    assert_eq!(rx.epoch(), 1);
}

/// Test (6) du § 7 : un émetteur relancé avec un autre programme de même période et la même
/// étiquette (saut de compteur : nouvelle époque) n'hérite d'aucune entrée de `T` : aucun état
/// contesté, tout est décodé dès la première période.
#[test]
fn type_table_is_reset_at_a_new_epoch() {
    let tag = *b"RELANCE!";
    let mut a = MixedTx::new("c2:3x10,c2:0x6", SMALL, tag, 1);
    let mut b = MixedTx::new("c2:0x10,c2:3x6", SMALL, tag, 2);
    let (w, h) = a.size();
    let mut sent = Sent::new();
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let mut states = Vec::new();
    let mut i = 0u64;
    for c in 1000u32..1020 {
        let img = a.render(c, &mut sent);
        states.extend(rx.push_frame(&input(&img, w, h, i, ts(i))).states);
        i += 1;
    }
    let restart = 1000 + (1 << 20);
    for c in restart..restart + 20 {
        // Les charges de B remplacent celles de A au même compteur : compteurs disjoints ici.
        let img = b.render(c, &mut sent);
        let s = rx.push_frame(&input(&img, w, h, i, ts(i)));
        assert_eq!(s.report.new_epoch, c == restart, "état {c}");
        assert_eq!((s.frame.contested_rows, s.frame.untyped_rows), (0, 0));
        assert_eq!(s.frame.type_conflicts, 0, "état {c}");
        states.extend(s.states);
        i += 1;
    }
    states.extend(rx.flush());
    check_sent(&sent, &states);
    assert_eq!(rx.epoch(), 2);
    for c in restart..restart + 20 {
        let st = states
            .iter()
            .find(|s| s.report.counter == c)
            .expect("état de B");
        assert_eq!(st.session.format, b.geo_at(c).format);
        assert_eq!(st.report.decoded, st.report.blocks, "état {c}");
    }
}

/// FNV-1a 64 bits.
struct Fnv(u64);

impl Fnv {
    fn add(&mut self, v: u64) {
        for b in v.to_le_bytes() {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// Enchaînement de deux sessions à un type (code 0, étiquette A, puis code 3, étiquette B),
/// caméra dégradée, obturateur déroulant (chaque état vu par deux images), image à cheval sur
/// le changement de session, récepteur réglé par `cfg`. Rend (empreinte, images verrouillées,
/// échantillons de règle propres).
fn chain_run(cfg: Ff1ReceiverConfig) -> (u64, usize, u64) {
    let f0 = Ff1Format {
        width: 1280,
        height: 800,
        module: 8,
        cell_px: 2,
        code: 0,
    };
    let f3 = Ff1Format { code: 3, ..f0 };
    let ga = Arc::new(Ff1Geometry::new(f0).unwrap());
    let gb = Arc::new(Ff1Geometry::new(f3).unwrap());
    let mut ra = Ff1Renderer::new(Arc::clone(&ga), 0, *b"AVANT-A5").unwrap();
    let mut rb = Ff1Renderer::new(Arc::clone(&gb), 0, *b"APRES-A5").unwrap();
    let cam = Camera::degraded(1280, 800, 0.97, 9);
    let mid = cam.sh as f64 / 2.0;
    let mut imgs: Vec<Vec<u8>> = Vec::new();
    for c in 500u32..512 {
        let pl = payloads(&ga, c, 5);
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        imgs.push(ra.render_state(c, &refs).unwrap().to_vec());
    }
    for c in 9000u32..9012 {
        let pl = payloads(&gb, c, 6);
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        imgs.push(rb.render_state(c, &refs).unwrap().to_vec());
    }
    let mut frames = Vec::new();
    for i in 0..imgs.len() - 1 {
        frames.push(capture(&cam, &ga.layout, &imgs[i], None));
        frames.push(capture(
            &cam,
            &ga.layout,
            &imgs[i],
            Some((&imgs[i + 1], (mid - 20.0, mid + 20.0))),
        ));
    }
    let mut rx = Ff1Receiver::new(cfg);
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    let (mut locked, mut clean) = (0usize, 0u64);
    let eat = |h: &mut Fnv, states: &[vq_fast::ff1::StateDecoded]| {
        for s in states {
            h.add(u64::from(s.report.counter));
            h.add(u64::from(s.report.epoch));
            h.add(s.report.decoded as u64);
            h.add(s.report.reference_agreeing as u64);
            h.add(s.report.iterations);
            h.add(u64::from(s.session.format.code));
        }
    };
    for (k, f) in frames.iter().enumerate() {
        let s = rx.push_frame(&input(
            f,
            cam.sw,
            cam.sh,
            k as u64,
            Some(1_000_000 + k as i64 * 33_333_333),
        ));
        let fr = &s.frame;
        locked += usize::from(fr.locked);
        clean += (fr.clean_row_fraction * f64::from(fr.ruler_rows.max(1))).round() as u64;
        for v in [
            u64::from(fr.locked),
            u64::from(fr.markers),
            u64::from(fr.ruler_rows),
            u64::from(fr.foreign_rows),
            fr.clean_row_fraction.to_bits(),
            u64::from(fr.identified_by_previous),
            fr.session_change.map_or(u64::MAX, |x| u64::from(x.counter)),
            u64::from(s.report.new_epoch),
            s.report.abandoned_states as u64,
            s.report.closed_states as u64,
            s.report.late_observations as u64,
        ] {
            h.add(v);
        }
        for p in &fr.seen {
            h.add(*p);
        }
        for (p, v) in &s.observed {
            h.add(*p);
            h.add(*v);
        }
        eat(&mut h, &s.states);
    }
    let rest = rx.flush();
    eat(&mut h, &rest);
    (h.0, locked, clean)
}

/// Test (7) du § 7 : enchaînement de deux sessions à un type (code 0, étiquette A, puis code 3,
/// étiquette B ; caméra dégradée, obturateur déroulant, image à cheval sur le changement) :
/// images verrouillées, rangées propres, états vus, observations et états décodés identiques à
/// avant le lot A5. Empreinte relevée sur le code d'avant A5 (commit 78fce4a, crates `fast`,
/// `phy`, `wire`, `softfec`, `sim` exportés hors dépôt, même corps de test) : `c9d8ffad87694682`,
/// 46 images verrouillées, 27 745 échantillons de règle propres. Relevée au seuil de pureté du
/// front d'alors (0.95, défaut du récepteur FF1 jusqu'au 2026-12-12), rejouée ici à ce seuil,
/// explicitement. Au défaut actuel (`FF1_RULER_PURITY`, 0.70, REC-H-01) : mêmes images
/// verrouillées, davantage d'échantillons de règle propres (effet attendu d'un seuil plus bas).
#[test]
fn two_single_type_sessions_lock_and_rows_as_before_a5() {
    let mut at_095 = Ff1ReceiverConfig::default();
    at_095.front.purity = 0.95;
    let (h, locked, clean) = chain_run(at_095);
    assert_eq!((locked, clean), (46, 27_745));
    assert_eq!(format!("{h:016x}"), "c9d8ffad87694682");
    let (_, locked, clean) = chain_run(Ff1ReceiverConfig::default());
    assert_eq!((locked, clean), (46, 28_196));
}

/// Brouille la zone de données (pilotes et bourrage compris) : l'état ne décode plus aucun bloc,
/// ses bandeaux et ses règles restent lisibles.
fn scramble_data(img: &mut [u8], geo: &Ff1Geometry, seed: u64) {
    let d = geo.layout.data;
    let w = geo.layout.width as usize;
    let mut x = seed | 1;
    for y in d.y0 as usize..d.y1 as usize {
        for v in &mut img[y * w + d.x0 as usize..y * w + d.x1 as usize] {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *v = if x & 1 == 1 { 255 } else { 0 };
        }
    }
}

/// Test (3) du § 7 : politique de saut activée, type dense illisible dès le début de la capture
/// (récepteur faible, puis incident levé ; un type décodé depuis moins de 30 s n'est jamais
/// sauté) : le type robuste n'est jamais sauté et ne perd aucun état ; aucun saut ne dure plus
/// de 2 s ; le type dense est de nouveau décodé après l'incident.
#[test]
fn skip_policy_never_skips_the_robust_type_nor_more_than_two_seconds() {
    let mut tx = MixedTx::new("c2:3x12,c4:0x4", SMALL, *b"SAUTS-OK", 5);
    let robust = tx.program.most_robust();
    assert_eq!(tx.program.entries()[robust].kind.cell_px, 4);
    let (w, h) = tx.size();
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig {
        skip_policy: true,
        ..Ff1ReceiverConfig::default()
    });
    let mut sent = Sent::new();
    let mut states = Vec::new();
    let mut skipped: Vec<u32> = Vec::new();
    let start = 7000u32;
    let n = 320u32;
    let incident = 0..136u32;
    for i in 0..n {
        let c = start + i;
        let mut img = tx.render(c, &mut sent);
        let dense = tx.kind_of(c) != robust;
        if dense && incident.contains(&i) {
            let geo = Arc::clone(tx.geo_at(c));
            scramble_data(&mut img, &geo, u64::from(c));
        }
        let s = rx.push_frame(&input(&img, w, h, u64::from(i), ts(u64::from(i))));
        for d in &s.frame.type_drops {
            assert_eq!(d.cause, TypeDropCause::Skipped);
            assert_ne!(
                d.kind,
                tx.program.entries()[robust].kind,
                "type robuste sauté"
            );
            skipped.push(d.pos as u32);
        }
        states.extend(s.states);
    }
    states.extend(rx.flush());
    check_sent(&sent, &states);
    // Type robuste : chaque état décodé en entier.
    for i in 0..n {
        let c = start + i;
        if tx.kind_of(c) == robust {
            let st = states
                .iter()
                .find(|s| s.report.counter == c)
                .expect("état robuste");
            assert_eq!(st.report.decoded, st.report.blocks, "état robuste {c}");
        }
    }
    assert!(skipped.len() >= 8, "aucun saut : {skipped:?}");
    // Sauts consécutifs (états denses successifs sautés) : moins de 2 s chacun (20 états/s).
    let dense_states: Vec<u32> = (start..start + n)
        .filter(|&c| tx.kind_of(c) != robust)
        .collect();
    let mut run: Option<(u32, u32)> = None;
    for &c in &dense_states {
        if skipped.contains(&c) {
            run = Some(run.map_or((c, c), |(a, _)| (a, c)));
        } else if let Some((a, b)) = run.take() {
            assert!(
                (b - a) * 50 < 2000,
                "saut de {a} à {b} : {} ms",
                (b - a) * 50
            );
        }
    }
    // Aucun état sauté hors de l'incident, au-delà du dernier saut de 2 s ; le type dense est
    // de nouveau décodé ensuite.
    let after = start + incident.end + 48;
    assert!(skipped.iter().all(|&c| c < after), "{skipped:?}");
    for &c in dense_states.iter().filter(|&&c| c >= after) {
        let st = states
            .iter()
            .find(|s| s.report.counter == c)
            .expect("état dense");
        assert_eq!(st.report.decoded, st.report.blocks, "état dense {c}");
    }
    // Les huit premiers états denses (huit échecs) ne sont pas sautés.
    assert!(skipped.iter().all(|&c| c > dense_states[7]));
}

/// Révision FF1-H § 4.3 : étalonnage et égaliseur à voisinage par cellule, communs aux codes
/// d'une même cellule ; un décodeur par cellule, aucun pour la session elle-même.
#[test]
fn calibration_is_per_cell_and_shared_by_the_codes_of_a_cell() {
    let mut tx = MixedTx::new("c2:0x8,c2:3x4,c4:0x4", SMALL, *b"ETALONNE", 6);
    let (w, h) = tx.size();
    let cfg = Ff1ReceiverConfig::default();
    let mut front = Ff1Front::from_config(&cfg);
    let mut assembly = Ff1Assembly::new(cfg);
    let mut stage = Ff1DecodeStage::from_config(&cfg);
    let mut sent = Sent::new();
    let mut jobs: Vec<DecodeJob> = Vec::new();
    let counters: Vec<u32> = (0..7).collect();
    for (i, &c) in counters.iter().enumerate() {
        let img = tx.render(c, &mut sent);
        let mut out = front.process(&input(&img, w, h, i as u64, ts(i as u64)));
        jobs.extend(assembly.push_frame(&mut out, ts(i as u64)).jobs);
    }
    jobs.extend(assembly.flush());
    let mut decoded = Vec::new();
    for job in &jobs {
        if let Some(p) = stage.prepare(job) {
            decoded.push(p.finish());
        }
    }
    assert_eq!(decoded.len(), counters.len());
    check_sent(&sent, &decoded);
    assert!(decoded.iter().all(|s| s.report.decoded == s.report.blocks));
    assert!(
        stage.decoder().is_none(),
        "session mêlée : décodeurs par cellule"
    );
    let per_cell = |cell: u8| {
        counters
            .iter()
            .filter(|&&c| tx.program.type_at(c).cell_px == cell)
            .count()
    };
    let codes_c2: std::collections::BTreeSet<u8> = counters
        .iter()
        .map(|&c| tx.program.type_at(c))
        .filter(|t| t.cell_px == 2)
        .map(|t| t.code)
        .collect();
    assert_eq!(codes_c2.len(), 2, "les deux codes de 2 px sont vus");
    for cell in [2u8, 4] {
        let d = stage.cell_decoder(cell).expect("décodeur de la cellule");
        assert_eq!(d.calibration_window(), per_cell(cell).min(8), "c{cell}");
        assert_eq!(d.geometry().format.cell_px, cell);
    }
    assert!(stage.cell_decoder(3).is_none());
}

/// Révision FF1-H § 4.7 : le pipeline temps réel rend exactement les états du récepteur hors
/// ligne sur une session mêlée filmée (caméra dégradée, obturateur déroulant : des images à
/// cheval sur deux types de cellules différentes), quel que soit le nombre de fils.
#[test]
fn realtime_pipeline_matches_offline_on_a_mixed_session() {
    let mut tx = MixedTx::new("c2:3x10,c3:3x6", SMALL, *b"RT-MIXTE", 8);
    let cam = Camera::degraded(1280, 800, 1.1, 4);
    let start = u32::MAX - 6;
    let states = 18u32;
    let mut sent = Sent::new();
    let imgs: Vec<Vec<u8>> = (0..=states)
        .map(|i| tx.render(start.wrapping_add(i), &mut sent))
        .collect();
    let layout = tx.geos[0].layout.clone();
    let mid = cam.sh as f64 / 2.0;
    let mut frames = Vec::new();
    for i in 0..states as usize {
        frames.push(capture(&cam, &layout, &imgs[i], None));
        frames.push(capture(
            &cam,
            &layout,
            &imgs[i],
            Some((&imgs[i + 1], (mid - 20.0, mid + 20.0))),
        ));
    }
    let tsk = |k: usize| 1_000_000 + k as i64 * 33_333_333;
    type Key = (u32, u32, u8, usize, u64, Vec<(usize, Vec<u8>)>);
    let key = |s: &StateDecoded| -> Key {
        (
            s.report.counter,
            s.report.epoch,
            s.session.format.cell_px,
            s.report.decoded,
            s.report.iterations,
            s.blocks
                .iter()
                .map(|b| (b.index, b.payload.clone()))
                .collect(),
        )
    };
    let mut cfg = RealtimeConfig {
        input_queue: 256,
        degrade: false,
        ..RealtimeConfig::default()
    };
    // Équivalence stricte : la politique de saut dépend de l'ordre des retours des fils LDPC.
    cfg.receiver.skip_policy = false;
    let mut rx = Ff1Receiver::new(cfg.receiver);
    let mut reference = Vec::new();
    let mut all = Vec::new();
    for (k, f) in frames.iter().enumerate() {
        let s = rx.push_frame(&input(f, cam.sw, cam.sh, k as u64, Some(tsk(k))));
        assert_eq!(s.report.mixed_type_observations, 0);
        reference.extend(s.states.iter().map(key));
        all.extend(s.states);
    }
    let rest = rx.flush();
    reference.extend(rest.iter().map(key));
    all.extend(rest);
    check_sent(&sent, &all);
    assert_eq!(rx.epoch(), 1);
    // Tous les états montrés en entier sont décodés (le dernier n'est vu qu'à moitié).
    for i in 0..states - 1 {
        let c = start.wrapping_add(i);
        let st = all.iter().find(|s| s.report.counter == c).expect("état");
        assert_eq!(st.report.decoded, st.report.blocks, "état {c}");
        assert_eq!(st.session.format, tx.geo_at(c).format);
    }
    for (f, l) in [(2usize, 2usize), (3, 1)] {
        cfg.front_threads = f;
        cfg.ldpc_threads = l;
        let mut rt = Ff1Realtime::start(cfg).unwrap();
        for (k, fr) in frames.iter().enumerate() {
            let r = rt.submit(FramePlane {
                luma: fr,
                width: cam.sw,
                height: cam.sh,
                row_stride: cam.sw,
                index: k as u64,
                ts: Some(tsk(k)),
                dropped_before: 0,
            });
            assert_eq!(r, Submit::Accepted);
        }
        let st = rt.finish();
        let mut got = Vec::new();
        while let Some(e) = rt.try_recv() {
            if let RealtimeEvent::State(e) = e {
                got.push(key(&e.state));
            }
        }
        assert_eq!(got, reference, "F = {f}, L = {l}");
        assert_eq!(st.mixed_type_observations, 0);
        assert_eq!(st.states_undecodable, 0);
        assert!(!st.worker_panicked);
    }
}

/// Test (2) du § 7 : session mêlée de 10 000 états (programme G-A du registre, compteur qui
/// reboucle), une image par état, front et assemblage du récepteur (sans LDPC : le décodage des
/// états est couvert par les autres tests) : une seule époque, aucun réamorçage, aucune rangée
/// étrangère, aucun état sans type ni contesté, chaque état observé une fois sous SON type, table
/// `T` complète dès la première période et jamais contestée. Petit écran (704 × 440, M = 8) pour
/// tenir dans la durée d'un test cargo.
#[test]
fn ten_thousand_state_mixed_session_never_opens_an_epoch() {
    let screen = (704u16, 440u16, 8u8);
    let mut tx = MixedTx::new("c2:3x10,c2:0x6", screen, *b"DIXMILLE", 5);
    let (w, h) = tx.size();
    let cfg = Ff1ReceiverConfig::default();
    let mut front = Ff1Front::from_config(&cfg);
    let mut asm = Ff1Assembly::new(cfg);
    let start = u32::MAX - 4_999;
    let n = 10_000u32;
    let mut sent = Sent::new();
    let (mut jobs, mut epochs, mut observed) = (0usize, 0usize, 0usize);
    for i in 0..n {
        let c = start.wrapping_add(i);
        let img = tx.render(c, &mut sent);
        // Charges gardées pour les seuls premiers états (mémoire du test).
        sent.clear();
        let k = u64::from(i);
        let inp = input(&img, w, h, k, ts(k));
        let mut f = front.process(&inp);
        assert!(f.locked, "image {i} non verrouillée");
        assert_eq!(f.session_change.is_some(), i == 0, "image {i}");
        assert!(f.bootstrap.is_none() || i == 0, "image {i} : réamorçage");
        assert!(!f.rebootstrap_attempt, "image {i}");
        assert_eq!(f.foreign_rows, 0, "image {i}");
        assert_eq!(
            (
                f.untyped_rows,
                f.contested_rows,
                f.type_conflicts,
                f.types_refused
            ),
            (0, 0, 0, 0),
            "image {i}"
        );
        assert!(f.type_drops.is_empty(), "image {i}");
        assert_eq!(f.observations.len(), 1, "image {i}");
        for o in &f.observations {
            assert_eq!(o.pos as u32, c, "image {i}");
        }
        let step = asm.push_frame(&mut f, ts(k));
        assert_eq!(step.report.new_epoch, i == 0, "image {i}");
        assert_eq!(step.report.mixed_type_observations, 0);
        assert_eq!(step.report.abandoned_states, 0);
        epochs += usize::from(step.report.new_epoch);
        observed += step.observed.len();
        for j in &step.jobs {
            if let DecodeJob::Decode { group, geo, .. } = j {
                // Chaque état clos part au décodeur avec la géométrie de SON type.
                let pos = group[0].pos as u32;
                assert_eq!(
                    geo.as_ref().map(|g| g.format),
                    Some(tx.geo_at(pos).format),
                    "état {pos}"
                );
                jobs += 1;
            }
        }
        if i == 15 {
            assert!(
                front.type_table().is_complete(),
                "T complète en une période"
            );
        }
    }
    jobs += asm
        .flush()
        .iter()
        .filter(|j| matches!(j, DecodeJob::Decode { .. }))
        .count();
    assert_eq!(asm.epoch(), 1);
    assert_eq!(epochs, 1);
    assert_eq!(observed, n as usize);
    assert_eq!(jobs, n as usize, "un état clos par état montré");
    let tb = front.type_table();
    assert!(tb.is_complete());
    assert_eq!(tb.conflicts(), 0);
    for r in 0..16 {
        assert_eq!(tb.lookup(r), TypeEntry::Known(tx.program.type_at(r)));
    }
}

/// La géométrie d'un format à un type rendue par le rendu est celle du récepteur (contrôle des
/// aides de test).
#[test]
fn single_type_program_is_plain_ff1() {
    let tx = MixedTx::new("c2:3x16", SMALL, *b"UN-TYPE!", 1);
    assert!(!tx.program.is_mixed());
    assert_eq!(tx.r.flags(), 0);
    let f = Ff1Format {
        width: 1280,
        height: 800,
        module: 8,
        cell_px: 2,
        code: 3,
    };
    assert_eq!(tx.geos[0].format, f);
    let geo = Arc::new(Ff1Geometry::new(f).unwrap());
    let mut plain = Ff1Renderer::new(Arc::clone(&geo), 0, *b"UN-TYPE!").unwrap();
    let mut tx = tx;
    let mut sent = Sent::new();
    let pl = payloads(&geo, 77, 1);
    let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
    let a = plain.render_state(77, &refs).unwrap().to_vec();
    assert_eq!(tx.render(77, &mut sent), a);
}
