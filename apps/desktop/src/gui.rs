//! Interface graphique de l'émetteur : trois zones (DOSSIER §9).
//!
//! (a) fichier : zone de dépôt + « Choisir un fichier » ; (b) préparation en thread de fond
//! (progression réelle, annulation, empreintes, géométrie) ; (c) diffusion : écran, voies,
//! cadence, échelle, avertissements, démarrage, pause, arrêt.
//!
//! L'émetteur est aveugle : aucune information de réception n'est affichée, jamais.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use egui::{Color32, RichText};
use vorqalux_tx::p0::{Lane, LaneSet};
use vorqalux_tx::{PolicyChoice, TxSession};

use crate::broadcast::{LiveStats, Phase};
use crate::cadence::{fr, human_duration, human_size, Cadence, CadenceMode};
use crate::displays::DisplayInfo;
use crate::prepare::{FileInfo, PrepJob};

/// Action demandée par l'interface, exécutée par la boucle d'événements.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    PickFile,
    Start,
    Pause,
    Resume,
    Stop,
    RefreshDisplays,
}

/// Infobulle de la fenêtre conjointe : ce qu'elle améliore et ce qu'elle n'améliore pas
/// (ADR 0010, rapport M4 § 5).
const JOINT_HOVER: &str = "Les quatre voies diffusent ensemble les mêmes 64 blocs, chacune une \
     tranche différente de symboles (ADR 0010). Elle réduit l'attente finale quand un seul \
     passage suffit à chaque bloc. Sinon (pertes fortes, absence, téléphone tenu à la main), \
     la fin attend le tour suivant de la fenêtre, environ C × 8,7 s à cadence normale \
     (≈ 58 min pour 100 Mio, ≈ 9,9 h pour 1 Gio), comme le carrousel P0 attend le retour d'un \
     bloc. La voie B seule couvre tout le fichier.";

/// Libellé affiché à côté du bouton de démarrage quand une reprise est possible.
///
/// `resume` : un état de reprise existe ; `current` : ordonnancement de la session préparée
/// (`None` pendant une diffusion) ; `chosen` : ordonnancement choisi dans l'interface. Au
/// démarrage, un changement d'ordonnancement abandonne l'état de reprise
/// (`TxSession::set_policy`) et la diffusion repart du début.
fn resume_label(
    resume: bool,
    current: Option<PolicyChoice>,
    chosen: PolicyChoice,
) -> Option<&'static str> {
    match (resume, current) {
        (true, Some(c)) if c == chosen => Some("(reprend la diffusion là où elle s'était arrêtée)"),
        (true, Some(_)) => Some("(changement d'ordonnancement : la diffusion repart du début)"),
        _ => None,
    }
}

/// Débit en ko/s (1 ko = 1000 o) à la française, « - » s'il n'est pas encore défini.
fn kos(v: Option<f64>) -> String {
    v.map_or("-".into(), |r| fr(r / 1000.0, 1))
}

/// Fichier préparé, prêt à diffuser.
pub struct Ready {
    /// `None` pendant une diffusion (la session est confiée au thread de rendu).
    pub session: Option<TxSession>,
    pub info: FileInfo,
    /// Reprise après un arrêt : la diffusion suivante continue le carrousel.
    pub resume_state: Option<Arc<Vec<u8>>>,
}

pub struct GuiState {
    pub prep: Option<PrepJob>,
    pub ready: Option<Ready>,
    pub message: Option<(bool, String)>,
    pub display_idx: usize,
    pub lanes_all: bool,
    /// Ordonnancement appliqué au démarrage de la diffusion (ADR 0010).
    pub schedule: PolicyChoice,
    pub slow: bool,
    pub scale: u32,
    pub scale_auto: bool,
    pub overlay: bool,
    pub flicker_ack: bool,
    pub hovered: bool,
    pub picking: bool,
    pub picked: Arc<Mutex<Option<Option<PathBuf>>>>,
    pub actions: Vec<Action>,
    pub last_end: Option<LiveStats>,
    pub vrr: Option<bool>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

/// Données externes nécessaires au dessin.
pub struct Env<'a> {
    pub displays: &'a [DisplayInfo],
    pub live: Option<LiveStats>,
    pub broadcasting: bool,
}

impl GuiState {
    pub fn new(wake: Arc<dyn Fn() + Send + Sync>, default_display: usize) -> GuiState {
        GuiState {
            prep: None,
            ready: None,
            message: None,
            display_idx: default_display,
            lanes_all: true,
            schedule: PolicyChoice::default(),
            slow: false,
            scale: 1,
            scale_auto: true,
            overlay: true,
            flicker_ack: false,
            hovered: false,
            picking: false,
            picked: Arc::new(Mutex::new(None)),
            actions: Vec::new(),
            last_end: None,
            vrr: crate::win32::vrr_user_setting(),
            wake,
        }
    }

    /// Lance la préparation d'un fichier (abandonne la précédente).
    pub fn open_file(&mut self, path: PathBuf) {
        if self.ready.as_ref().is_some_and(|r| r.session.is_none()) {
            self.message = Some((
                true,
                "Arrêtez la diffusion avant de changer de fichier.".into(),
            ));
            return;
        }
        self.prep = Some(PrepJob::spawn(path, self.wake.clone()));
        self.ready = None;
        self.message = None;
        self.last_end = None;
    }

    /// Avance les travaux de fond (préparation, dialogue de fichier).
    pub fn poll(&mut self) {
        let picked = self.picked.lock().ok().and_then(|mut p| p.take());
        if let Some(choice) = picked {
            self.picking = false;
            if let Some(path) = choice {
                self.open_file(path);
            }
        }
        if let Some(job) = self.prep.as_mut() {
            if let Some(r) = job.take_result() {
                self.prep = None;
                match r {
                    Ok((session, info)) => {
                        self.ready = Some(Ready {
                            session: Some(session),
                            info,
                            resume_state: None,
                        })
                    }
                    Err(e) => self.message = Some((true, e)),
                }
            }
        }
    }

    pub fn lanes(&self) -> LaneSet {
        if self.lanes_all {
            LaneSet::ALL
        } else {
            LaneSet::B_ONLY
        }
    }

    pub fn cadence_mode(&self) -> CadenceMode {
        if self.slow {
            CadenceMode::Slow
        } else {
            CadenceMode::Normal
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, env: &Env<'_>) {
        egui::Frame::new().inner_margin(16).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading(RichText::new("VORQALUX - émetteur").strong());
                ui.label("Transmission optique unidirectionnelle, de l'écran vers la caméra. Aucun réseau, aucun retour : l'émetteur ne sait jamais ce qui a été reçu.");
                ui.add_space(8.0);
                self.zone_file(ui, env);
                ui.add_space(8.0);
                self.zone_prepare(ui);
                ui.add_space(8.0);
                self.zone_broadcast(ui, env);
                if let Some((err, msg)) = &self.message {
                    ui.add_space(8.0);
                    let c = if *err { Color32::from_rgb(240, 120, 110) } else { Color32::LIGHT_GREEN };
                    ui.colored_label(c, msg);
                }
            });
        });
    }

    fn zone_file(&mut self, ui: &mut egui::Ui, env: &Env<'_>) {
        ui.strong("1. Fichier");
        let stroke = if self.hovered {
            egui::Stroke::new(2.0, Color32::from_rgb(120, 180, 255))
        } else {
            egui::Stroke::new(1.0, Color32::from_gray(90))
        };
        egui::Frame::group(ui.style())
            .stroke(stroke)
            .inner_margin(16)
            .show(ui, |ui| {
                ui.set_min_height(70.0);
                ui.vertical_centered(|ui| {
                    ui.label(if self.hovered {
                        "Relâchez pour préparer ce fichier"
                    } else {
                        "Déposez un fichier ici"
                    });
                    let can = !env.broadcasting && !self.picking;
                    if ui
                        .add_enabled(can, egui::Button::new("Choisir un fichier…"))
                        .clicked()
                    {
                        self.actions.push(Action::PickFile);
                    }
                });
            });
    }

    fn zone_prepare(&mut self, ui: &mut egui::Ui) {
        ui.strong("2. Préparation");
        ui.group(|ui| {
            if let Some(job) = &self.prep {
                ui.label(format!("Fichier : {}", job.path.display()));
                let f = job.fraction().unwrap_or(0.0);
                let done = job.done.load(std::sync::atomic::Ordering::Relaxed);
                let total = job.total.load(std::sync::atomic::Ordering::Relaxed);
                ui.add(egui::ProgressBar::new(f).show_percentage().text(format!(
                    "SHA-256 + Merkle : {} / {}",
                    human_size(done),
                    human_size(total)
                )));
                ui.label(format!(
                    "Écoulé : {}",
                    human_duration(job.started.elapsed().as_secs_f64())
                ));
                if ui.button("Annuler").clicked() {
                    job.cancel();
                }
                return;
            }
            let Some(ready) = &self.ready else {
                ui.label("Aucun fichier préparé.");
                return;
            };
            let i = &ready.info;
            egui::Grid::new("info")
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    ui.label("Nom (manifeste)");
                    ui.monospace(&i.name);
                    ui.end_row();
                    ui.label("Chemin");
                    ui.label(i.path.display().to_string());
                    ui.end_row();
                    ui.label("Taille");
                    ui.label(human_size(i.size));
                    ui.end_row();
                    ui.label("SHA-256");
                    ui.monospace(&i.sha256_hex);
                    ui.end_row();
                    ui.label("Racine Merkle");
                    ui.monospace(&i.merkle_root_hex);
                    ui.end_row();
                    ui.label("manifest_id (abrégé)");
                    ui.monospace(i.manifest_id_short());
                    ui.end_row();
                    ui.label("Blocs C / symboles K / réparations R");
                    ui.label(format!("{} / {} / {}", i.chunk_count, i.k, i.r));
                    ui.end_row();
                    ui.label("Préparation");
                    ui.label(human_duration(i.prepare_seconds));
                    ui.end_row();
                });
        });
    }

    fn zone_broadcast(&mut self, ui: &mut egui::Ui, env: &Env<'_>) {
        ui.strong("3. Diffusion");
        ui.group(|ui| {
            if env.displays.is_empty() {
                ui.colored_label(Color32::LIGHT_RED, "Aucun écran détecté.");
                return;
            }
            if self.display_idx >= env.displays.len() {
                self.display_idx = 0;
            }
            let busy = env.broadcasting;
            // Pendant la diffusion, l'état d'émission passe en tête (visible sans défiler).
            if let Some(live) = &env.live {
                self.live_panel(ui, live);
                ui.separator();
            }
            ui.add_enabled_ui(!busy, |ui| {
                ui.horizontal(|ui| {
                    egui::ComboBox::from_label("Écran")
                        .selected_text(env.displays[self.display_idx].label())
                        .width(560.0)
                        .show_ui(ui, |ui| {
                            for d in env.displays {
                                ui.selectable_value(&mut self.display_idx, d.index, d.label());
                            }
                        });
                    if ui.button("Actualiser").clicked() {
                        self.actions.push(Action::RefreshDisplays);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Voies :");
                    ui.radio_value(&mut self.lanes_all, false, "B seule");
                    ui.radio_value(&mut self.lanes_all, true, "B + H + V + D");
                });
                ui.horizontal(|ui| {
                    ui.label("Cadence :");
                    ui.radio_value(&mut self.slow, false, CadenceMode::Normal.label());
                    ui.radio_value(&mut self.slow, true, CadenceMode::Slow.label());
                });
                ui.horizontal(|ui| {
                    ui.label("Ordonnancement :");
                    ui.radio_value(
                        &mut self.schedule,
                        PolicyChoice::default(),
                        "Fenêtre conjointe de 64 blocs (défaut)",
                    )
                    .on_hover_text(JOINT_HOVER);
                    ui.radio_value(
                        &mut self.schedule,
                        PolicyChoice::P0Carousel,
                        "Carrousel P0 strict (DOSSIER §7.1)",
                    )
                    .on_hover_text("Ordre de référence du profil P0 : un bloc après l'autre.");
                });
                let d = &env.displays[self.display_idx];
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.scale_auto, format!("Échelle maximale ({})", d.max_scale));
                    if !self.scale_auto {
                        let max = d.max_scale.max(1);
                        self.scale = self.scale.clamp(1, max);
                        ui.add(egui::Slider::new(&mut self.scale, 1..=max).text("pixels physiques par sous-cellule"));
                    }
                });
                ui.checkbox(&mut self.overlay, "Bandeau d'informations dans la marge sous le canvas");
            });

            let d = &env.displays[self.display_idx];
            let scale = if self.scale_auto { d.max_scale } else { self.scale.min(d.max_scale) };
            ui.label(format!(
                "Canvas 416 × 224 sous-cellules × {scale} = {} × {} px physiques ; macro-cellule {} px.",
                416 * scale,
                224 * scale,
                2 * scale
            ));
            match d
                .refresh_hz()
                .map(|hz| Cadence::for_refresh(hz, self.cadence_mode()).map(|c| c.for_schedule(self.schedule)))
            {
                Some(Ok(c)) => {
                    ui.label(format!(
                        "Fréquence réelle {:.3} Hz ; tenues B {} / détails {} rafraîchissements : B {:.2} états/s, H/V/D {:.2} états/s.",
                        c.refresh_hz, c.hold_b, c.hold_detail,
                        c.states_per_s(Lane::B), c.states_per_s(Lane::H)
                    ).replace('.', ","));
                    if let Some(r) = &self.ready {
                        let g = &r.info.geometry;
                        ui.label(format!(
                            "Temps théorique minimal (aucune perte, voies choisies, {} symboles/s) : {}.",
                            fr(c.symbols_per_s(self.lanes()), 1),
                            human_duration(c.min_seconds(g, self.lanes()))
                        ));
                        if self.schedule.is_reference_p0() {
                            let lanes: Vec<Lane> = self.lanes().iter().collect();
                            for l in lanes {
                                ui.label(format!(
                                    "  Voie {:?} : cycle P0 complet théorique {} (manifeste complet : {}).",
                                    l,
                                    human_duration(c.cycle_seconds(g, l)),
                                    human_duration(c.manifest_seconds(l))
                                ));
                            }
                        } else {
                            let round = c.joint_round_seconds(g);
                            ui.label(format!(
                                "  Un tour de fenêtre conjointe : {} (chaque bloc reçoit K+R symboles distincts des quatre voies réunies). \
                                 Un bloc qui n'aboutit pas pendant son passage attend le tour suivant : jusqu'à {} de plus.",
                                human_duration(round),
                                human_duration(round)
                            ));
                            ui.label(format!(
                                "  Voie B seule : tous les symboles en 7 tours, {} (manifeste complet : {}).",
                                human_duration(7.0 * round),
                                human_duration(c.manifest_seconds(Lane::B))
                            ));
                        }
                    }
                }
                _ => {
                    ui.colored_label(Color32::LIGHT_RED, "Fréquence de l'écran inconnue : diffusion impossible.");
                }
            }
            for w in d.warnings(self.vrr) {
                ui.colored_label(Color32::from_rgb(240, 190, 90), w);
            }
            ui.add_space(4.0);
            ui.colored_label(
                Color32::from_rgb(240, 190, 90),
                "Avertissement : la diffusion fait scintiller des motifs à 5–20 Hz en plein écran. \
                 Déconseillé aux personnes photosensibles ; ne fixez pas l'écran.",
            );
            ui.add_enabled(!busy, egui::Checkbox::new(&mut self.flicker_ack, "J'ai lu l'avertissement de scintillement"));
            ui.add_space(4.0);

            if env.live.is_none() {
                let can_start = self.ready.as_ref().is_some_and(|r| r.session.is_some())
                    && self.flicker_ack
                    && self.prep.is_none();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(can_start, egui::Button::new(RichText::new("Démarrer la diffusion plein écran").strong()))
                        .clicked()
                    {
                        self.actions.push(Action::Start);
                    }
                    if let Some(text) = self.ready.as_ref().and_then(|r| {
                        resume_label(
                            r.resume_state.is_some(),
                            r.session.as_ref().map(TxSession::policy_choice),
                            self.schedule,
                        )
                    }) {
                        ui.label(text);
                    }
                });
                ui.small("Pendant la diffusion : Échap arrête et quitte le plein écran, Espace met en pause / reprend.");
                if let Some(end) = &self.last_end {
                    ui.separator();
                    ui.label("Dernière diffusion (côté émetteur) :");
                    Self::stats_grid(ui, end);
                }
            }
        });
    }

    fn live_panel(&mut self, ui: &mut egui::Ui, s: &LiveStats) {
        ui.horizontal(|ui| {
            let paused = s.phase == Phase::Paused;
            if paused {
                if ui.button("Reprendre").clicked() {
                    self.actions.push(Action::Resume);
                }
            } else if ui.button("Pause").clicked() {
                self.actions.push(Action::Pause);
            }
            if ui.button("Arrêter").clicked() {
                self.actions.push(Action::Stop);
            }
            ui.label(match s.phase {
                Phase::Starting => "Démarrage…",
                Phase::Running => "Diffusion en cours",
                Phase::Paused => "En pause (état figé à l'écran)",
                Phase::Ended => "Terminée",
            });
        });
        Self::stats_grid(ui, s);
    }

    fn stats_grid(ui: &mut egui::Ui, s: &LiveStats) {
        if let Some(w) = s.cadence_warning() {
            ui.colored_label(Color32::from_rgb(240, 190, 90), w);
        }
        egui::Grid::new(ui.next_auto_id())
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                ui.label("Temps écoulé");
                ui.label(format!(
                    "{} (dont pause {})",
                    human_duration(s.elapsed_s),
                    human_duration(s.paused_s)
                ));
                ui.end_row();
                ui.label("Cadence mesurée (dernière s / moyenne)");
                ui.label(format!(
                    "{} / {} Hz (nominale {} Hz)",
                    fr(s.measured_hz_recent, 2),
                    fr(s.measured_hz_mean, 2),
                    fr(s.nominal_hz, 3)
                ));
                ui.end_row();
                ui.label("Présentations / en retard / non préparées");
                ui.label(format!(
                    "{} / {} (environ {} rafraîchissements manqués) / {}",
                    s.presents, s.late_presents, s.missed_refreshes_est, s.pipeline_underflows
                ));
                ui.end_row();
                ui.label("Intervalle p50 / p99 / max");
                ui.label(format!(
                    "{} / {} / {} ms",
                    fr(s.intervals.p50_ms, 2),
                    fr(s.intervals.p99_ms, 2),
                    fr(s.intervals.max_ms, 2)
                ));
                ui.end_row();
                for l in s.lanes.iter().filter(|l| l.active) {
                    ui.label(format!("Voie {}", l.lane));
                    ui.label(format!(
                        "cycle {}, bloc {}, {} paquets émis ({} états/s)",
                        l.cycles,
                        l.current_block.map_or("-".into(), |b| b.to_string()),
                        l.packets,
                        fr(l.states_per_s, 2)
                    ));
                    ui.end_row();
                }
                ui.label("Débit émis théorique");
                ui.label(format!(
                    "{} ko/s payload, {} ko/s données, {} ko/s sources",
                    fr(s.payload_bytes_per_s / 1000.0, 1),
                    fr(s.data_bytes_per_s / 1000.0, 1),
                    fr(s.source_bytes_per_s / 1000.0, 1)
                ));
                ui.end_row();
                // Grandeurs mesurées côté émetteur (ce qui a été présenté), jamais de réception.
                ui.label("Débit brut affiché (mesuré)");
                ui.label(format!(
                    "{} ko/s, dernière seconde {} ko/s (mots de code de 96 o, toutes voies)",
                    kos(s.brut_affiche_octet_s),
                    kos(s.brut_affiche_recent_octet_s)
                ));
                ui.end_row();
                ui.label("Charge utile émise (mesurée)");
                ui.label(format!(
                    "{} ko/s, dernière seconde {} ko/s, dont sources émises {} ko/s (réémissions comprises)",
                    kos(s.charge_utile_emise_octet_s),
                    kos(s.charge_utile_recent_octet_s),
                    kos(s.source_emise_octet_s)
                ));
                ui.end_row();
                if let Some(j) = &s.txlog {
                    ui.label("Journal par présentation");
                    ui.label(format!(
                        "{} lignes, {} lignes perdues, {} non écrites (taille maximale)",
                        j.lines_written, j.journal_dropped, j.journal_truncated
                    ));
                    ui.end_row();
                }
                if let Some(cpu) = s.cpu_s {
                    ui.label("Temps CPU du processus");
                    ui.label(format!(
                        "{} s ({} % d'un cœur)",
                        fr(cpu, 2),
                        fr(100.0 * cpu / s.elapsed_s.max(1e-9), 1)
                    ));
                    ui.end_row();
                }
                if let Some(g) = &s.gpu {
                    ui.label("Rendu");
                    ui.label(format!(
                        "{} ({}) · {} {} · Fifo · {}×{} px · HDR {}",
                        g.adapter,
                        g.backend,
                        g.surface_format,
                        g.color_space,
                        g.surface_size.0,
                        g.surface_size.1,
                        match g.hdr_active {
                            Some(true) => "ACTIF (déconseillé)",
                            Some(false) => "inactif",
                            None => "non vérifié",
                        }
                    ));
                    ui.end_row();
                }
                if let Some(e) = &s.error {
                    ui.label("Erreur");
                    ui.colored_label(Color32::LIGHT_RED, e);
                    ui.end_row();
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Après un arrêt, « reprend » n'est annoncé que si l'ordonnancement choisi est celui de
    /// la session ; sinon la diffusion repart du début et l'interface le dit.
    #[test]
    fn resume_label_reflects_schedule_change() {
        let joint = PolicyChoice::default();
        let p0 = PolicyChoice::P0Carousel;
        let resumes = Some("(reprend la diffusion là où elle s'était arrêtée)");
        let restarts = Some("(changement d'ordonnancement : la diffusion repart du début)");
        assert_eq!(resume_label(true, Some(joint), joint), resumes);
        assert_eq!(resume_label(true, Some(p0), p0), resumes);
        assert_eq!(resume_label(true, Some(joint), p0), restarts);
        assert_eq!(resume_label(true, Some(p0), joint), restarts);
        assert_eq!(
            resume_label(true, Some(joint), PolicyChoice::Joint { window: 32 }),
            restarts
        );
        assert_eq!(resume_label(false, Some(joint), p0), None);
        assert_eq!(resume_label(true, None, joint), None);
    }

    #[test]
    fn rates_in_kilo_octets() {
        assert_eq!(kos(None), "-");
        assert_eq!(kos(Some(259_416.18)), "259,4");
    }

    /// L'infobulle ne promet plus la suppression de l'attente finale.
    #[test]
    fn joint_hover_states_the_next_round_wait() {
        assert!(!JOINT_HOVER.contains("n'attend plus"));
        assert!(JOINT_HOVER.contains("attend le tour suivant"));
    }
}
