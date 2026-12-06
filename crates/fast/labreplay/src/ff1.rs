//! Volet FF1 de l'outil (lot L3 de l'ADR 0012) :
//!
//! - `render-check` : le rendu FF1 du produit (`vq_fast::ff1::Ff1Renderer`) comparé pixel à
//!   pixel au rendu du LABO (`vq_lab_core::FrameRenderer`) sur les éléments communs (fond,
//!   anneaux et marqueurs, rampes, règles, marges de la zone de données, géométrie de la grille
//!   et positions des pilotes) ; seuls les bandeaux (position et contenu), les niveaux des pilotes
//!   et les cellules de données diffèrent par construction ;
//! - `sim` : canal `vq-sim` (`typical_phone`, capteur 3840 × 2160) filmant une suite d'états
//!   FF1, récepteur FF1 complet, taux de blocs perdus par code (SIMULATION, non calibrée sur le
//!   matériel) ;
//! - [`coset_chain`] : dans `run`, la chaîne de décodage PRODUIT de FF1 (π FF1, `BlockCodec` :
//!   CRC32C, brouillage, lots de 16) sur les états réels d'A-d1, en coset (`FORMAT` des bits
//!   affichés par le labo ; une charge pseudo-aléatoire par bloc).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use vq_fast::assemble::AssembledState;
use vq_fast::calib::pilots::PilotCalibrator;
use vq_fast::ff1::decode::{decode_blocks, deinterleave, l1_pilot_config};
use vq_fast::ff1::{
    scramble_seed, Ff1Format, Ff1Geometry, Ff1Receiver, Ff1ReceiverConfig, Ff1Renderer,
};
use vq_fast::interleave;
use vq_lab_core as lab;
use vq_sim::{FnScreen, LinearImage, Simulator};
use vq_softfec::prng::SplitMix;
use vq_softfec::{BlockCodec, DecodeError, Ff1CodeSet, LdpcCode};

use crate::ff1sim::{input, payloads};
use crate::Res;

/// Campagne de contrôle du rendu : binaire 2 px et 3 px, 5 s chacune (75 états, assez pour 64
/// états consécutifs, soit les 64 codes de Gray des règles).
const CHECK_CAMPAIGN: &str = r#"{"format":"vqlab-campaign-1","name":"ff1-l3-rendu","seed":2026120301,"conditions":[{"label":"bin-c2","modulation":"binary","cell_px":2,"hold":8,"duration_s":5.0},{"label":"bin-c3","modulation":"binary","cell_px":3,"hold":8,"duration_s":5.0}]}"#;

/// Compare le rendu FF1 au rendu du labo (écrans 3200 × 2000 et 1920 × 1080, cellules 2 et 3).
pub fn render_check(out: &Path) -> Res<()> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let c = lab::Campaign::from_json(CHECK_CAMPAIGN).map_err(|e| e.to_string())?;
    let reg = lab::ModulationRegistry::default();
    let mut txt = String::from(
        "# ff1-labreplay render-check : rendu FF1 (vq-fast) contre rendu du labo (vq-lab-core),\n\
         # pixels des éléments communs ; bandeaux (lab : centrés, FF1 : ancrés à 10M) et grille\n\
         # exclus de la comparaison pixel ; grille comparée par sa géométrie et ses pilotes.\n\
         ecran,cellule,etat_labo,compteur_ff1,element,pixels_compares,pixels_differents\n",
    );
    let mut total_diff = 0u64;
    for (w, h) in [(3200u32, 2000u32), (1920, 1080)] {
        let r = lab::FrameRenderer::new(&c, &reg, w, h, 120.0).map_err(|e| e.to_string())?;
        for cond in 0..2u16 {
            let cell = 2 + u32::from(cond);
            let state = 5u32;
            let pos = r.schedule.position(cond, state).ok_or("position")?;
            let labimg = r.render_gray(cond, state).map_err(|e| e.to_string())?;
            let ll = &r.layout;
            let f = Ff1Format {
                width: w as u16,
                height: h as u16,
                module: ll.module as u8,
                cell_px: cell as u8,
                code: 0,
            };
            let geo = Arc::new(Ff1Geometry::new(f).map_err(|e| e.to_string())?);
            // Compteur congru à la position du labo modulo 64 : mêmes règles.
            let counter = 0x4000_0000u32 + (pos % 64) as u32;
            let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, *b"RENDCHK!").map_err(|e| e.to_string())?;
            let pl = payloads(&geo, counter, 1);
            let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
            let img = tx.render_state(counter, &refs).map_err(|e| e.to_string())?.to_vec();
            let fl = &geo.layout;
            // Géométrie : mêmes rectangles que le labo (bandeaux mis à part).
            let same_rects = fl.module == ll.module
                && fl.marker.iter().zip(&ll.marker).all(|(a, b)| (a.x0, a.y0, a.x1, a.y1) == (b.x0, b.y0, b.x1, b.y1))
                && fl.marker_quiet.iter().zip(&ll.marker_quiet).all(|(a, b)| (a.x0, a.y0, a.x1, a.y1) == (b.x0, b.y0, b.x1, b.y1))
                && fl.ramp.iter().zip(&ll.ramp).all(|(a, b)| (a.x0, a.y0, a.x1, a.y1) == (b.x0, b.y0, b.x1, b.y1))
                && fl.ruler.iter().zip(&ll.ruler).all(|(a, b)| (a.x0, a.y0, a.x1, a.y1) == (b.x0, b.y0, b.x1, b.y1))
                && (fl.data.x0, fl.data.y0, fl.data.x1, fl.data.y1) == (ll.data.x0, ll.data.y0, ll.data.x1, ll.data.y1);
            let lg = r.plans[usize::from(cond)].grid;
            let g = geo.grid;
            let same_grid = (g.cols, g.rows, g.x0, g.y0, g.pilot_count(), g.data_cells())
                == (lg.cols, lg.rows, lg.x0, lg.y0, lg.pilot_count(), lg.data_cells());
            writeln!(txt, "{w}x{h},{cell},{state},{counter},rectangles_identiques,{},{}", 1, u8::from(!same_rects)).ok();
            writeln!(txt, "{w}x{h},{cell},{state},{counter},grille_identique,{},{}", 1, u8::from(!same_grid)).ok();
            total_diff += u64::from(!same_rects) + u64::from(!same_grid);
            // Pixels : classe de chaque pixel.
            let inside = |rr: &[(u32, u32, u32, u32)], x: u32, y: u32| {
                rr.iter().any(|&(x0, y0, x1, y1)| x >= x0 && x < x1 && y >= y0 && y < y1)
            };
            let rect = |a: &vq_fast::layout::Rect| (a.x0, a.y0, a.x1, a.y1);
            let headers: Vec<_> = fl.header.iter().map(rect).chain(ll.header.iter().map(|a| (a.x0, a.y0, a.x1, a.y1))).collect();
            let markers: Vec<_> = fl.marker_quiet.iter().map(rect).collect();
            let ramps: Vec<_> = fl.ramp.iter().map(rect).collect();
            let rulers: Vec<_> = fl.ruler.iter().map(rect).collect();
            let grid = [(g.x0, g.y0, g.x0 + g.cols * g.cell_px, g.y0 + g.rows * g.cell_px)];
            let mut counts: BTreeMap<&str, (u64, u64)> = BTreeMap::new();
            let mut pilot_shape = (0u64, 0u64);
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) as usize;
                    let class = if inside(&headers, x, y) {
                        None
                    } else if inside(&markers, x, y) {
                        Some("marqueurs_et_anneaux")
                    } else if inside(&ramps, x, y) {
                        Some("rampes")
                    } else if inside(&rulers, x, y) {
                        Some("regles")
                    } else if inside(&grid, x, y) {
                        // Grille : un pilote occupe une cellule uniforme dans les deux rendus.
                        let (cx, cy) = ((x - g.x0) / g.cell_px, (y - g.y0) / g.cell_px);
                        if g.pilot_at(cx, cy).is_some() {
                            let (px, py) = (g.x0 + cx * g.cell_px, g.y0 + cy * g.cell_px);
                            let j = (py * w + px) as usize;
                            pilot_shape.0 += 1;
                            pilot_shape.1 += u64::from(img[i] != img[j] || labimg[i] != labimg[j]);
                        }
                        None
                    } else {
                        Some("fond_et_marges")
                    };
                    if let Some(cl) = class {
                        let e = counts.entry(cl).or_insert((0, 0));
                        e.0 += 1;
                        e.1 += u64::from(img[i] != labimg[i]);
                    }
                }
            }
            for (cl, (n, d)) in &counts {
                writeln!(txt, "{w}x{h},{cell},{state},{counter},{cl},{n},{d}").ok();
                total_diff += d;
            }
            writeln!(txt, "{w}x{h},{cell},{state},{counter},pilotes_uniformes,{},{}", pilot_shape.0, pilot_shape.1).ok();
            total_diff += pilot_shape.1;
            // Règles sur 64 états consécutifs (les 64 codes de Gray) : seul élément commun qui
            // change d'un état à l'autre.
            let (mut n_r, mut d_r, mut codes) = (0u64, 0u64, std::collections::BTreeSet::new());
            for st in 0..64u32 {
                let pos = r.schedule.position(cond, st).ok_or("position")?;
                let lab_st = r.render_gray(cond, st).map_err(|e| e.to_string())?;
                let cnt = 0x4000_0000u32 + (pos % 64) as u32;
                codes.insert(cnt % 64);
                let ff = tx.render_state(cnt, &refs).map_err(|e| e.to_string())?;
                for rr in &fl.ruler {
                    for y in rr.y0..rr.y1 {
                        for x in rr.x0..rr.x1 {
                            let i = (y * w + x) as usize;
                            n_r += 1;
                            d_r += u64::from(ff[i] != lab_st[i]);
                        }
                    }
                }
            }
            if codes.len() != 64 {
                return Err(format!("{} codes de règle sur 64", codes.len()));
            }
            writeln!(txt, "{w}x{h},{cell},0..63,{},regles_64_etats,{n_r},{d_r}", codes.len()).ok();
            total_diff += d_r;
        }
    }
    writeln!(txt, "# total des différences : {total_diff}").ok();
    std::fs::write(out.join("render_check.csv"), &txt).map_err(|e| e.to_string())?;
    print!("{txt}");
    if total_diff != 0 {
        return Err(format!("{total_diff} différences avec le rendu du labo"));
    }
    Ok(())
}

/// Canal `vq-sim` (SIMULATION) : `--frames N` images par réglage (défaut 60, 2 s).
pub fn sim(args: &[String]) -> Res<()> {
    let get = |k: &str| {
        args.iter()
            .position(|x| x == k)
            .and_then(|p| args.get(p + 1).cloned())
    };
    let out = std::path::PathBuf::from(get("--out").ok_or("--out exigé")?);
    let frames: usize = get("--frames").and_then(|s| s.parse().ok()).unwrap_or(60);
    let preset = get("--channel").unwrap_or_else(|| "typical".into());
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut csv = String::from(
        "channel,sensor,screen,module,cell_px,code,frames,frames_locked,states_decoded,states_shown,blocks_sent,blocks_decoded,blocks_lost_in_decoded_states,bler_decoded_states,wrong_payloads,mean_iterations,epochs,wall_s\n",
    );
    for (cell_px, code) in [(2u8, 0u8), (2, 1), (2, 2), (3, 0)] {
        let t0 = Instant::now();
        let f = Ff1Format {
            cell_px,
            code,
            ..Ff1Format::default_for(3200, 2000)
        };
        let geo = Arc::new(Ff1Geometry::new(f).map_err(|e| e.to_string())?);
        let start = 0x0BAD_F00Du32;
        let tx = Arc::new(Mutex::new(
            Ff1Renderer::new(Arc::clone(&geo), 0, *b"L3-VQSIM").map_err(|e| e.to_string())?,
        ));
        let cache: Arc<Mutex<Option<(u32, Arc<LinearImage>)>>> = Arc::new(Mutex::new(None));
        let (g2, t2, c2) = (Arc::clone(&geo), Arc::clone(&tx), Arc::clone(&cache));
        let (sw, sh) = (3200u32, 2000u32);
        // Tenue 8 à 120 Hz : présentation k → état k / 8.
        let screen = FnScreen::new(sw, sh, move |k: i64, _t: f64| {
            let counter = start.wrapping_add((k.max(0) / 8) as u32);
            let mut guard = c2.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((kk, img)) = guard.as_ref() {
                if *kk == counter {
                    return (**img).clone();
                }
            }
            let pl = payloads(&g2, counter, 0x5133);
            let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
            let mut r = t2.lock().unwrap_or_else(|e| e.into_inner());
            let gray = r
                .render_state(counter, &refs)
                .map(<[u8]>::to_vec)
                .unwrap_or_else(|_| vec![0; (sw * sh) as usize]);
            let data: Vec<f32> = gray.iter().map(|&c| lab::levels::code_to_linear(c)).collect();
            let img = LinearImage::new(sw, sh, data).expect("dimensions");
            *guard = Some((counter, Arc::new(img.clone())));
            img
        });
        let mut params = lab::simulate::channel_preset(&preset).ok_or("canal inconnu")?;
        params.display.refresh_hz = 120.0;
        params.sensor.width = 3840;
        params.sensor.height = 2160;
        params.sensor.exposure_s = 0.008;
        params.clock.fps = 30.0;
        params.validate().map_err(|e| e.to_string())?;
        let mut simu = Simulator::new(params.clone(), screen).map_err(|e| e.to_string())?;
        let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
        let (mut locked, mut decoded_states, mut sent, mut ok, mut wrong, mut lost) = (0, 0, 0, 0, 0, 0);
        let (mut it, mut tried) = (0u64, 0usize);
        let mut seen_states = std::collections::BTreeSet::new();
        let mut tally = |states: Vec<vq_fast::ff1::StateDecoded>| {
            for s in states {
                decoded_states += 1;
                sent += s.report.blocks;
                lost += s.report.lost();
                it += s.report.iterations;
                tried += s.report.blocks - s.report.lost_erased;
                let want = payloads(&geo, s.report.counter, 0x5133);
                for b in &s.blocks {
                    if want.get(b.index) == Some(&b.payload) {
                        ok += 1;
                    } else {
                        wrong += 1;
                    }
                }
            }
        };
        for i in 0..frames {
            let fr = simu.next_frame().map_err(|e| e.to_string())?;
            for &p in &fr.truth.presentations {
                seen_states.insert(p.max(0) / 8);
            }
            let (w, h) = (fr.frame.width as usize, fr.frame.height as usize);
            let mut plane = vec![0u8; w * h];
            for y in 0..h {
                if let Some(row) = fr.frame.row(y as u32) {
                    plane[y * w..(y + 1) * w].copy_from_slice(row);
                }
            }
            let mut inp = input(&plane, w, h, i as u64, Some(fr.frame.timestamp_ns as i64));
            inp.dropped_before = fr.truth.dropped_before;
            let step = rx.push_frame(&inp);
            locked += usize::from(step.frame.locked);
            tally(step.states);
        }
        tally(rx.flush());
        let line = format!(
            "{preset},3840x2160,3200x2000,{},{},{},{frames},{locked},{decoded_states},{},{sent},{ok},{lost},{:.5},{wrong},{:.2},{},{:.1}",
            f.module,
            f.cell_px,
            f.code,
            seen_states.len(),
            lost as f64 / sent.max(1) as f64,
            it as f64 / tried.max(1) as f64,
            rx.epoch(),
            t0.elapsed().as_secs_f64()
        );
        println!("{line}");
        csv.push_str(&line);
        csv.push('\n');
    }
    std::fs::write(out.join("sim.csv"), &csv).map_err(|e| e.to_string())?;
    Ok(())
}

/// Chaîne de décodage PRODUIT de FF1 sur des états réels, en coset : pour chaque code FF1,
/// LLR a-hist64x2-w8 (`calibrate_with_known`, aucun bit de bourrage sur une trame du labo),
/// π FF1, puis, par bloc, une charge pseudo-aléatoire codée par `BlockCodec` (CRC32C, brouillage
/// de graine FF1) dont les bits émis `e` remplacent les bits affichés `t` :
/// `λ' = λ·(1 − 2t)·(1 − 2e)` ; `BlockCodec::decode_batch_into` (lots de 16) doit rendre la
/// charge. Rend les lignes CSV (`cond,label,code,…`).
pub fn coset_chain(
    cond: u16,
    label: &str,
    states: &[AssembledState],
    truth: &BTreeMap<u32, Vec<u8>>,
    tag: u32,
) -> String {
    let mut out = String::new();
    let mut tag8 = [0u8; 8];
    tag8[4..].copy_from_slice(&tag.to_be_bytes());
    // Codes FF1 0 à 2 (lot L3) puis codes EXPÉRIMENTAUX 3 à 6 (lot « hauts rendements »,
    // admis explicitement par cet outil de labo ; lignes ajoutées après).
    let set = Ff1CodeSet::WithExperimental;
    for (id, ..) in set.entries() {
        let Some(code) = LdpcCode::ff1_in(id, set) else {
            continue;
        };
        let Some(codec) = BlockCodec::new(code) else { continue };
        let (n, p) = (codec.coded_bits(), codec.payload_len());
        let Some(mut cal) = PilotCalibrator::new(l1_pilot_config()) else { continue };
        let (mut eval, mut ok, mut wrong, mut nc, mut crc, mut er, mut it) = (0, 0, 0, 0, 0, 0, 0u64);
        let t0 = Instant::now();
        let mut ms_decode = 0.0;
        let mut perm: Vec<u32> = Vec::new();
        for st in states {
            let d = st.soft.len();
            if perm.len() != d {
                perm = interleave::ff1(d);
            }
            let blocks = d / n;
            let (llr, _) = cal.calibrate_with_known(st, &[]);
            let mut stream = Vec::new();
            deinterleave(&llr, &perm, blocks * n, &mut stream);
            let bits = &truth[&st.state];
            let mut rng = SplitMix::new(0xC05E_7000 ^ (u64::from(st.state) << 8) ^ u64::from(id));
            let mut sent = Vec::with_capacity(blocks);
            let mut seeds = Vec::with_capacity(blocks);
            for j in 0..blocks {
                let pl: Vec<u8> = (0..p).map(|_| rng.next_u64() as u8).collect();
                let seed = scramble_seed(&tag8, st.state, j as u16);
                let e = codec.encode(&pl, seed).expect("longueur");
                for b in 0..n {
                    let i = j * n + b;
                    let t = bits[perm[i] as usize];
                    if t != e[b] {
                        stream[i] = stream[i].saturating_neg();
                    }
                }
                sent.push(pl);
                seeds.push(seed);
            }
            let t1 = Instant::now();
            let (payloads, res) = decode_blocks(&codec, &stream, &seeds);
            ms_decode += t1.elapsed().as_secs_f64() * 1e3;
            for (j, r) in res.iter().enumerate() {
                eval += 1;
                match r {
                    Ok(x) => {
                        it += u64::from(x.iterations);
                        if payloads[j * p..(j + 1) * p] == sent[j][..] {
                            ok += 1;
                        } else {
                            wrong += 1;
                        }
                    }
                    Err(DecodeError::NotConverged { iterations }) => {
                        nc += 1;
                        it += u64::from(*iterations);
                    }
                    Err(DecodeError::CrcMismatch { iterations }) => {
                        crc += 1;
                        it += u64::from(*iterations);
                    }
                    Err(_) => er += 1,
                }
            }
        }
        writeln!(
            out,
            "{cond},{label},{id},\"{}\",{},{eval},{ok},{wrong},{nc},{crc},{er},{:.2},{:.1},{:.1}",
            codec.code().name(),
            states.len(),
            it as f64 / (eval - er).max(1) as f64,
            t0.elapsed().as_secs_f64() * 1e3,
            ms_decode
        )
        .ok();
    }
    out
}
