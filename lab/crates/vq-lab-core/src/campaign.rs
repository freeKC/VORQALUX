//! Modèle de campagne (fichier JSON versionné `vqlab-campaign-1`, FORMAT.md §1).
//!
//! Une campagne = une graine + une liste ordonnée de conditions. Une condition fixe la
//! modulation, la taille de cellule en pixels écran (entier de 1 à 16), le nombre de niveaux, les
//! canaux, la cadence d'états (tenue en rafraîchissements), la durée et le mode non codé / codé.
//!
//! Le nombre d'états d'une condition dépend de la cadence réelle de l'écran :
//! `états = max(1, ⌈durée × f_rafraîchissement / tenue⌉)`. La cadence est écrite dans le bandeau
//! d'en-tête de chaque image, l'analyse retrouve donc le même ordonnancement sans canal de retour.

use serde::{Deserialize, Serialize};

use crate::error::{LabError, LabResult};
use crate::levels::{LevelSet, LevelSpace};

/// Identifiant de format des fichiers de campagne.
pub const CAMPAIGN_FORMAT: &str = "vqlab-campaign-1";

/// Écran visé (facultatif dans la campagne ; l'émetteur affiche à sa résolution réelle).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplaySpec {
    /// Largeur en pixels.
    pub width: u32,
    /// Hauteur en pixels.
    pub height: u32,
    /// Cadence de rafraîchissement nominale (Hz).
    pub refresh_hz: f64,
}

/// Canaux modulés.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Channels {
    /// Gris : R = V = B, un symbole par cellule.
    #[default]
    Luma,
    /// R, V, B indépendants : trois symboles par cellule.
    Rgb,
    /// Rouge seul (V = B = 0).
    R,
    /// Vert seul.
    G,
    /// Bleu seul.
    B,
}

impl Channels {
    /// Nombre de symboles portés par une cellule.
    pub fn symbols_per_cell(self) -> usize {
        match self {
            Channels::Rgb => 3,
            _ => 1,
        }
    }

    /// Indices RVB modulés (0 = R, 1 = V, 2 = B) ; `None` pour la luma (R = V = B).
    pub fn rgb_indices(self) -> Option<&'static [usize]> {
        match self {
            Channels::Luma => None,
            Channels::Rgb => Some(&[0, 1, 2]),
            Channels::R => Some(&[0]),
            Channels::G => Some(&[1]),
            Channels::B => Some(&[2]),
        }
    }
}

/// Mode de transmission.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum Coding {
    /// Symboles pseudo-aléatoires bruts (mesure du canal).
    #[default]
    Uncoded,
    /// Octets pseudo-aléatoires protégés par blocs RS(n, k) + CRC32C (FORMAT.md §6).
    Coded {
        /// Longueur du mot de code (octets, ≤ 255).
        rs_n: u32,
        /// Longueur du message (octets) : `k − 4` octets utiles + CRC32C.
        rs_k: u32,
        /// Entrelacement des octets entre blocs (faux par défaut : blocs contigus en lignes).
        #[serde(default)]
        interleave: bool,
    },
}

fn default_cell_px() -> u32 {
    1
}
fn default_pilot_spacing() -> u32 {
    8
}
fn default_level_range() -> [u8; 2] {
    [0, 255]
}

/// Condition d'une campagne.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    /// Étiquette libre (rapports).
    pub label: String,
    /// Modulation : `binary`, `pam`, `flat`, `checker`, `spatial_freq`, `temporal_step`, ou le
    /// nom d'une modulation enregistrée (greffon).
    pub modulation: String,
    /// Côté de cellule en pixels écran (entier 1..=16).
    #[serde(default = "default_cell_px")]
    pub cell_px: u32,
    /// Nombre de niveaux (PAM : 2, 4, 8 ou 16 ; binaire : 2 ; aplats : nombre de paliers).
    #[serde(default)]
    pub levels: Option<u32>,
    /// Canaux modulés.
    #[serde(default)]
    pub channels: Channels,
    /// Tenue d'un état, en rafraîchissements écran (1..=255).
    pub hold: u32,
    /// Durée visée (s).
    pub duration_s: f64,
    /// Non codé ou codé.
    #[serde(default)]
    pub coding: Coding,
    /// Pas du treillis de pilotes, en granules (0 = aucun pilote ; défaut 8).
    #[serde(default = "default_pilot_spacing")]
    pub pilot_spacing: u32,
    /// Plage de codes sRGB des niveaux `[bas, haut]`.
    #[serde(default = "default_level_range")]
    pub level_range: [u8; 2],
    /// Espacement des niveaux.
    #[serde(default)]
    pub level_space: LevelSpace,
    /// Paramètres propres à la modulation (greffons).
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub params: serde_json::Value,
}

impl Condition {
    /// Nombre de niveaux effectif (défaut : 2).
    pub fn level_count(&self) -> u32 {
        self.levels.unwrap_or(2)
    }

    /// Jeu de niveaux de la condition.
    pub fn level_set(&self) -> LevelSet {
        LevelSet::new(
            self.level_count() as usize,
            self.level_range[0],
            self.level_range[1],
            self.level_space,
        )
    }

    /// Nombre d'états pour une cadence d'écran donnée.
    pub fn state_count(&self, refresh_hz: f64) -> u32 {
        let n = (self.duration_s * refresh_hz / f64::from(self.hold.max(1)) - 1e-9).ceil();
        if n.is_finite() && n >= 1.0 {
            n.min(f64::from(u32::MAX)) as u32
        } else {
            1
        }
    }

    /// États par seconde à la cadence donnée.
    pub fn states_per_s(&self, refresh_hz: f64) -> f64 {
        refresh_hz / f64::from(self.hold.max(1))
    }

    fn validate(&self, idx: usize) -> LabResult<()> {
        let err = |m: String| {
            Err(LabError::Campaign(format!(
                "condition {idx} ({}) : {m}",
                self.label
            )))
        };
        if !(1..=16).contains(&self.cell_px) {
            return err(format!("cell_px = {} hors de 1..=16", self.cell_px));
        }
        if !(1..=255).contains(&self.hold) {
            return err(format!("hold = {} hors de 1..=255", self.hold));
        }
        if !(self.duration_s.is_finite() && self.duration_s > 0.0 && self.duration_s <= 86_400.0) {
            return err(format!("duration_s = {} invalide", self.duration_s));
        }
        if self.pilot_spacing == 1 || self.pilot_spacing > 64 {
            return err(format!(
                "pilot_spacing = {} (0 ou 2..=64)",
                self.pilot_spacing
            ));
        }
        if self.level_range[0] >= self.level_range[1] {
            return err(format!("level_range {:?} non croissante", self.level_range));
        }
        if let Some(l) = self.levels {
            if !(2..=256).contains(&l) {
                return err(format!("levels = {l} hors de 2..=256"));
            }
        }
        if let Coding::Coded { rs_n, rs_k, .. } = self.coding {
            if !(rs_n <= 255 && rs_k >= 5 && rs_k < rs_n) {
                return err(format!(
                    "RS({rs_n},{rs_k}) invalide : exigé 5 <= k < n <= 255"
                ));
            }
        }
        if self.label.is_empty() {
            return err("étiquette vide".into());
        }
        Ok(())
    }
}

/// Campagne de mesure.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Campaign {
    /// Doit valoir [`CAMPAIGN_FORMAT`].
    pub format: String,
    /// Nom (entre dans l'étiquette de campagne).
    pub name: String,
    /// Graine de toutes les séquences.
    pub seed: u64,
    /// Notes libres.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// Écran visé (facultatif ; sert de défaut à l'analyse et au rendu).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<DisplaySpec>,
    /// Conditions, dans l'ordre d'affichage.
    pub conditions: Vec<Condition>,
}

impl Campaign {
    /// Lit et valide une campagne JSON (champs inconnus refusés).
    pub fn from_json(text: &str) -> LabResult<Campaign> {
        let c: Campaign =
            serde_json::from_str(text).map_err(|e| LabError::Campaign(format!("JSON : {e}")))?;
        c.validate()?;
        Ok(c)
    }

    /// Lit un fichier de campagne.
    pub fn load(path: &std::path::Path) -> LabResult<Campaign> {
        let text = std::fs::read_to_string(path)?;
        Campaign::from_json(&text)
    }

    /// Validation des champs génériques (les paramètres propres aux modulations sont validés
    /// par le registre de modulations).
    pub fn validate(&self) -> LabResult<()> {
        if self.format != CAMPAIGN_FORMAT {
            return Err(LabError::Campaign(format!(
                "format « {} », attendu « {CAMPAIGN_FORMAT} »",
                self.format
            )));
        }
        if self.conditions.is_empty() {
            return Err(LabError::Campaign("aucune condition".into()));
        }
        if self.conditions.len() > usize::from(u16::MAX) {
            return Err(LabError::Campaign("trop de conditions".into()));
        }
        for (i, c) in self.conditions.iter().enumerate() {
            c.validate(i)?;
        }
        if let Some(d) = &self.display {
            if d.width == 0 || d.height == 0 || !(d.refresh_hz > 1.0 && d.refresh_hz < 1000.0) {
                return Err(LabError::Campaign(format!("écran {d:?} invalide")));
            }
        }
        Ok(())
    }

    /// Étiquette 32 bits écrite dans chaque image (FORMAT.md §1) : CRC32C de la sérialisation
    /// canonique ([`Campaign::canonical_bytes`]) de tout ce qui détermine les images et la
    /// vérité terrain : version du format lab-frame, nom, graine, conditions complètes
    /// (paramètres des greffons compris). Modifier une condition sans renommer la campagne change
    /// donc l'étiquette : les captures filmées avec l'ancienne version deviennent « étrangères »
    /// au lieu d'être analysées contre une fausse vérité terrain.
    pub fn tag(&self) -> u32 {
        vq_wire::crc32c(&self.canonical_bytes())
    }

    /// Sérialisation canonique couverte par l'étiquette : JSON compact, clés d'objet triées
    /// (récursivement, `params` compris), valeurs par défaut explicites, sans `notes` ni
    /// `display` (texte libre et écran par défaut, sans effet sur le contenu des images ; la
    /// résolution et la cadence réelles sont écrites dans chaque en-tête).
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let conditions =
            serde_json::to_value(&self.conditions).expect("conditions sérialisables en JSON");
        let v = serde_json::json!({
            "lab_frame_version": crate::layout::LAB_FRAME_VERSION,
            "format": self.format,
            "name": self.name,
            "seed": self.seed,
            "conditions": conditions,
        });
        let mut out = String::new();
        write_canonical(&v, &mut out);
        out.into_bytes()
    }

    /// Ordonnancement pour une cadence d'écran.
    pub fn schedule(&self, refresh_hz: f64) -> Schedule {
        Schedule::new(self, refresh_hz)
    }
}

/// JSON compact à clés triées (indépendant de l'ordre des clés du fichier et des options de
/// `serde_json`).
fn write_canonical(v: &serde_json::Value, out: &mut String) {
    use serde_json::Value;
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            out.push('{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String((*k).clone()).to_string());
                out.push(':');
                write_canonical(&m[k.as_str()], out);
            }
            out.push('}');
        }
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(x, out);
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// Ordonnancement : nombre d'états de chaque condition et position de campagne.
///
/// La « position » d'un état est son rang dans la campagne (0..total) ; l'émetteur boucle sur
/// la campagne et la position recommence à 0. La règle temporelle porte `gray(position mod 64)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Schedule {
    /// Cadence utilisée (Hz).
    pub refresh_hz: f64,
    /// États par condition.
    pub states: Vec<u32>,
    /// Tenue (rafraîchissements) par condition.
    pub holds: Vec<u32>,
    /// Position du premier état de chaque condition.
    pub offsets: Vec<u64>,
    /// Nombre total d'états.
    pub total: u64,
    /// Rafraîchissement de début de chaque condition.
    pub refresh_offsets: Vec<u64>,
    /// Nombre total de rafraîchissements d'un tour de campagne.
    pub total_refreshes: u64,
}

impl Schedule {
    /// Ordonnancement de `c` à la cadence `refresh_hz`.
    pub fn new(c: &Campaign, refresh_hz: f64) -> Schedule {
        let mut states = Vec::new();
        let mut holds = Vec::new();
        let mut offsets = Vec::new();
        let mut refresh_offsets = Vec::new();
        let mut total = 0u64;
        let mut total_refreshes = 0u64;
        for cond in &c.conditions {
            let n = cond.state_count(refresh_hz);
            offsets.push(total);
            refresh_offsets.push(total_refreshes);
            states.push(n);
            holds.push(cond.hold);
            total += u64::from(n);
            total_refreshes += u64::from(n) * u64::from(cond.hold);
        }
        Schedule {
            refresh_hz,
            states,
            holds,
            offsets,
            total,
            refresh_offsets,
            total_refreshes,
        }
    }

    /// Position de campagne de (condition, état).
    pub fn position(&self, cond: u16, state: u32) -> Option<u64> {
        let c = usize::from(cond);
        if c >= self.states.len() || state >= self.states[c] {
            return None;
        }
        Some(self.offsets[c] + u64::from(state))
    }

    /// (condition, état) à une position (modulo le tour de campagne).
    pub fn locate(&self, pos: u64) -> (u16, u32) {
        let p = pos % self.total.max(1);
        let c = match self.offsets.binary_search(&p) {
            Ok(i) => {
                // Plusieurs conditions ne peuvent pas partager un offset (≥ 1 état chacune).
                i
            }
            Err(i) => i - 1,
        };
        (c as u16, (p - self.offsets[c]) as u32)
    }

    /// (condition, état) affiché pendant le rafraîchissement `k` (compté depuis le début du
    /// premier tour ; l'émetteur boucle).
    pub fn at_refresh(&self, k: u64) -> (u16, u32) {
        let r = k % self.total_refreshes.max(1);
        let c = match self.refresh_offsets.binary_search(&r) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        let within = r - self.refresh_offsets[c];
        (c as u16, (within / u64::from(self.holds[c].max(1))) as u32)
    }

    /// Écart signé le plus court de `a` vers `b` sur le cycle de campagne.
    pub fn cyclic_delta(&self, a: u64, b: u64) -> i64 {
        let t = self.total.max(1) as i64;
        let d = (b as i64 - a as i64).rem_euclid(t);
        if d > t / 2 {
            d - t
        } else {
            d
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> &'static str {
        r#"{
          "format": "vqlab-campaign-1", "name": "essai", "seed": 7,
          "conditions": [
            {"label": "bin4", "modulation": "binary", "cell_px": 4, "hold": 2, "duration_s": 1.0},
            {"label": "pam4", "modulation": "pam", "cell_px": 3, "levels": 4, "hold": 4,
             "duration_s": 0.5, "coding": {"mode": "coded", "rs_n": 255, "rs_k": 223}}
          ]
        }"#
    }

    #[test]
    fn parse_and_schedule() {
        let c = Campaign::from_json(sample()).unwrap();
        assert_eq!(c.conditions[0].pilot_spacing, 8);
        let s = c.schedule(60.0);
        assert_eq!(s.states, vec![30, 8]);
        assert_eq!(s.total, 38);
        assert_eq!(s.position(1, 3), Some(33));
        assert_eq!(s.locate(33), (1, 3));
        assert_eq!(s.locate(38 + 2), (0, 2));
        assert_eq!(s.total_refreshes, 60 + 32);
        assert_eq!(s.at_refresh(0), (0, 0));
        assert_eq!(s.at_refresh(59), (0, 29));
        assert_eq!(s.at_refresh(60), (1, 0));
        assert_eq!(s.at_refresh(63), (1, 0));
        assert_eq!(s.at_refresh(64), (1, 1));
        assert_eq!(s.at_refresh(92), (0, 0));
        assert_eq!(s.cyclic_delta(37, 1), 2);
        assert_eq!(s.cyclic_delta(1, 37), -2);
        // 74,973 Hz : ⌈1 × 74,973 / 2⌉ = 38 états.
        assert_eq!(c.conditions[0].state_count(74.973), 38);
    }

    #[test]
    fn rejects_invalid_conditions() {
        for (from, to, why) in [
            (r#""cell_px": 4"#, r#""cell_px": 0"#, "cell_px 0"),
            (r#""cell_px": 4"#, r#""cell_px": 17"#, "cell_px 17"),
            (r#""cell_px": 4"#, r#""cell_px": 2.5"#, "cell_px non entier"),
            (r#""hold": 2"#, r#""hold": 0"#, "hold 0"),
            (
                r#""duration_s": 1.0"#,
                r#""duration_s": -1.0"#,
                "durée négative",
            ),
        ] {
            let text = sample().replacen(from, to, 1);
            assert_ne!(text, sample());
            assert!(Campaign::from_json(&text).is_err(), "{why} accepté");
        }
        let unknown = sample().replacen(r#""seed": 7"#, r#""seed": 7, "bogus": 1"#, 1);
        assert!(Campaign::from_json(&unknown).is_err());
        let badrs = sample().replacen("223", "255", 1);
        assert!(Campaign::from_json(&badrs).is_err());
    }

    #[test]
    fn tag_depends_on_seed_and_name() {
        let a = Campaign::from_json(sample()).unwrap();
        let mut b = a.clone();
        b.seed = 8;
        let mut c = a.clone();
        c.name = "autre".into();
        assert_ne!(a.tag(), b.tag());
        assert_ne!(a.tag(), c.tag());
        assert_eq!(a.tag(), Campaign::from_json(sample()).unwrap().tag());
    }

    #[test]
    fn tag_covers_every_condition_field_but_not_notes() {
        // Défaut de relecture : modifier une condition sans renommer la campagne laissait
        // l'étiquette inchangée, et une ancienne capture était analysée contre une fausse vérité.
        let a = Campaign::from_json(sample()).unwrap();
        let mut variants = Vec::new();
        let mut v = a.clone();
        v.conditions[1].levels = Some(8);
        variants.push(("levels", v));
        let mut v = a.clone();
        v.conditions[0].level_range = [16, 240];
        variants.push(("level_range", v));
        let mut v = a.clone();
        v.conditions[1].coding = Coding::Coded {
            rs_n: 255,
            rs_k: 191,
            interleave: false,
        };
        variants.push(("coding", v));
        let mut v = a.clone();
        v.conditions[0].params = serde_json::json!({"depth": 2});
        variants.push(("params", v));
        let mut v = a.clone();
        v.conditions[0].hold = 3;
        variants.push(("hold", v));
        let mut v = a.clone();
        v.conditions.swap(0, 1);
        variants.push(("ordre", v));
        for (why, v) in variants {
            assert_ne!(a.tag(), v.tag(), "{why} ignoré par l'étiquette");
        }
        // Valeurs par défaut explicites ou omises, ordre des clés, notes : même étiquette.
        let explicit = sample()
            .replacen(
                r#""hold": 2,"#,
                r#""hold": 2, "pilot_spacing": 8, "level_range": [0, 255],"#,
                1,
            )
            .replacen(r#""seed": 7,"#, r#""seed": 7, "notes": "x","#, 1);
        assert_ne!(explicit, sample());
        assert_eq!(a.tag(), Campaign::from_json(&explicit).unwrap().tag());
        let mut p1 = a.clone();
        p1.conditions[0].params = serde_json::json!({"a": 1, "b": [1.5, 2]});
        let mut p2 = a.clone();
        p2.conditions[0].params = serde_json::from_str(r#"{"b": [1.5, 2], "a": 1}"#).unwrap();
        assert_eq!(p1.tag(), p2.tag());
    }
}
