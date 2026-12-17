//! Vérification et banc d'essai SANS fenêtre : la chaîne d'émission complète (thread de
//! préparation → anneau de textures → shader de copie exacte) rend dans une cible hors écran.
//!
//! * `verify` relit chaque image et la compare octet pour octet (tolérance 0) au rendu logiciel
//!   du cœur dans le même ordre de composantes (BGRA pour `Bgra8Unorm`, RGBA pour
//!   `Rgba8Unorm`), sur chaque adaptateur DX12 ;
//! * `bench` mesure le temps de rendu CPU par état, le temps d'écriture dans la texture et la
//!   cadence d'états soutenue de bout en bout (préparation + GPU), sans attente de VSync ; avec
//!   `--pace-hz`, les chargements sont cadencés par une horloge simulée comme en émission.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use vq_lab_core::render::{FrameRenderer, PixelFormat};

use crate::gpu::{open_device, FrameKind, LabGpu, OffscreenTarget, TARGET_FORMATS};
use crate::producer::{frame_kind, PlayItem, PresentClock, Producer, ProducerConfig, ProducerMsg};
use crate::stats::{Histogram, Quantiles};

/// Adaptateurs DX12 (nom, adaptateur), dans l'ordre d'énumération.
pub fn adapters() -> Vec<(String, wgpu::Adapter)> {
    let instance = crate::gpu::dx12_instance();
    pollster::block_on(instance.enumerate_adapters(wgpu::Backends::DX12))
        .into_iter()
        .map(|a| {
            let i = a.get_info();
            (
                format!(
                    "{} ({:04X}:{:04X}, {:?})",
                    i.name, i.vendor, i.device, i.device_type
                ),
                a,
            )
        })
        .collect()
}

/// Résultat de vérification d'une condition.
#[derive(Debug, Clone, Default, Serialize)]
pub struct VerifyCond {
    pub cond: u16,
    pub label: String,
    pub kind: String,
    pub cell_px: u32,
    pub states: u32,
    pub pixels: u64,
    pub mismatches: u64,
    pub first_mismatch: Option<(u32, u32, [u8; 4], [u8; 4])>,
}

/// Vérification sur un adaptateur et un format de cible.
#[derive(Debug, Clone, Default, Serialize)]
pub struct VerifyRun {
    pub adapter: String,
    pub format: String,
    pub screen: (u32, u32),
    pub conditions: Vec<VerifyCond>,
    pub mismatches: u64,
    pub error: Option<String>,
}

fn take_frame(p: &Producer) -> Result<Option<crate::producer::ReadyFrame>, String> {
    match p.next_timeout(Duration::from_secs(120)) {
        Ok(ProducerMsg::Frame(f)) => Ok(Some(f)),
        Ok(ProducerMsg::End) => Ok(None),
        Ok(ProducerMsg::Failed(e)) => Err(e),
        Err(e) => Err(format!("préparation : {e}")),
    }
}

/// Vérifie la chaîne d'émission sur `adapter` pour chaque format de cible : `states` premiers
/// états de chaque condition de `conds`.
pub fn verify(
    adapter: &wgpu::Adapter,
    adapter_name: &str,
    renderer: &Arc<FrameRenderer>,
    conds: &[u16],
    states: u32,
) -> Vec<VerifyRun> {
    let (w, h) = (renderer.layout.width, renderer.layout.height);
    let list: Vec<PlayItem> = conds
        .iter()
        .map(|&cond| PlayItem {
            cond,
            states: renderer.schedule.states[usize::from(cond)].min(states.max(1)),
        })
        .collect();
    let need_gray = conds
        .iter()
        .any(|&c| frame_kind(&renderer.campaign, c) == FrameKind::Gray);
    let need_color = conds
        .iter()
        .any(|&c| frame_kind(&renderer.campaign, c) == FrameKind::Color);
    let mut runs = Vec::new();
    for format in TARGET_FORMATS {
        let mut run = VerifyRun {
            adapter: adapter_name.into(),
            format: format!("{format:?}"),
            screen: (w, h),
            ..Default::default()
        };
        let r = (|| -> Result<(), String> {
            let (device, queue, errors) = open_device(adapter, "vq-lab-tx-verify")?;
            let gpu = LabGpu::new(&device, format, w, h, 3, need_gray, need_color);
            let target = OffscreenTarget::new(&device, format, w, h);
            let producer = Producer::spawn(
                renderer.clone(),
                gpu.ring.clone(),
                queue.clone(),
                ProducerConfig {
                    list: list.clone(),
                    tours: Some(1),
                    jobs: 1,
                    pace: None,
                },
            )
            .map_err(|e| e.to_string())?;
            let pix = match format {
                wgpu::TextureFormat::Bgra8Unorm => PixelFormat::Bgra8,
                _ => PixelFormat::Rgba8,
            };
            let mut expected = vec![0u8; renderer.frame_len(pix)];
            while let Some(f) = take_frame(&producer)? {
                target.draw(&device, &queue, &gpu, f.slot, f.kind, true);
                let got = target.read(&device)?;
                producer.release(f.slot);
                if let Some(e) = errors.take() {
                    return Err(format!("erreur graphique : {e}"));
                }
                renderer
                    .render(f.item.cond, f.item.state, pix, &mut expected)
                    .map_err(|e| e.to_string())?;
                let c = &renderer.campaign.conditions[usize::from(f.item.cond)];
                if run.conditions.last().is_none_or(|v| v.cond != f.item.cond) {
                    run.conditions.push(VerifyCond {
                        cond: f.item.cond,
                        label: c.label.clone(),
                        kind: format!("{:?}", f.kind),
                        cell_px: c.cell_px,
                        ..Default::default()
                    });
                }
                let v = run.conditions.last_mut().expect("condition poussée");
                v.states += 1;
                v.pixels += u64::from(w) * u64::from(h);
                for (i, (g, e)) in got
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(expected.as_chunks::<4>().0)
                    .enumerate()
                {
                    if g != e {
                        v.mismatches += 1;
                        if v.first_mismatch.is_none() {
                            v.first_mismatch = Some((
                                (i % w as usize) as u32,
                                (i / w as usize) as u32,
                                [g[0], g[1], g[2], g[3]],
                                [e[0], e[1], e[2], e[3]],
                            ));
                        }
                    }
                }
            }
            producer.stop();
            Ok(())
        })();
        run.error = r.err();
        run.mismatches = run.conditions.iter().map(|c| c.mismatches).sum();
        runs.push(run);
    }
    runs
}

/// Mesure d'une condition au banc.
#[derive(Debug, Clone, Default, Serialize)]
pub struct BenchCond {
    pub cond: u16,
    pub label: String,
    pub kind: String,
    pub cell_px: u32,
    pub jobs: usize,
    pub states: u64,
    /// Rendu CPU d'un état (ms), en parallèle sur le pool rayon.
    pub render_ms: Quantiles,
    /// `write_texture` d'un état (ms).
    pub upload_ms: Quantiles,
    /// États par seconde soutenus de bout en bout (premier état reçu → dernier dessiné par le
    /// GPU), sans VSync.
    pub sustained_states_per_s: f64,
    /// Cadencement simulé des chargements (Hz), ou `None` (au plus vite).
    pub pace_hz: Option<f64>,
    /// Copie GPU d'UN état chargé (soumission → fin d'exécution, `write_texture` exclu, ms) :
    /// travail que chaque chargement ajoute à la file du GPU qui présente (EMETTEUR.md §7 bis).
    pub gpu_copy_ms: Quantiles,
    /// Copie GPU de `jobs` états chargés d'affilée puis soumis ensemble (comportement d'avant la
    /// correction : un lot entier partait avec la soumission du fil de présentation).
    pub gpu_copy_batch_ms: Quantiles,
}

/// Temps GPU des copies de chargement : `reps` mesures d'un état seul et d'un lot de `batch`
/// états (soumission vide puis attente de la fin, hors `write_texture`).
fn time_gpu_copies(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    ring: &crate::gpu::TextureRing,
    buf: &[u8],
    kind: FrameKind,
    batch: usize,
    reps: usize,
) -> Result<(Quantiles, Quantiles), String> {
    let mut one = Histogram::new();
    let mut lot = Histogram::new();
    for _ in 0..reps {
        for (n, h) in [(1usize, &mut one), (batch.max(1), &mut lot)] {
            for k in 0..n {
                ring.upload(queue, k % ring.slots.len(), kind, buf)?;
            }
            let t = Instant::now();
            queue.submit(std::iter::empty::<wgpu::CommandBuffer>());
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
            h.push(t.elapsed().as_secs_f64() * 1e3);
        }
    }
    Ok((one.quantiles(), lot.quantiles()))
}

/// Horloge de présentations simulée pour le banc : un fil incrémente le [`PresentClock`] à
/// `hz` Hz (cadencement des chargements comme en émission, sans fenêtre). Arrêtée à la chute.
struct SimClock {
    clock: PresentClock,
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl SimClock {
    fn start(hz: f64) -> SimClock {
        let clock = PresentClock::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (c, s) = (clock.clone(), stop.clone());
        let period = Duration::from_secs_f64(1.0 / hz);
        let handle = std::thread::spawn(move || {
            let t0 = Instant::now();
            let mut k = 1u32;
            while !s.load(Ordering::Acquire) {
                let due = t0 + period * k;
                let now = Instant::now();
                if due > now {
                    std::thread::sleep(due - now);
                }
                c.tick();
                k += 1;
            }
        });
        SimClock {
            clock,
            stop,
            handle: Some(handle),
        }
    }
}

impl Drop for SimClock {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// Banc d'une condition : `states` états préparés et dessinés hors écran au plus vite, ou avec
/// les chargements cadencés par une horloge simulée à `pace_hz` (comme en émission).
#[allow(clippy::too_many_arguments)] // paramètres du banc, tous distincts
pub fn bench_condition(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &Arc<FrameRenderer>,
    cond: u16,
    states: u64,
    jobs: usize,
    slots: usize,
    pace_hz: Option<f64>,
) -> Result<BenchCond, String> {
    let sim_clock = pace_hz.map(SimClock::start);
    let (w, h) = (renderer.layout.width, renderer.layout.height);
    let kind = frame_kind(&renderer.campaign, cond);
    let gpu = LabGpu::new(
        device,
        TARGET_FORMATS[0],
        w,
        h,
        slots,
        kind == FrameKind::Gray,
        kind == FrameKind::Color,
    );
    let target = OffscreenTarget::new(device, TARGET_FORMATS[0], w, h);
    let n_states = renderer.schedule.states[usize::from(cond)].max(1);
    let tours = states.div_ceil(u64::from(n_states));
    let producer = Producer::spawn(
        renderer.clone(),
        gpu.ring.clone(),
        queue.clone(),
        ProducerConfig {
            list: vec![PlayItem {
                cond,
                states: n_states,
            }],
            tours: Some(tours),
            jobs,
            pace: sim_clock.as_ref().map(|c| c.clock.clone()),
        },
    )
    .map_err(|e| e.to_string())?;
    let mut render = Histogram::new();
    let mut upload = Histogram::new();
    let mut n = 0u64;
    let mut t0: Option<Instant> = None;
    while n < states {
        let Some(f) = take_frame(&producer)? else {
            break;
        };
        t0.get_or_insert_with(Instant::now);
        render.push(f.render_ms);
        upload.push(f.upload_ms);
        target.draw(device, queue, &gpu, f.slot, f.kind, false);
        producer.release(f.slot);
        let _ = device.poll(wgpu::PollType::Poll);
        n += 1;
    }
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    let elapsed = t0.map_or(0.0, |t| t.elapsed().as_secs_f64());
    producer.stop();
    let fmt = match kind {
        FrameKind::Gray => PixelFormat::Gray8,
        FrameKind::Color => PixelFormat::Rgba8,
    };
    let mut buf = vec![0u8; renderer.frame_len(fmt)];
    renderer
        .render(cond, 0, fmt, &mut buf)
        .map_err(|e| e.to_string())?;
    let (gpu_copy_ms, gpu_copy_batch_ms) =
        time_gpu_copies(device, queue, &gpu.ring, &buf, kind, jobs, 12)?;
    let c = &renderer.campaign.conditions[usize::from(cond)];
    Ok(BenchCond {
        cond,
        label: c.label.clone(),
        kind: format!("{kind:?}"),
        cell_px: c.cell_px,
        jobs,
        states: n,
        render_ms: render.quantiles(),
        upload_ms: upload.quantiles(),
        sustained_states_per_s: if elapsed > 0.0 && n > 1 {
            (n - 1) as f64 / elapsed
        } else {
            0.0
        },
        gpu_copy_ms,
        gpu_copy_batch_ms,
        pace_hz,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use vq_lab_core::{Campaign, ModulationRegistry};

    /// Campagne couvrant gris et couleur, cellules de 1 px, étalonnages, mode codé.
    fn campaign() -> Campaign {
        Campaign::from_json(
            r#"{"format":"vqlab-campaign-1","name":"verif","seed":77,"conditions":[
              {"label":"bin-c1","modulation":"binary","cell_px":1,"hold":1,"duration_s":0.05},
              {"label":"pam16-c1","modulation":"pam","levels":16,"cell_px":1,"hold":1,"duration_s":0.05},
              {"label":"pam4-rgb-c1","modulation":"pam","levels":4,"channels":"rgb","cell_px":1,"hold":1,"duration_s":0.05},
              {"label":"pam8-g-c3","modulation":"pam","levels":8,"channels":"g","cell_px":3,"hold":2,"duration_s":0.05},
              {"label":"bin-c2-rs","modulation":"binary","cell_px":2,"hold":1,"duration_s":0.05,
               "coding":{"mode":"coded","rs_n":255,"rs_k":223}},
              {"label":"aplats","modulation":"flat","levels":17,"level_space":"linear","cell_px":16,"hold":1,"duration_s":0.05},
              {"label":"mire","modulation":"spatial_freq","cell_px":1,"hold":1,"duration_s":0.05}
            ]}"#,
        )
        .unwrap()
    }

    /// Le rendu GPU hors écran de la chaîne d'émission est identique, octet pour octet, au
    /// rendu logiciel du cœur, pour les deux formats de cible, en 3200 × 2000 et 1920 × 1080.
    #[test]
    fn offscreen_chain_matches_core_exactly() {
        let ads = adapters();
        let Some((name, adapter)) = ads.first() else {
            eprintln!("aucun adaptateur DX12 : test ignoré");
            return;
        };
        eprintln!("adaptateur : {name}");
        let c = campaign();
        for (w, h) in [(3200u32, 2000u32), (1920, 1080)] {
            let r = Arc::new(
                FrameRenderer::new(&c, &ModulationRegistry::default(), w, h, 120.0).unwrap(),
            );
            let conds: Vec<u16> = (0..c.conditions.len() as u16).collect();
            let runs = verify(adapter, name, &r, &conds, 2);
            assert_eq!(runs.len(), 2);
            for run in runs {
                assert!(
                    run.error.is_none(),
                    "{w}x{h} {}: {:?}",
                    run.format,
                    run.error
                );
                assert_eq!(run.conditions.len(), c.conditions.len());
                assert!(run.conditions.iter().all(|v| v.states == 2));
                assert_eq!(
                    run.mismatches, 0,
                    "{w}x{h} {} {:?}",
                    run.format, run.conditions
                );
            }
        }
    }

    /// Relecture « chemin cadencé jamais exécuté » : le VRAI producteur, chargements cadencés par
    /// une horloge simulée à 240 Hz, livre tous les états demandés, au plus 1 chargement par
    /// période en tenue 2 et au plus 2 en tenue 1 (règle d'`UploadPacer`), sans se bloquer.
    #[test]
    fn paced_producer_delivers_every_state_at_the_paced_rate() {
        let ads = adapters();
        let Some((name, adapter)) = ads.first() else {
            eprintln!("aucun adaptateur DX12 : test ignoré");
            return;
        };
        eprintln!("adaptateur : {name}");
        let (device, queue, _errors) = open_device(adapter, "vq-lab-tx-test-pace").unwrap();
        let c = campaign();
        let r = Arc::new(
            FrameRenderer::new(&c, &ModulationRegistry::default(), 960, 600, 120.0).unwrap(),
        );
        let hz = 240.0;
        // (condition, tenue) : bin-c1 tenue 1 → ≤ 2 chargements par période ; pam8-g-c3 tenue 2 → ≤ 1.
        for (cond, per_period) in [(0u16, 2.0), (3u16, 1.0)] {
            let b = bench_condition(&device, &queue, &r, cond, 96, 4, 10, Some(hz)).unwrap();
            assert_eq!(b.states, 96, "{}", b.label);
            assert_eq!(b.pace_hz, Some(hz));
            let cap = hz * per_period;
            assert!(
                b.sustained_states_per_s <= 1.15 * cap,
                "{} : {} états/s pour un plafond de {cap}",
                b.label,
                b.sustained_states_per_s
            );
            assert!(
                b.sustained_states_per_s >= 0.4 * cap.min(hz),
                "{} : {} états/s, producteur cadencé bloqué ?",
                b.label,
                b.sustained_states_per_s
            );
        }
    }
}
