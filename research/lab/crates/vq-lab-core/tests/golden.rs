//! Vecteurs dorés de reproductibilité (FORMAT.md §2.1) : « mêmes graines = mêmes images ».
//!
//! Les vecteurs du générateur (`prng::tests`) ne suffisent pas : une modification du rendu, de
//! l'ordre des symboles, du treillis de pilotes, du mode codé ou de l'en-tête garderait les autres
//! tests verts tout en rendant inanalysables les captures déjà filmées. Ce test fige, pour chaque
//! condition de la campagne `exemple-minimal` (copie figée ci-dessous) à 1280 × 800 et 60 Hz, le
//! CRC32C des symboles de vérité terrain, du plan de cellules et de l'image rendue, ainsi qu'un
//! mot de code RS, un en-tête, les niveaux des pilotes et l'étiquette de campagne.
//!
//! Toute modification intentionnelle d'un de ces éléments impose une nouvelle version du format
//! lab-frame (`LAB_FRAME_VERSION`, qui entre dans l'étiquette) et la mise à jour conjointe de ce
//! test et de FORMAT.md §2.1.

use vq_lab_core::campaign::Campaign;
use vq_lab_core::layout::LAB_FRAME_VERSION;
use vq_lab_core::modulation::ModulationRegistry;
use vq_lab_core::render::{CondKind, FrameRenderer};

/// Copie figée de `research/lab/campaigns/exemple_minimal.json` (le fichier de campagne peut évoluer, pas
/// ces vecteurs).
const CAMPAIGN: &str = r#"{
  "format": "vqlab-campaign-1",
  "name": "exemple-minimal",
  "seed": 20261202,
  "conditions": [
    {"label": "aplats-9", "modulation": "flat", "levels": 9, "level_space": "linear", "cell_px": 8, "hold": 4, "duration_s": 0.6},
    {"label": "damier-c2", "modulation": "checker", "cell_px": 2, "hold": 4, "duration_s": 0.3},
    {"label": "binaire-c4", "modulation": "binary", "cell_px": 4, "hold": 4, "duration_s": 1.0},
    {"label": "pam4-c4", "modulation": "pam", "levels": 4, "cell_px": 4, "hold": 4, "duration_s": 1.0},
    {"label": "binaire-c4-rs", "modulation": "binary", "cell_px": 4, "hold": 4, "duration_s": 1.0,
     "coding": {"mode": "coded", "rs_n": 255, "rs_k": 223}},
    {"label": "echelon-t2", "modulation": "temporal_step", "cell_px": 16, "hold": 2, "duration_s": 0.5}
  ]
}"#;

/// Modulations hiérarchiques (ordre des symboles par étage, amplitudes, mode codé) : figées à
/// part, la campagne `exemple-minimal` n'en contient pas.
const HAAR: &str = r#"{
  "format": "vqlab-campaign-1",
  "name": "vecteurs-haar",
  "seed": 2026120301,
  "conditions": [
    {"label": "p0-c2", "modulation": "haar_p0", "levels": 8, "level_space": "linear", "cell_px": 2, "hold": 4, "duration_s": 0.1},
    {"label": "p1d3-c1", "modulation": "haar_p1", "levels": 8, "level_space": "linear", "cell_px": 1, "hold": 4, "duration_s": 0.1,
     "params": {"depth": 3}},
    {"label": "p1d2-c2-rs", "modulation": "haar_p1", "levels": 8, "level_space": "linear", "cell_px": 2, "hold": 4, "duration_s": 0.1,
     "coding": {"mode": "coded", "rs_n": 255, "rs_k": 191}}
  ]
}"#;

const STATE: u32 = 1;

fn crc(b: &[u8]) -> u32 {
    vq_wire::crc32c(b)
}

/// (nom, valeur) de tous les vecteurs, dans l'ordre de FORMAT.md §2.1.
fn vectors() -> Vec<(String, u32)> {
    let c = Campaign::from_json(CAMPAIGN).unwrap();
    let r = FrameRenderer::new(&c, &ModulationRegistry::default(), 1280, 800, 60.0).unwrap();
    let mut out = vec![
        (
            "lab_frame_version".to_string(),
            u32::from(LAB_FRAME_VERSION),
        ),
        ("tag".to_string(), c.tag()),
    ];
    for (i, cond) in c.conditions.iter().enumerate() {
        let ci = i as u16;
        let syms: Vec<u8> = r
            .symbols(ci, STATE)
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        let plane: Vec<u8> = r.cell_plane(ci, STATE).rgb.concat();
        let gray = r.render_gray(ci, STATE).unwrap();
        out.push((format!("{}:symbols", cond.label), crc(&syms)));
        out.push((format!("{}:cell_plane", cond.label), crc(&plane)));
        out.push((format!("{}:render_gray", cond.label), crc(&gray)));
    }
    out.push((
        "binaire-c4-rs:header".to_string(),
        crc(&r.header(4, STATE).encode()),
    ));
    let CondKind::Data {
        coded: Some(plan), ..
    } = &r.plans[4].kind
    else {
        panic!("binaire-c4-rs doit être codée");
    };
    out.push((
        "binaire-c4-rs:codeword(0)".to_string(),
        crc(&plan.codeword(c.seed, 4, STATE, 0)),
    ));
    let pilots: Vec<u8> = (0..9)
        .map(|idx| r.pilot_level(3, STATE, idx, 0) as u8)
        .collect();
    // Niveaux des pilotes 0..8 en base 4, pilote 0 en tête (lisibles dans FORMAT.md).
    out.push((
        "pam4-c4:pilot_levels(0..9) base 4".to_string(),
        pilots.iter().fold(0u32, |a, &l| (a << 2) | u32::from(l)),
    ));
    let h = Campaign::from_json(HAAR).unwrap();
    let rh = FrameRenderer::new(&h, &ModulationRegistry::default(), 1280, 800, 60.0).unwrap();
    out.push(("haar:tag".to_string(), h.tag()));
    for (i, cond) in h.conditions.iter().enumerate() {
        let ci = i as u16;
        let syms: Vec<u8> = rh
            .symbols(ci, STATE)
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        out.push((format!("{}:symbols", cond.label), crc(&syms)));
        out.push((
            format!("{}:cell_plane", cond.label),
            crc(&rh.cell_plane(ci, STATE).rgb.concat()),
        ));
        out.push((
            format!("{}:render_gray", cond.label),
            crc(&rh.render_gray(ci, STATE).unwrap()),
        ));
    }
    out
}

/// Valeurs calculées une fois par cette implémentation (format lab-frame 2) et recopiées dans
/// FORMAT.md §2.1.
const FROZEN: &[(&str, u32)] = &[
    ("lab_frame_version", 0x00000002),
    ("tag", 0xF25D473B),
    ("aplats-9:symbols", 0x00000000),
    ("aplats-9:cell_plane", 0xBB36C8D3),
    ("aplats-9:render_gray", 0xB0E50671),
    ("damier-c2:symbols", 0x00000000),
    ("damier-c2:cell_plane", 0x41345BDB),
    ("damier-c2:render_gray", 0xD0BF387A),
    ("binaire-c4:symbols", 0x48953D50),
    ("binaire-c4:cell_plane", 0x4317EEFB),
    ("binaire-c4:render_gray", 0x6019E8EC),
    ("pam4-c4:symbols", 0x8929EF41),
    ("pam4-c4:cell_plane", 0x8CEA7C83),
    ("pam4-c4:render_gray", 0xCDF4B6F4),
    ("binaire-c4-rs:symbols", 0xDDA9B6FF),
    ("binaire-c4-rs:cell_plane", 0x6627D16F),
    ("binaire-c4-rs:render_gray", 0x4140D286),
    ("echelon-t2:symbols", 0x00000000),
    ("echelon-t2:cell_plane", 0xE24F1F03),
    ("echelon-t2:render_gray", 0x6C5EE071),
    ("binaire-c4-rs:header", 0x6B505EF6),
    ("binaire-c4-rs:codeword(0)", 0x1B743FC6),
    ("pam4-c4:pilot_levels(0..9) base 4", 0x000323DD),
    ("haar:tag", 0xCD41910E),
    ("p0-c2:symbols", 0xBB87CF53),
    ("p0-c2:cell_plane", 0x4F31732A),
    ("p0-c2:render_gray", 0x2EDD283F),
    ("p1d3-c1:symbols", 0xF09FA5B4),
    ("p1d3-c1:cell_plane", 0x338809A1),
    ("p1d3-c1:render_gray", 0x6D9E3D99),
    ("p1d2-c2-rs:symbols", 0xDCEA955A),
    ("p1d2-c2-rs:cell_plane", 0xC8C25EF7),
    ("p1d2-c2-rs:render_gray", 0x9827E23B),
];

#[test]
fn golden_vectors_are_frozen() {
    let got = vectors();
    let listing: String = got
        .iter()
        .map(|(k, v)| format!("    (\"{k}\", 0x{v:08X}),\n"))
        .collect();
    assert_eq!(got.len(), FROZEN.len(), "vecteurs calculés :\n{listing}");
    for ((k, v), (fk, fv)) in got.iter().zip(FROZEN) {
        assert_eq!(k, fk, "vecteurs calculés :\n{listing}");
        assert_eq!(
            v, fv,
            "{k} : 0x{v:08X} au lieu de 0x{fv:08X} - rendu ou vérité terrain modifiés ; \
             vecteurs calculés :\n{listing}"
        );
    }
}
