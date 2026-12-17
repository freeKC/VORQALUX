//! Évaluation hors ligne des codes (CODES.md) : équivalence « mot nul + signes » sur tous les
//! codes LDPC courts, et non-régression contre le mode codé d'`analyze` sur une SIMULATION.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use vq_lab_core::analyze::{analyze_capture_with, AnalyzeOptions};
use vq_lab_core::campaign::Campaign;
use vq_lab_core::capture::CaptureSet;
use vq_lab_core::codebench::equivalence;
use vq_lab_core::ldpc::{biawgn_sigma_limit, LdpcCode, MinSum};
use vq_lab_core::modulation::ModulationRegistry;
use vq_lab_core::simulate::{channel_preset, simulate, SimOptions};
use vq_lab_core::softcode::{
    build_codes, run_codes, soft_sink, CodesOptions, Interleave, SoftStore,
};

#[test]
fn zero_word_decoding_equals_codeword_decoding_for_every_rate() {
    for (a, b) in [(1, 4), (1, 3), (1, 2), (2, 3), (3, 4), (5, 6)] {
        let c = LdpcCode::standard(2016, a, b).unwrap();
        assert!(!c.has_four_cycles());
        let sigma = biawgn_sigma_limit(f64::from(a) / f64::from(b)) * 0.8;
        let e = equivalence(&c, sigma, 48, 11, &MinSum::default());
        assert_eq!(e.same_noise_mismatches, 0, "{a}/{b} : {e:?}");
    }
}

#[test]
fn coset_estimate_requires_a_scrambling_transmitter() {
    // Contre-exemple de la relecture (CODES.md §2.1, §7) : sur un canal ASYMÉTRIQUE (bruit plus
    // fort sur les « 1 »), la méthode du labo (bits pseudo-aléatoires connus, LLR signés, mot nul)
    // prédit le taux d'erreur de bloc d'un émetteur qui BROUILLE ses mots par une séquence
    // pseudo-aléatoire connue ; elle ne prédit PAS celui d'un émetteur sans brouillage, dont le
    // résultat dépend du message (ici : le mot tout à zéro passe presque toujours).
    use vq_lab_core::ldpc::{DecodeScratch, SplitMix};
    let c = LdpcCode::standard(2016, 1, 2).unwrap();
    let dec = MinSum::default();
    let (s0, s1) = (0.62f64, 1.30f64);
    let llr = |y: f64| -> f32 {
        let l0 = -s0.ln() - (y - 1.0).powi(2) / (2.0 * s0 * s0);
        let l1 = -s1.ln() - (y + 1.0).powi(2) / (2.0 * s1 * s1);
        (l0 - l1) as f32
    };
    let mut rng = SplitMix::new(2026);
    let send = |bit: u8, rng: &mut SplitMix| -> f32 {
        let y = if bit == 0 {
            1.0 + s0 * rng.gaussian()
        } else {
            -1.0 + s1 * rng.gaussian()
        };
        llr(y)
    };
    let mut sc = DecodeScratch::default();
    let blocks = 200;
    let (mut f_method, mut f_coset, mut f_zero) = (0u32, 0u32, 0u32);
    for _ in 0..blocks {
        // (a) Méthode du labo : bits émis t connus (PRBS), LLR ramenés au mot nul.
        let t: Vec<u8> = (0..c.n).map(|_| (rng.next_u64() & 1) as u8).collect();
        let l: Vec<f32> = t
            .iter()
            .map(|&b| {
                let x = send(b, &mut rng);
                if b == 1 {
                    -x
                } else {
                    x
                }
            })
            .collect();
        let o = dec.decode(&c, &l, &mut sc);
        f_method += u32::from(!(o.converged && o.zero));
        // (b) Vrai émetteur en coset : mot de code aléatoire ⊕ brouillage pseudo-aléatoire.
        let info: Vec<u8> = (0..c.k).map(|_| (rng.next_u64() & 1) as u8).collect();
        let w = c.encode(&info);
        let s: Vec<u8> = (0..c.n).map(|_| (rng.next_u64() & 1) as u8).collect();
        let l: Vec<f32> = w
            .iter()
            .zip(&s)
            .map(|(&b, &sb)| {
                let x = send(b ^ sb, &mut rng);
                if sb == 1 {
                    -x
                } else {
                    x
                }
            })
            .collect();
        let o = dec.decode(&c, &l, &mut sc);
        f_coset += u32::from(!(o.converged && sc.hard == w));
        // (c) Émetteur SANS brouillage, message nul (mot de code tout à zéro).
        let l: Vec<f32> = (0..c.n).map(|_| send(0, &mut rng)).collect();
        let o = dec.decode(&c, &l, &mut sc);
        f_zero += u32::from(!(o.converged && o.zero));
    }
    let b = f64::from(blocks);
    let (pm, pc, pz) = (
        f64::from(f_method) / b,
        f64::from(f_coset) / b,
        f64::from(f_zero) / b,
    );
    assert!(pm > 0.6, "méthode {pm}");
    assert!((pm - pc).abs() < 0.15, "méthode {pm} contre coset {pc}");
    assert!(pz < 0.1, "sans brouillage, message nul : {pz}");
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("vqlab-codes-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn rs_hard_matches_analyze_coded_mode_on_simulation() {
    let c = Campaign::from_json(
        r#"{"format":"vqlab-campaign-1","name":"codes","seed":91,
            "display":{"width":960,"height":600,"refresh_hz":60.0},
            "conditions":[
              {"label":"pam4-c3","modulation":"pam","levels":4,"cell_px":3,"hold":4,"duration_s":0.5},
              {"label":"pam4-c3-rs","modulation":"pam","levels":4,"cell_px":3,"hold":4,"duration_s":0.5,
               "coding":{"mode":"coded","rs_n":255,"rs_k":191}}
            ]}"#,
    )
    .unwrap();
    let reg = ModulationRegistry::default();
    let mut p = channel_preset("typical").unwrap();
    p.sensor.width = 1280;
    p.sensor.height = 720;
    p.clock.fps = 30.0;
    let dir = tmp("sim");
    let opts = SimOptions {
        screen: (960, 600),
        refresh_hz: 60.0,
        channel: p,
        frames: 40,
        start_refresh: 0,
    };
    simulate(&c, &reg, &opts, &dir, |_, _| {}).unwrap();
    let mut set = CaptureSet::open(&dir).unwrap();
    let store = Arc::new(Mutex::new(SoftStore::new(None)));
    let rep = analyze_capture_with(
        &mut set,
        &c,
        &reg,
        AnalyzeOptions::default(),
        Some(soft_sink(store.clone())),
        |_, _| {},
    )
    .unwrap();
    let store = std::mem::take(&mut *store.lock().unwrap());
    let codes = build_codes(&[2016], &[(1, 2)], &[191]).unwrap();
    let copts = CodesOptions {
        interleaves: vec![Interleave::None, Interleave::State],
        ..Default::default()
    };
    let r = run_codes(&rep, &store, &codes, &copts, |_| {});
    // Non-régression : même code, mêmes bits, même découpage → les blocs rendus au mot nul par
    // la meilleure observation sont un sous-ensemble des blocs vérifiés par `analyze` (qui
    // accepte n'importe quelle observation) ; même nombre de blocs affichés.
    let cr = &rep.conditions[1];
    let cd = cr.coded.as_ref().unwrap();
    let x = r
        .codes
        .iter()
        .find(|x| {
            x.cond == 1 && x.class == "*" && x.interleave == "aucun" && x.code == "RS(255,191) dur"
        })
        .unwrap();
    assert_eq!(x.blocks_displayed, cd.blocks_displayed);
    assert_eq!(x.blocks_decoded, x.blocks_eval, "pas d'échantillonnage ici");
    assert!(
        x.ok_decoded <= cd.unique_verified,
        "{} > {}",
        x.ok_decoded,
        cd.unique_verified
    );
    assert!(
        x.ok_decoded as f64 >= 0.9 * cd.unique_verified as f64,
        "{} contre {}",
        x.ok_decoded,
        cd.unique_verified
    );
    // Même base de temps : à blocs égaux, utile(codes) = utile_final × k / (k − 4).
    let uf = cr.throughput.utile_final_octet_s.unwrap();
    let expect = uf / cd.unique_verified.max(1) as f64 * x.ok_decoded as f64 * 191.0 / 187.0;
    assert!(
        (x.utile_octet_s - expect).abs() <= 1e-6 * expect.max(1.0),
        "{} contre {expect}",
        x.utile_octet_s
    );
    // La GMI ne peut dépasser l'information (à l'estimation près) et la calibration est
    // faite sur des états disjoints.
    for ce in &r.classes {
        assert_eq!(ce.calib_split, "etats");
        assert!(
            ce.gmi_gauss.gmi_bits <= ce.mi_plugin_bits + 0.02,
            "{} : GMI {} > I {}",
            ce.label,
            ce.gmi_gauss.gmi_bits,
            ce.mi_plugin_bits
        );
        assert!(
            ce.gmi_gauss.gmi_bits > 0.5,
            "{} : {}",
            ce.label,
            ce.gmi_gauss.gmi_bits
        );
    }
    // Le code souple de rendement 1/2 est évalué sur la condition non codée et y décode des
    // blocs (PAM-4 en 3 px sur canal `typical` : BER de quelques pour cent au plus).
    let ld = r
        .codes
        .iter()
        .find(|x| {
            x.cond == 0 && x.class == "*" && x.interleave == "etat" && x.code == "LDPC(2016,1008)"
        })
        .unwrap();
    assert!(ld.blocks_decoded > 0 && ld.utile_octet_s > 0.0, "{ld:?}");
    drop(set);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn binary_mix_coded_classes_and_per_state_rows() {
    // Amendement 4 de MODULATIONS.md §6.1 : `vqlab codes` doit accepter une condition CODÉE
    // `binary_mix` (bits émis = mots RS de chaque plage codée) et l'évaluer PAR CLASSE ; ses
    // résultats par flux (`codes_states.csv`) doivent se resommer exactement en ceux du code.
    let c = Campaign::from_json(
        r#"{"format":"vqlab-campaign-1","name":"codes-mix","seed":92,
            "display":{"width":1920,"height":1080,"refresh_hz":60.0},
            "conditions":[
              {"label":"mix248-rs","modulation":"binary_mix","cell_px":1,"hold":4,"duration_s":0.5,
               "params":{"cells":[2,4,8],"shares":[0.3,0.3,0.4]},
               "coding":{"mode":"coded","rs_n":255,"rs_k":191}}
            ]}"#,
    )
    .unwrap();
    let reg = ModulationRegistry::default();
    let mut p = channel_preset("typical").unwrap();
    p.sensor.width = 2560;
    p.sensor.height = 1440;
    p.clock.fps = 30.0;
    let dir = tmp("mix");
    let opts = SimOptions {
        screen: (1920, 1080),
        refresh_hz: 60.0,
        channel: p,
        frames: 24,
        start_refresh: 0,
    };
    simulate(&c, &reg, &opts, &dir, |_, _| {}).unwrap();
    let mut set = CaptureSet::open(&dir).unwrap();
    let store = Arc::new(Mutex::new(SoftStore::new(None)));
    let rep = analyze_capture_with(
        &mut set,
        &c,
        &reg,
        AnalyzeOptions::default(),
        Some(soft_sink(store.clone())),
        |_, _| {},
    )
    .unwrap();
    let store = std::mem::take(&mut *store.lock().unwrap());
    let codes = build_codes(&[2016], &[(1, 2)], &[191]).unwrap();
    let copts = CodesOptions {
        interleaves: vec![Interleave::None, Interleave::State],
        ..Default::default()
    };
    let r = run_codes(&rep, &store, &codes, &copts, |_| {});
    let cd = rep.conditions[0].coded.as_ref().unwrap();
    // Classes par taille de cellule, données RS connues.
    let names: Vec<&str> = r.classes.iter().map(|x| x.class.as_str()).collect();
    assert_eq!(names, vec!["8px", "4px", "2px", "*"], "{names:?}");
    assert!(r.classes.iter().all(|x| x.data == "rs"));
    // RS(255,191) dur sans entrelacement, classe par classe : les mots commencent au début de
    // chaque plage codée, ce sont donc EXACTEMENT les blocs du mode codé (même nombre affiché ;
    // blocs rendus au mot nul ⊂ blocs vérifiés par `analyze`).
    let rs: Vec<_> = r
        .codes
        .iter()
        .filter(|x| x.class != "*" && x.interleave == "aucun" && x.code == "RS(255,191) dur")
        .collect();
    assert_eq!(rs.len(), 3);
    assert_eq!(
        rs.iter().map(|x| x.blocks_displayed).sum::<u64>(),
        cd.blocks_displayed
    );
    let ok: u64 = rs.iter().map(|x| x.ok_decoded).sum();
    assert!(
        ok <= cd.unique_verified && ok > 0,
        "{ok} / {}",
        cd.unique_verified
    );
    // Résultats par flux : se resomment exactement ; un flux par occurrence observée.
    for x in &r.codes {
        let rows: Vec<_> = r
            .states
            .iter()
            .filter(|s| {
                s.cond == x.cond
                    && s.class == x.class
                    && s.interleave == x.interleave
                    && s.code == x.code
            })
            .collect();
        assert_eq!(
            rows.iter().map(|s| s.blocks).sum::<u64>(),
            x.blocks_displayed,
            "{x:?}"
        );
        assert_eq!(
            rows.iter().map(|s| s.decoded).sum::<u64>(),
            x.blocks_decoded
        );
        assert_eq!(rows.iter().map(|s| s.ok).sum::<u64>(), x.ok_decoded);
        let observed: Vec<_> = rows.iter().filter_map(|s| s.key).collect();
        assert_eq!(observed.len() as u64, store_occurrences(&r, x.cond));
        assert!(observed.iter().all(|&(_, a, b)| a == b));
    }
    drop(set);
    let _ = std::fs::remove_dir_all(&dir);
}

fn store_occurrences(r: &vq_lab_core::softcode::CodesReport, cond: u16) -> u64 {
    r.classes
        .iter()
        .find(|c| c.cond == cond)
        .map_or(0, |c| c.occurrences)
}
