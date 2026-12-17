//! Réglages du profil rapide FF1 dans l'interface graphique (écran Envoyer).
//!
//! Parcours simple : TOUJOURS le profil par défaut [`FastForm::default`], celui que les séances
//! physiques ont reçu sur le téléphone (séance I du 2026-12-11, `research/reports/I_seance.md` § 1 :
//! programme FF1-H `c2:3x4,c2:2x3,c4:3x4,c8:0x5` dit G-C, tenue 6, module 20 px, carrousel
//! continu, codes décidés ; 20 033 états émis en 1 002 s, 0,21 % d'états prolongés, fichier
//! reconstruit en temps réel sur le téléphone à 64 cm et à 32 cm). Aucun réglage nouveau : c'est
//! la ligne `send --profile fast --program "c2:3x4,c2:2x3,c4:3x4,c8:0x5" --hold 6 --module 20`
//! des modes d'emploi des séances G à I.
//!
//! Mode avancé : chaque option du profil rapide de `send` (sauf le chemin hors écran) devient un
//! champ ; la validation est CELLE de la ligne de commande ([`crate::fast_args::resolve`]), donc
//! les mêmes refus et les mêmes réglages résolus.

use std::path::PathBuf;

use crate::fast_args::{self, FastArgs};
use crate::fast_settings::{FastSettings, DEFAULT_RENDER_THREADS};

/// Programme de types des séances G-C et I (révision FF1-H).
pub const SESSION_PROGRAM: &str = "c2:3x4,c2:2x3,c4:3x4,c8:0x5";
/// Tenue des séances G à I (rafraîchissements par état).
pub const SESSION_HOLD: u32 = 6;
/// Module des séances (px) ; c'est aussi le défaut de l'ADR 0012.
pub const SESSION_MODULE: u8 = 20;

/// Résumé du profil par défaut, affiché dans le parcours simple.
pub const DEFAULT_PROFILE_TEXT: &str = "Profil rapide FF1-H des séances physiques (séance I, \
     reçu en temps réel sur le téléphone) : programme c2:3x4,c2:2x3,c4:3x4,c8:0x5, tenue 6, \
     module 20 px, carrousel continu jusqu'à l'arrêt.";

/// Champs du profil rapide (mode avancé).
#[derive(Debug, Clone, PartialEq)]
pub struct FastForm {
    /// Session à types mêlés (`--program`) plutôt qu'à un type (`--code`, `--cell`).
    pub use_program: bool,
    pub program: String,
    pub code: u8,
    pub cell: u8,
    pub experimental_codes: bool,
    pub hold: u32,
    pub module: u8,
    pub epsilon: f64,
    pub rho: f64,
    /// `None` : fenêtre automatique.
    pub window: Option<u32>,
    /// Émission bornée à un tour (`--single-pass`) ; faux : carrousel continu (défaut).
    pub single_pass: bool,
    /// `None` : compteur initial tiré au hasard (défaut).
    pub initial_counter: Option<u32>,
    pub render_threads: usize,
    /// Arrêt automatique après T secondes (`--duration`).
    pub duration: Option<f64>,
    /// Arrêt automatique après N états (`--states`).
    pub states: Option<u64>,
    /// Journal par présentation (`--txlog`), facultatif.
    pub txlog: Option<PathBuf>,
}

impl Default for FastForm {
    fn default() -> FastForm {
        FastForm {
            use_program: true,
            program: SESSION_PROGRAM.into(),
            code: crate::fast_settings::DEFAULT_CODE,
            cell: vorqalux_tx::ff1::DEFAULT_CELL_PX,
            experimental_codes: false,
            hold: SESSION_HOLD,
            module: SESSION_MODULE,
            epsilon: crate::fast_settings::DEFAULT_EPSILON,
            rho: 0.0,
            window: None,
            single_pass: false,
            initial_counter: None,
            render_threads: DEFAULT_RENDER_THREADS,
            duration: None,
            states: None,
            txlog: None,
        }
    }
}

impl FastForm {
    /// Options de la ligne de commande équivalentes.
    pub fn to_args(&self) -> FastArgs {
        FastArgs {
            code: (!self.use_program).then_some(self.code),
            cell: (!self.use_program).then_some(self.cell),
            program: self.use_program.then(|| self.program.trim().to_string()),
            experimental_codes: self.experimental_codes,
            hold: Some(self.hold),
            epsilon: Some(self.epsilon),
            rho: Some(self.rho),
            window: self.window,
            module: Some(self.module),
            states: self.states,
            duration: self.duration,
            single_pass: self.single_pass,
            initial_counter: self.initial_counter,
            render_threads: Some(self.render_threads),
            ..FastArgs::default()
        }
    }

    /// Réglages résolus et contrôlés comme ceux de `send --profile fast`.
    pub fn resolve(&self) -> Result<FastSettings, String> {
        fast_args::resolve(&self.to_args(), None)
    }

    /// Ligne de commande équivalente (affichée en mode avancé, pour rejouer hors interface).
    pub fn command_line(&self, display: usize) -> String {
        let mut v = vec![
            "vorqalux send FICHIER --profile fast".to_string(),
            format!("--display {display}"),
        ];
        if self.use_program {
            v.push(format!("--program \"{}\"", self.program.trim()));
        } else {
            v.push(format!("--code {} --cell {}", self.code, self.cell));
        }
        if self.experimental_codes {
            v.push("--experimental-codes".into());
        }
        v.push(format!("--hold {} --module {}", self.hold, self.module));
        if self.epsilon != crate::fast_settings::DEFAULT_EPSILON {
            v.push(format!("--epsilon {}", self.epsilon));
        }
        if self.rho != 0.0 {
            v.push(format!("--rho {}", self.rho));
        }
        if let Some(w) = self.window {
            v.push(format!("--window {w}"));
        }
        if self.single_pass {
            v.push("--single-pass".into());
        }
        if let Some(c) = self.initial_counter {
            v.push(format!("--initial-counter {c}"));
        }
        if self.render_threads != DEFAULT_RENDER_THREADS {
            v.push(format!("--render-threads {}", self.render_threads));
        }
        if let Some(t) = self.duration {
            v.push(format!("--duration {t}"));
        }
        if let Some(n) = self.states {
            v.push(format!("--states {n}"));
        }
        if let Some(p) = &self.txlog {
            v.push(format!("--txlog \"{}\"", p.display()));
        }
        v.join(" ")
    }

    /// Champs du mode avancé.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("fast_form")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                ui.label("Trame");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.use_program, true, "types mêlés (programme)");
                    ui.radio_value(&mut self.use_program, false, "un seul type");
                });
                ui.end_row();
                if self.use_program {
                    ui.label("Programme de types");
                    ui.add(egui::TextEdit::singleline(&mut self.program).desired_width(320.0))
                        .on_hover_text(
                            "Entrées c<cellule>:<code>x<nombre> séparées par des virgules ; \
                             somme des nombres 16, 32 ou 64 ; 6 types au plus (ADR 0012, FF1-H).",
                        );
                    ui.end_row();
                } else {
                    ui.label("Code FF1");
                    ui.add(egui::DragValue::new(&mut self.code).range(0..=6))
                        .on_hover_text(
                            "0 = 1/3, 1 = 1/2 (défaut de l'ADR), 2 = 4/7, 3 = 2/3 ; 4 à 6 \
                             expérimentaux.",
                        );
                    ui.end_row();
                    ui.label("Cellule (px)");
                    egui::ComboBox::from_id_salt("fast_cell")
                        .selected_text(self.cell.to_string())
                        .show_ui(ui, |ui| {
                            for c in [2u8, 3, 4, 6, 8, 12] {
                                ui.selectable_value(&mut self.cell, c, c.to_string());
                            }
                        });
                    ui.end_row();
                }
                ui.label("Codes expérimentaux 4 à 6");
                ui.checkbox(&mut self.experimental_codes, "admis (option de labo)");
                ui.end_row();
                ui.label("Tenue (rafraîchissements par état)");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.hold, 8, "8 (défaut de l'ADR)");
                    ui.radio_value(&mut self.hold, 6, "6 (séances G à I)");
                });
                ui.end_row();
                ui.label("Module M (px)");
                ui.add(egui::DragValue::new(&mut self.module).range(1..=64));
                ui.end_row();
                ui.label("Réserve ε");
                ui.add(
                    egui::DragValue::new(&mut self.epsilon)
                        .range(0.0..=1.0)
                        .speed(0.01),
                );
                ui.end_row();
                ui.label("Rattrapage ρ");
                ui.add(
                    egui::DragValue::new(&mut self.rho)
                        .range(0.0..=0.5)
                        .speed(0.01),
                );
                ui.end_row();
                ui.label("Fenêtre W (chunks)");
                opt_u32(ui, &mut self.window, "automatique", 64);
                ui.end_row();
                ui.label("Carrousel");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.single_pass, false, "continu (défaut)");
                    ui.radio_value(&mut self.single_pass, true, "un seul tour")
                        .on_hover_text(
                            "Un récepteur arrivé après le début de l'émission ne pourra pas finir.",
                        );
                });
                ui.end_row();
                ui.label("Compteur initial");
                opt_u32(ui, &mut self.initial_counter, "au hasard (défaut)", 0);
                ui.end_row();
                ui.label("Fils de rendu");
                ui.add(egui::DragValue::new(&mut self.render_threads).range(1..=32));
                ui.end_row();
                ui.label("Arrêt après (s)");
                let mut on = self.duration.is_some();
                ui.horizontal(|ui| {
                    ui.checkbox(&mut on, "");
                    if on {
                        let mut t = self.duration.unwrap_or(60.0);
                        ui.add(egui::DragValue::new(&mut t).range(1.0..=86_400.0));
                        self.duration = Some(t);
                    } else {
                        self.duration = None;
                        ui.label("jamais (Échap)");
                    }
                });
                ui.end_row();
                ui.label("Journal par présentation");
                let mut text = self
                    .txlog
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut text)
                            .hint_text("aucun (chemin d'un fichier .jsonl)")
                            .desired_width(320.0),
                    )
                    .changed()
                {
                    self.txlog = (!text.trim().is_empty()).then(|| PathBuf::from(text.trim()));
                }
                ui.end_row();
            });
        if ui.button("Revenir au profil des séances").clicked() {
            *self = FastForm::default();
        }
    }
}

/// Champ facultatif : case « automatique » ou valeur.
fn opt_u32(ui: &mut egui::Ui, v: &mut Option<u32>, none: &str, initial: u32) {
    ui.horizontal(|ui| {
        let mut set = v.is_some();
        ui.checkbox(&mut set, "");
        if set {
            let mut x = v.unwrap_or(initial);
            ui.add(egui::DragValue::new(&mut x));
            *v = Some(x);
        } else {
            *v = None;
            ui.label(none);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        fast: FastArgs,
    }

    fn cli(args: &[&str]) -> FastSettings {
        let c = Cli::try_parse_from(std::iter::once("t").chain(args.iter().copied())).unwrap();
        fast_args::resolve(&c.fast, None).unwrap()
    }

    /// Le profil par défaut de l'interface est exactement la ligne de commande des séances
    /// (même analyse, mêmes réglages résolus), et rien d'autre.
    #[test]
    fn default_profile_is_the_session_command_line() {
        let gui = FastForm::default().resolve().unwrap();
        let session = cli(&[
            "--program",
            "c2:3x4,c2:2x3,c4:3x4,c8:0x5",
            "--hold",
            "6",
            "--module",
            "20",
        ]);
        assert_eq!(gui, session);
        assert!(gui.looped && gui.offscreen.is_none() && gui.max_seconds.is_none());
        assert_eq!(gui.codes, vorqalux_tx::ff1::Ff1CodeSet::Decided);
        assert!(gui.program.as_ref().is_some_and(|p| p.is_mixed()));
        assert_eq!(
            FastForm::default().command_line(0),
            "vorqalux send FICHIER --profile fast --display 0 --program \
             \"c2:3x4,c2:2x3,c4:3x4,c8:0x5\" --hold 6 --module 20"
        );
    }

    /// Les champs du mode avancé passent par la validation de la ligne de commande.
    #[test]
    fn advanced_fields_are_checked_like_the_command_line() {
        let mut f = FastForm {
            use_program: false,
            code: 3,
            cell: 2,
            hold: 8,
            ..FastForm::default()
        };
        assert_eq!(
            f.resolve().unwrap(),
            cli(&["--code", "3", "--cell", "2", "--hold", "8"])
        );
        f.code = 5;
        assert!(f.resolve().unwrap_err().contains("EXPÉRIMENTAL"));
        f.experimental_codes = true;
        assert_eq!(f.resolve().unwrap().code, 5);
        f.hold = 7;
        assert!(f.resolve().is_err());
        let mut g = FastForm {
            program: "c2:3x4,bogus".into(),
            ..FastForm::default()
        };
        assert!(g.resolve().is_err());
        g.program = SESSION_PROGRAM.into();
        g.single_pass = true;
        assert!(
            g.resolve().is_err(),
            "--program et --single-pass s'excluent"
        );
        let h = FastForm {
            duration: Some(30.0),
            window: Some(32),
            ..FastForm::default()
        };
        let s = h.resolve().unwrap();
        assert_eq!((s.max_seconds, s.window), (Some(30.0), Some(32)));
    }

    /// Le programme des séances tient sur la dalle du portable (3200 × 2000) et non en
    /// 1280 × 720 (type c8:0 sans bloc à M = 20, research/reports/CONFORT_VISUEL_analyse.md).
    #[test]
    fn default_profile_framing_depends_on_the_screen() {
        let s = FastForm::default().resolve().unwrap();
        assert!(crate::fast_settings::framing_for(3200, 2000, &s).is_ok());
        assert!(crate::fast_settings::framing_for(1280, 720, &s).is_err());
    }
}
