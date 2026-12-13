//! Kit graphique VORQALUX v1 (`assets/CHARTE.md`, `assets/palette.json`) appliqué à l'interface,
//! progressivement : accueil et nouveaux écrans d'abord, le reste garde sa mise en page.
//!
//! * Couleurs : constantes de la palette de la charte (contrôlées contre `assets/palette.json`
//!   par un test).
//! * Symbole : dessiné en vectoriel par egui d'après les tracés de
//!   `assets/brand/logo-symbol-dark.svg` (contrôlés par un test) ; aucune image n'est ajoutée au
//!   binaire.
//! * Typographie : la charte demande une pile système dans les applications ; l'interface garde
//!   les polices par défaut d'egui, déjà dans le binaire (aucune police ajoutée).

use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};

/// Fond principal sombre (Deep Space).
pub const DEEP_SPACE: Color32 = Color32::from_rgb(0x07, 0x18, 0x27);
/// Signature, lumière, accents sur sombre (Photon Blue).
pub const PHOTON_BLUE: Color32 = Color32::from_rgb(0x43, 0xDD, 0xFF);
/// Accents secondaires (Spectrum).
pub const SPECTRUM: Color32 = Color32::from_rgb(0x92, 0x74, 0xFF);
/// Éléments graphiques de réussite (Verified).
pub const VERIFIED: Color32 = Color32::from_rgb(0x25, 0x9D, 0x7D);
/// Petits textes de succès sur sombre (charte : `#59D5B0`).
pub const VERIFIED_TEXT: Color32 = Color32::from_rgb(0x59, 0xD5, 0xB0);
/// Accents et liens sur clair (Light Accent), employé ici pour la sélection.
pub const LIGHT_ACCENT: Color32 = Color32::from_rgb(0x08, 0x7E, 0xAA);
/// Texte secondaire sur sombre (Muted Dark).
pub const MUTED_DARK: Color32 = Color32::from_rgb(0xA6, 0xBB, 0xD0);
/// Avertissements, interruptions (Warning).
pub const WARNING: Color32 = Color32::from_rgb(0xD9, 0x9A, 0x45);
/// Erreurs : couleur déjà employée par l'interface (la charte n'en définit pas).
pub const ERROR: Color32 = Color32::from_rgb(240, 120, 110);

/// Thème sombre de la charte : fond Deep Space, accents Photon Blue, avertissements Warning.
pub fn visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.panel_fill = DEEP_SPACE;
    v.window_fill = DEEP_SPACE;
    v.extreme_bg_color = Color32::from_rgb(0x03, 0x0C, 0x14);
    v.faint_bg_color = Color32::from_rgb(0x0C, 0x22, 0x36);
    v.hyperlink_color = PHOTON_BLUE;
    v.selection.bg_fill = LIGHT_ACCENT;
    v.selection.stroke = Stroke::new(1.0, PHOTON_BLUE);
    v.warn_fg_color = WARNING;
    v.error_fg_color = ERROR;
    v
}

/// Tracés du symbole dans la boîte 150 × 100 du SVG : double V (contour fermé Photon Blue, V
/// intérieur blanc) et lignes de propagation (Photon Blue, opacité 0,55).
const OUTER_V: [(f32, f32); 4] = [(20.0, 14.0), (75.0, 88.0), (130.0, 14.0), (75.0, 54.0)];
const INNER_V: [(f32, f32); 3] = [(40.0, 14.0), (75.0, 65.0), (110.0, 14.0)];
const RAYS: [((f32, f32), (f32, f32)); 10] = [
    ((12.0, 28.0), (43.0, 28.0)),
    ((107.0, 28.0), (138.0, 28.0)),
    ((16.0, 38.0), (50.0, 38.0)),
    ((100.0, 38.0), (134.0, 38.0)),
    ((20.0, 48.0), (57.0, 48.0)),
    ((93.0, 48.0), (130.0, 48.0)),
    ((24.0, 58.0), (64.0, 58.0)),
    ((86.0, 58.0), (126.0, 58.0)),
    ((28.0, 68.0), (71.0, 68.0)),
    ((79.0, 68.0), (122.0, 68.0)),
];

/// Dessine le symbole VORQALUX, `width` points de large (proportions 3:2 du SVG).
pub fn symbol(ui: &mut egui::Ui, width: f32) {
    let size = Vec2::new(width, width * 100.0 / 150.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    paint_symbol(ui.painter(), rect);
}

fn paint_symbol(p: &egui::Painter, rect: Rect) {
    let k = rect.width() / 150.0;
    let at = |(x, y): (f32, f32)| Pos2::new(rect.left() + x * k, rect.top() + y * k);
    let ray = Color32::from_rgba_unmultiplied(0x43, 0xDD, 0xFF, 140);
    for (a, b) in RAYS {
        p.line_segment([at(a), at(b)], Stroke::new(1.3 * k, ray));
    }
    p.add(egui::Shape::closed_line(
        OUTER_V.iter().map(|&q| at(q)).collect(),
        Stroke::new(3.5 * k, PHOTON_BLUE),
    ));
    p.add(egui::Shape::line(
        INNER_V.iter().map(|&q| at(q)).collect(),
        Stroke::new(3.5 * k, Color32::WHITE),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(c: Color32) -> String {
        format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
    }

    /// Les couleurs de l'interface sont celles de `assets/palette.json` (lu au test seulement).
    #[test]
    fn colors_match_the_brand_palette() {
        let p: serde_json::Value =
            serde_json::from_str(include_str!("../../../assets/palette.json")).unwrap();
        for (key, c) in [
            ("deep_space", DEEP_SPACE),
            ("photon_blue", PHOTON_BLUE),
            ("spectrum", SPECTRUM),
            ("verified", VERIFIED),
            ("light_accent", LIGHT_ACCENT),
            ("muted_dark", MUTED_DARK),
            ("warning", WARNING),
        ] {
            assert_eq!(p[key].as_str(), Some(hex(c).as_str()), "{key}");
        }
        let charte = include_str!("../../../assets/CHARTE.md");
        assert!(charte.contains(&format!("`{}` sur sombre", hex(VERIFIED_TEXT))));
    }

    /// Les tracés dessinés sont ceux du symbole de la charte.
    #[test]
    fn symbol_follows_the_svg_paths() {
        let svg = include_str!("../../../assets/brand/logo-symbol-dark.svg");
        let path = |pts: &[(f32, f32)]| {
            pts.iter()
                .enumerate()
                .map(|(i, (x, y))| format!("{}{x} {y}", if i == 0 { "M" } else { " L" }))
                .collect::<String>()
        };
        assert!(svg.contains(&format!("{} Z", path(&OUTER_V))));
        assert!(svg.contains(&format!("d=\"{}\"", path(&INNER_V))));
        for pair in RAYS.chunks(2) {
            let seg = |((x, y), (x2, _)): ((f32, f32), (f32, f32))| format!("M{x} {y} H{x2}");
            assert!(svg.contains(&format!("{} {}", seg(pair[0]), seg(pair[1]))));
        }
    }

    /// Le symbole se dessine sans fenêtre ni GPU (contexte egui hors écran).
    #[test]
    fn symbol_paints_headless() {
        let ctx = egui::Context::default();
        ctx.set_visuals(visuals());
        let out = ctx.run_ui(egui::RawInput::default(), |ui| symbol(ui, 120.0));
        assert!(!out.shapes.is_empty());
        out.drop_without_applying_deltas();
    }
}
