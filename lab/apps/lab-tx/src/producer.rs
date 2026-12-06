//! Préparation des états en avance, sur un thread dédié.
//!
//! La liste de lecture (conditions et nombre d'états de chacune, parcourues dans l'ordre puis
//! en boucle) définit une suite d'états numérotés `seq = 0, 1, 2…` sans trou. Le thread de
//! préparation rend chaque état sur le CPU par le cœur du labo (`FrameRenderer::render_with`,
//! parallélisé par rayon, éventuellement plusieurs états à la fois : `jobs`), l'écrit dans une
//! tranche libre de l'anneau de textures, puis l'annonce au thread de présentation, DANS
//! L'ORDRE. Le thread de présentation rend la tranche quand il passe à l'état suivant.
//!
//! Le nombre de tranches borne l'avance : jamais plus de `tranches − 1` états prêts.
//!
//! Chargement des textures (diagnostic de la séance 1, EMETTEUR.md §7 bis, HYPOTHÈSE la mieux
//! étayée, à confirmer en plein écran) : `write_texture` ne fait qu'une copie dans une zone de
//! transfert ; la copie GPU part avec la soumission SUIVANTE de la file. Sans soumission propre,
//! les `jobs` états d'un lot (rendus ensemble, chargés d'affilée) partaient dans la soumission du
//! fil de présentation, qui manquait alors la VSync : 93 % des présentations en retard de A-d1
//! suivaient de moins de 3 rafraîchissements la fin d'un lot, au rythme d'un lot tous les 4
//! états. Désormais chaque chargement est soumis aussitôt, et en émission
//! (`ProducerConfig::pace`) au plus UN chargement suit chaque présentation (deux pour une tenue
//! de 1), juste après elle : la copie dispose de toute la période. Coût du cadencement : un lot
//! se charge en `jobs − 1` périodes de plus avant le rendu du lot suivant ; mesuré hors écran
//! (`lab-tx bench --pace-hz 120`), le débit reste plafonné par le cadencement lui-même
//! (≈ 120 états/s) dès que le rendu d'un lot tient dans une période.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rayon::prelude::*;
use vq_lab_core::render::{FrameRenderer, PixelFormat, RenderScratch};
use vq_lab_core::{Campaign, Channels};

use crate::gpu::{FrameKind, TextureRing};
use crate::win32;

/// Élément de la liste de lecture : une condition et le nombre de ses états à afficher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct PlayItem {
    pub cond: u16,
    pub states: u32,
}

/// Nature de l'image d'une condition : gris exact (R = V = B) si `luma`, sinon couleur.
pub fn frame_kind(campaign: &Campaign, cond: u16) -> FrameKind {
    match campaign.conditions[usize::from(cond)].channels {
        Channels::Luma => FrameKind::Gray,
        _ => FrameKind::Color,
    }
}

/// Condition désignée par son étiquette exacte, ou à défaut par son indice.
pub fn resolve_condition(campaign: &Campaign, s: &str) -> Result<u16, String> {
    if let Some(i) = campaign.conditions.iter().position(|c| c.label == s) {
        return Ok(i as u16);
    }
    match s.parse::<usize>() {
        Ok(i) if i < campaign.conditions.len() => Ok(i as u16),
        _ => Err(format!(
            "condition « {s} » inconnue (étiquette exacte ou indice 0..{})",
            campaign.conditions.len()
        )),
    }
}

/// Liste de lecture des conditions `from..=to` (défaut : toute la campagne), états complets.
pub fn play_list(
    renderer: &FrameRenderer,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<Vec<PlayItem>, String> {
    let c = &renderer.campaign;
    let first = from
        .map(|s| resolve_condition(c, s))
        .transpose()?
        .unwrap_or(0);
    let last = to
        .map(|s| resolve_condition(c, s))
        .transpose()?
        .unwrap_or(c.conditions.len() as u16 - 1);
    if first > last {
        return Err(format!(
            "--from ({first}) après --to ({last}) : la liste de lecture serait vide"
        ));
    }
    Ok((first..=last)
        .map(|cond| PlayItem {
            cond,
            states: renderer.schedule.states[usize::from(cond)],
        })
        .collect())
}

/// Suite des états de la liste de lecture, bouclée, bornée à `tours` tours si demandé.
#[derive(Debug, Clone)]
pub struct Sequence {
    list: Vec<PlayItem>,
    tours: Option<u64>,
    i: usize,
    state: u32,
    tour: u64,
    seq: u64,
}

/// Un état de la suite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeqItem {
    pub seq: u64,
    pub tour: u64,
    pub cond: u16,
    pub state: u32,
}

impl Sequence {
    pub fn new(list: Vec<PlayItem>, tours: Option<u64>) -> Sequence {
        Sequence {
            list,
            tours,
            i: 0,
            state: 0,
            tour: 0,
            seq: 0,
        }
    }
}

impl Iterator for Sequence {
    type Item = SeqItem;

    fn next(&mut self) -> Option<SeqItem> {
        if self.list.is_empty() || self.tours.is_some_and(|t| self.tour >= t) {
            return None;
        }
        let item = self.list[self.i];
        let out = SeqItem {
            seq: self.seq,
            tour: self.tour,
            cond: item.cond,
            state: self.state,
        };
        self.seq += 1;
        self.state += 1;
        if self.state >= item.states.max(1) {
            self.state = 0;
            self.i += 1;
            if self.i == self.list.len() {
                self.i = 0;
                self.tour += 1;
            }
        }
        Some(out)
    }
}

/// État prêt dans une tranche de l'anneau.
#[derive(Debug, Clone, Copy)]
pub struct ReadyFrame {
    pub item: SeqItem,
    pub hold: u32,
    pub slot: usize,
    pub kind: FrameKind,
    /// Temps de rendu CPU (ms).
    pub render_ms: f64,
    /// Temps de `write_texture` (copie vers la zone de transfert, ms).
    pub upload_ms: f64,
    /// QPC à la fin de la préparation.
    pub qpc_ready: i64,
}

/// Message du thread de préparation.
#[derive(Debug)]
pub enum ProducerMsg {
    Frame(ReadyFrame),
    /// Tous les tours demandés ont été préparés.
    End,
    Failed(String),
}

/// Paramètres de préparation.
#[derive(Debug, Clone)]
pub struct ProducerConfig {
    pub list: Vec<PlayItem>,
    pub tours: Option<u64>,
    /// États rendus simultanément (≥ 1).
    pub jobs: usize,
    /// Émission : compteur des présentations, qui cadence les chargements de textures
    /// ([`UploadPacer`]). `None` (bancs hors écran) : chargements au plus vite.
    pub pace: Option<PresentClock>,
}

/// Compteur des présentations, partagé entre le fil de présentation (qui l'incrémente après
/// chaque `present`) et le fil de préparation (qui attend une présentation avant de charger).
#[derive(Clone, Default)]
pub struct PresentClock(Arc<(Mutex<u64>, Condvar)>);

impl std::fmt::Debug for PresentClock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PresentClock({})", self.count())
    }
}

impl PresentClock {
    /// Une présentation de plus (fil de présentation, juste après `present`).
    pub fn tick(&self) {
        let (m, c) = &*self.0;
        if let Ok(mut n) = m.lock() {
            *n += 1;
        }
        c.notify_all();
    }

    /// Présentations faites.
    pub fn count(&self) -> u64 {
        self.0 .0.lock().map_or(0, |n| *n)
    }

    /// Attend une présentation de rang > `seen`, au plus `timeout` ; rend le compteur.
    pub fn wait_after(&self, seen: u64, timeout: Duration) -> u64 {
        let (m, c) = &*self.0;
        let Ok(g) = m.lock() else { return seen };
        match c.wait_timeout_while(g, timeout, |n| *n <= seen) {
            Ok((g, _)) => *g,
            Err(_) => seen,
        }
    }
}

/// Règle de cadence des chargements de textures en émission : au plus `limit(tenue)`
/// chargements après chaque présentation (1, ou 2 pour une tenue de 1 rafraîchissement afin que
/// le chargement reste plus rapide que l'affichage). Avant la première présentation (amorçage de
/// l'anneau), aucune limite.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct UploadPacer {
    /// Compteur de présentations vu au dernier chargement.
    pub seen: u64,
    /// Chargements faits depuis cette présentation.
    pub since: u32,
}

impl UploadPacer {
    /// Chargements permis par présentation pour un état de tenue `hold`.
    pub fn limit(hold: u32) -> u32 {
        if hold <= 1 {
            2
        } else {
            1
        }
    }

    /// Faut-il attendre la présentation suivante avant de charger un état de tenue `hold`, le
    /// compteur de présentations valant `presents` ?
    pub fn must_wait(&mut self, presents: u64, hold: u32) -> bool {
        if presents == 0 {
            return false;
        }
        if presents > self.seen {
            self.seen = presents;
            self.since = 0;
        }
        self.since >= Self::limit(hold)
    }

    /// Un chargement vient d'être soumis.
    pub fn uploaded(&mut self) {
        self.since += 1;
    }
}

/// Attente maximale d'une présentation avant de charger quand même (fenêtre masquée, arrêt) :
/// le chargement n'est jamais bloqué plus longtemps.
const PACE_TIMEOUT: Duration = Duration::from_millis(50);

/// Thread de préparation.
pub struct Producer {
    handle: Option<JoinHandle<()>>,
    rx: Receiver<ProducerMsg>,
    free_tx: Sender<usize>,
    stop: Arc<AtomicBool>,
    ready: Arc<AtomicUsize>,
}

impl Producer {
    /// Démarre la préparation. Toutes les tranches de `ring` sont libres au départ.
    pub fn spawn(
        renderer: Arc<FrameRenderer>,
        ring: Arc<TextureRing>,
        queue: wgpu::Queue,
        cfg: ProducerConfig,
    ) -> std::io::Result<Producer> {
        let nslots = ring.slots.len();
        let (tx, rx) = mpsc::sync_channel::<ProducerMsg>(nslots + 1);
        let (free_tx, free_rx) = mpsc::channel::<usize>();
        for s in 0..nslots {
            let _ = free_tx.send(s);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let ready = Arc::new(AtomicUsize::new(0));
        let (stop2, ready2) = (stop.clone(), ready.clone());
        let handle = std::thread::Builder::new()
            .name("vq-lab-tx-prepare".into())
            .spawn(move || {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    produce(
                        &renderer, &ring, &queue, cfg, &free_rx, &tx, &stop2, &ready2,
                    )
                }));
                let msg = match r {
                    Ok(Ok(())) => return,
                    Ok(Err(e)) => e,
                    Err(p) => format!("préparation interrompue : {}", panic_message(&p)),
                };
                let _ = tx.send(ProducerMsg::Failed(msg));
            })?;
        Ok(Producer {
            handle: Some(handle),
            rx,
            free_tx,
            stop,
            ready,
        })
    }

    /// Message suivant sans bloquer.
    pub fn try_next(&self) -> Result<ProducerMsg, TryRecvError> {
        let m = self.rx.try_recv()?;
        if matches!(m, ProducerMsg::Frame(_)) {
            self.ready.fetch_sub(1, Ordering::AcqRel);
        }
        Ok(m)
    }

    /// Message suivant, attente bornée.
    pub fn next_timeout(&self, t: Duration) -> Result<ProducerMsg, RecvTimeoutError> {
        let m = self.rx.recv_timeout(t)?;
        if matches!(m, ProducerMsg::Frame(_)) {
            self.ready.fetch_sub(1, Ordering::AcqRel);
        }
        Ok(m)
    }

    /// États prêts d'avance.
    pub fn ready(&self) -> usize {
        self.ready.load(Ordering::Acquire)
    }

    /// Rend une tranche (elle ne sera plus dessinée).
    pub fn release(&self, slot: usize) {
        let _ = self.free_tx.send(slot);
    }

    /// Arrête le thread et attend sa fin.
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Release);
        // Débloque un envoi en attente.
        while self.rx.try_recv().is_ok() {}
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for Producer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        while self.rx.try_recv().is_ok() {}
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

pub fn panic_message(p: &Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|m| (*m).to_string()))
        .unwrap_or_else(|| "cause inconnue".into())
}

struct Job {
    item: SeqItem,
    slot: usize,
    kind: FrameKind,
    buf: Vec<u8>,
    scratch: RenderScratch,
    render_ms: f64,
    error: Option<String>,
}

#[allow(clippy::too_many_arguments)] // ressources distinctes du thread de préparation
fn produce(
    renderer: &FrameRenderer,
    ring: &TextureRing,
    queue: &wgpu::Queue,
    cfg: ProducerConfig,
    free_rx: &Receiver<usize>,
    tx: &SyncSender<ProducerMsg>,
    stop: &AtomicBool,
    ready: &AtomicUsize,
) -> Result<(), String> {
    if (ring.width, ring.height) != (renderer.layout.width, renderer.layout.height) {
        return Err(format!(
            "anneau {}×{} différent du rendu {}×{}",
            ring.width, ring.height, renderer.layout.width, renderer.layout.height
        ));
    }
    let jobs_n = cfg.jobs.clamp(1, ring.slots.len().saturating_sub(1).max(1));
    let pace = cfg.pace;
    let mut pacer = UploadPacer::default();
    let mut seq = Sequence::new(cfg.list, cfg.tours);
    let mut pool: Vec<(Vec<u8>, RenderScratch)> = (0..jobs_n)
        .map(|_| (Vec::new(), RenderScratch::default()))
        .collect();
    loop {
        // Lot d'états consécutifs, chacun dans une tranche libre.
        let mut batch: Vec<Job> = Vec::with_capacity(jobs_n);
        while batch.len() < jobs_n {
            let Some(item) = seq.next() else { break };
            let slot = loop {
                if stop.load(Ordering::Acquire) {
                    return Ok(());
                }
                match free_rx.recv_timeout(Duration::from_millis(20)) {
                    Ok(s) => break s,
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => return Ok(()),
                }
            };
            let (buf, scratch) = pool.pop().unwrap_or_default();
            batch.push(Job {
                item,
                slot,
                kind: frame_kind(&renderer.campaign, item.cond),
                buf,
                scratch,
                render_ms: 0.0,
                error: None,
            });
        }
        if batch.is_empty() {
            let _ = tx.send(ProducerMsg::End);
            return Ok(());
        }
        batch.par_iter_mut().for_each(|j| {
            let t = Instant::now();
            let fmt = match j.kind {
                FrameKind::Gray => PixelFormat::Gray8,
                FrameKind::Color => PixelFormat::Rgba8,
            };
            j.buf.resize(renderer.frame_len(fmt), 0);
            if let Err(e) =
                renderer.render_with(j.item.cond, j.item.state, fmt, &mut j.buf, &mut j.scratch)
            {
                j.error = Some(format!(
                    "rendu de (condition {}, état {}) : {e}",
                    j.item.cond, j.item.state
                ));
            }
            j.render_ms = t.elapsed().as_secs_f64() * 1e3;
        });
        for j in batch {
            if let Some(e) = j.error {
                return Err(e);
            }
            if stop.load(Ordering::Acquire) {
                return Ok(());
            }
            let hold = renderer.campaign.conditions[usize::from(j.item.cond)].hold;
            if let Some(clock) = &pace {
                let deadline = Instant::now() + PACE_TIMEOUT;
                while pacer.must_wait(clock.count(), hold)
                    && Instant::now() < deadline
                    && !stop.load(Ordering::Acquire)
                {
                    clock.wait_after(pacer.seen, Duration::from_millis(5));
                }
            }
            let t = Instant::now();
            ring.upload(queue, j.slot, j.kind, &j.buf)?;
            // Soumission propre : la copie GPU part maintenant, pas avec le dessin du fil de
            // présentation (qui manquait alors la VSync, EMETTEUR.md §7 bis).
            queue.submit(std::iter::empty::<wgpu::CommandBuffer>());
            pacer.uploaded();
            let upload_ms = t.elapsed().as_secs_f64() * 1e3;
            let msg = ProducerMsg::Frame(ReadyFrame {
                item: j.item,
                hold,
                slot: j.slot,
                kind: j.kind,
                render_ms: j.render_ms,
                upload_ms,
                qpc_ready: win32::qpc_now(),
            });
            ready.fetch_add(1, Ordering::AcqRel);
            if tx.send(msg).is_err() {
                return Ok(());
            }
            pool.push((j.buf, j.scratch));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vq_lab_core::ModulationRegistry;

    fn campaign() -> Campaign {
        Campaign::from_json(
            r#"{"format":"vqlab-campaign-1","name":"t","seed":3,"conditions":[
              {"label":"a","modulation":"binary","cell_px":2,"hold":2,"duration_s":0.05},
              {"label":"b","modulation":"pam","levels":4,"cell_px":3,"hold":3,"duration_s":0.1,
               "channels":"rgb"},
              {"label":"c","modulation":"flat","cell_px":4,"hold":1,"duration_s":0.02}
            ]}"#,
        )
        .unwrap()
    }

    #[test]
    fn sequence_has_no_gap_and_loops() {
        let list = vec![
            PlayItem { cond: 1, states: 2 },
            PlayItem { cond: 2, states: 3 },
        ];
        let v: Vec<SeqItem> = Sequence::new(list, Some(2)).collect();
        assert_eq!(v.len(), 10);
        for (i, s) in v.iter().enumerate() {
            assert_eq!(s.seq, i as u64);
        }
        let pairs: Vec<(u16, u32, u64)> = v.iter().map(|s| (s.cond, s.state, s.tour)).collect();
        assert_eq!(
            &pairs[..6],
            &[
                (1, 0, 0),
                (1, 1, 0),
                (2, 0, 0),
                (2, 1, 0),
                (2, 2, 0),
                (1, 0, 1)
            ]
        );
        assert_eq!(pairs[9], (2, 2, 1));
        // Sans borne : la suite continue.
        let mut inf = Sequence::new(vec![PlayItem { cond: 0, states: 1 }], None);
        assert_eq!(inf.nth(1000).unwrap().tour, 1000);
    }

    /// Diagnostic de la séance 1 : les 4 états d'un lot étaient chargés d'affilée et leurs copies
    /// GPU partaient avec la présentation suivante. Règle : rien ne limite l'amorçage, puis au
    /// plus un chargement par présentation (deux pour une tenue de 1).
    #[test]
    fn uploads_are_paced_one_per_present() {
        let mut p = UploadPacer::default();
        // Amorçage : anneau rempli avant la première présentation, sans limite.
        for _ in 0..9 {
            assert!(!p.must_wait(0, 8));
            p.uploaded();
        }
        // Présentation 1 : un chargement, puis attente de la présentation 2.
        assert!(!p.must_wait(1, 8));
        p.uploaded();
        assert!(p.must_wait(1, 8));
        assert!(p.must_wait(1, 6));
        assert!(!p.must_wait(2, 8));
        p.uploaded();
        // Plusieurs présentations écoulées : un seul chargement quand même (pas de rattrapage
        // en rafale).
        assert!(!p.must_wait(7, 8));
        p.uploaded();
        assert!(p.must_wait(7, 8));
        // Tenue 1 (120 états/s à 120 Hz) : deux chargements par présentation.
        assert!(!p.must_wait(8, 1));
        p.uploaded();
        assert!(!p.must_wait(8, 1));
        p.uploaded();
        assert!(p.must_wait(8, 1));
        assert_eq!(UploadPacer::limit(2), 1);
    }

    #[test]
    fn present_clock_wakes_the_waiter() {
        let c = PresentClock::default();
        assert_eq!(c.count(), 0);
        // Rien de neuf : l'attente rend le compteur inchangé à l'échéance.
        assert_eq!(c.wait_after(0, Duration::from_millis(1)), 0);
        let c2 = c.clone();
        let h = std::thread::spawn(move || c2.wait_after(0, Duration::from_secs(5)));
        std::thread::sleep(Duration::from_millis(20));
        c.tick();
        assert_eq!(h.join().unwrap(), 1);
        assert_eq!(c.count(), 1);
    }

    #[test]
    fn play_list_from_to_and_kinds() {
        let c = campaign();
        let r = FrameRenderer::new(&c, &ModulationRegistry::default(), 960, 600, 60.0).unwrap();
        // 0,05 s × 60 / 2 = 1,5 → 2 états ; 0,1 × 60 / 3 = 2 ; 0,02 × 60 = 1,2 → 2.
        assert_eq!(r.schedule.states, vec![2, 2, 2]);
        let all = play_list(&r, None, None).unwrap();
        assert_eq!(all.len(), 3);
        let l = play_list(&r, Some("b"), Some("2")).unwrap();
        assert_eq!(
            l,
            vec![
                PlayItem { cond: 1, states: 2 },
                PlayItem { cond: 2, states: 2 }
            ]
        );
        assert!(play_list(&r, Some("c"), Some("a")).is_err());
        assert!(play_list(&r, Some("zz"), None).is_err());
        assert_eq!(frame_kind(&c, 0), FrameKind::Gray);
        assert_eq!(frame_kind(&c, 1), FrameKind::Color);
        assert_eq!(frame_kind(&c, 2), FrameKind::Gray);
    }

    /// Une condition `luma` rend exactement R = V = B, et l'octet gris est ce code : le chemin
    /// « gris » (1 octet par pixel) est donc sans perte.
    #[test]
    fn luma_conditions_are_exactly_gray() {
        let c = campaign();
        let r = FrameRenderer::new(&c, &ModulationRegistry::default(), 960, 600, 60.0).unwrap();
        for cond in [0u16, 2] {
            let g = r.render_gray(cond, 1).unwrap();
            let mut rgba = vec![0u8; r.frame_len(PixelFormat::Rgba8)];
            r.render(cond, 1, PixelFormat::Rgba8, &mut rgba).unwrap();
            for (i, px) in rgba.as_chunks::<4>().0.iter().enumerate() {
                assert!(
                    px[0] == px[1] && px[1] == px[2] && px[0] == g[i],
                    "pixel {i}"
                );
            }
        }
    }
}
