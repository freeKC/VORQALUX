//! `vq-ff1` : format FF1 (ADR 0012) et rendu d'un état, hors E/S. Étape MIG-4 de
//! `docs/product/SDK_ARCHITECTURE.md` § 17 : modules de format sortis de `vq-fast`, déplacés à
//! l'identique ; `vq-fast` (réception FF1) les réexporte sous leurs anciens chemins
//! (`vq_fast::ff1::…`, `vq_fast::layout`, `vq_fast::header`, `vq_fast::interleave`,
//! `vq_fast::labgen`). La spécification normative est `research/reports/FF1_L3_format.md` (§2).
//!
//! | Module | Contenu |
//! |---|---|
//! | [`geometry`] | réglages annoncés (`L`, `H`, `M`, `c`, code), validation bornée, géométrie dérivée : zone de données, blocs par état, bourrage, permutation π (partagée), cache des géométries d'une session |
//! | [`banner`] | bandeau de 20 octets (version 0xF1) + CRC32C + RS(32, 24), ancré à `x = 10M` ; clé de session |
//! | [`program`] | programme de types d'une session mêlée (révision FF1-H) : grammaire `--program`, validation, disposition, table `T` |
//! | [`packet`] | charge utile d'un bloc : en-tête de 8 octets + `m` symboles de 256 octets |
//! | [`decoded`] | vue d'un état décodé lue par l'ingestion du transport ([`DecodedStateView`], MIG-7b) |
//! | [`render`] | image luma d'un état (tampon réutilisable) |
//! | [`layout`] | géométrie de la trame lab-frame v2 (rectangles, grille des cellules, format d'une condition) |
//! | [`header`] | bandeau d'en-tête lab-frame v2 (CRC32C, RS(32, 24)), codage repris par le bandeau FF1 |
//! | [`interleave`] | permutation π des cellules d'un état |
//! | [`labgen`] | générateur public (pilotes, bourrage, flux) |
//! | `universal` | format du profil universel CANDIDAT (ADR 0023), sous identifiants d'essai ; feature `universal-candidate`, hors des features par défaut ; employé par aucun émetteur ni récepteur |
//!
//! Générateur (`FORMAT.md` §2) : les niveaux des pilotes, les bits de bourrage et la charge de
//! la mire sont tirés de `stream_key(étiquette_u64, GEN_COND, compteur, flux)` (flux 3, 4, 5) ;
//! `étiquette_u64` = les 8 octets de l'étiquette lus en gros-boutiste.
//!
//! Règle DEP-3 : depuis MIG-9a, le rendu ([`render`]) n'emploie `Instant::now` que sous la
//! feature `timing` et rayon que sous la feature `rayon` (toutes deux actives par défaut ; sans
//! elles, mêmes images, sur le fil appelant) ; il lit les motifs ArUco de `vq_p0::aruco` (crate
//! de format P0, depuis MIG-5 ; `vq-phy` avant).
//!
//! Règle DEP-6 : depuis MIG-9e, la feature `experimental` (active par défaut) porte les codes FF1
//! expérimentaux 4 à 6 (variante [`Ff1CodeSet::WithExperimental`] réexportée de `vq-softfec`) et
//! le profil P1 de `vq-p0` ; sans elle, seuls les codes décidés 0 à 3 existent, format et rendu
//! inchangés.

#![forbid(unsafe_code)]

pub mod banner;
pub mod decoded;
pub mod geometry;
pub mod header;
pub mod interleave;
pub mod labgen;
pub mod layout;
pub mod packet;
pub mod program;
pub mod render;
#[cfg(feature = "universal-candidate")]
pub mod universal;

use vq_softfec::prng::mix64;

pub use banner::{BannerError, Ff1Header, SessionKey};
pub use decoded::DecodedStateView;
pub use geometry::{
    Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1GeometryCache, Ff1Permutation, FormatError,
};
pub use packet::{BlockHeader, BlockKind, BlockView, PacketError};
pub use program::{Ff1Program, Ff1Type, ProgramError, MAX_TYPES};
pub use render::{render_state, Ff1Renderer, RenderError};

/// Octet de version du bandeau FF1 (lab-frame écrit 2 : aucune confusion).
pub const VERSION: u8 = 0xF1;
/// Identifiant du profil (ADR 0014 § 1 : FF1, EXPÉRIMENTAL HISTORIQUE), tel que l'annoncent les
/// sorties d'identité (`profile_details` de `vqrx_engine_info_json` et `vqtx_engine_info_json`).
pub const PROFILE_ID: &str = "FF1";
/// Révision du profil que lit et écrit ce code (ADR 0014 § 1 : FF1-H, « révision H de FF1 »,
/// sessions à types mêlés). La révision H n'a pas changé [`VERSION`] (ADR 0014, contexte,
/// point 2) : seul ce champ la distingue dans les sorties d'identité.
pub const PROFILE_REVISION: &str = "H";
/// Drapeau « mode mire » : charges publiques ([`mire_payload`]), aucun fichier, étiquette nulle.
pub const FLAG_MIRE: u8 = 0x01;
/// Drapeau « session à types mêlés » (ADR 0012, révision FF1-H § 2) : l'octet [7] de chaque
/// bandeau porte le type (cellule, code) de SON état ; la période du programme est dans les
/// bits 2-3 ([`FLAGS_PERIOD_MASK`]).
pub const FLAG_MIXED: u8 = 0x02;
/// Bits 2-3 des drapeaux : `v`, période du programme `p = 16 · 2^v`, `v` ∈ {0, 1, 2} (`v = 3`
/// refusé) ; à 0 si [`FLAG_MIXED`] est à 0.
pub const FLAGS_PERIOD_MASK: u8 = 0x0C;
/// Décalage des bits de période.
pub const FLAGS_PERIOD_SHIFT: u32 = 2;
/// Drapeaux définis en version 1 (les bits 4 à 7 sont écrits à 0 et refusés à la lecture ;
/// les combinaisons incohérentes des bits 0 à 3 aussi : [`flags_valid`]).
pub const FLAGS_KNOWN: u8 = FLAG_MIRE | FLAG_MIXED | FLAGS_PERIOD_MASK;

/// Drapeaux cohérents (révision FF1-H § 2) : aucun bit hors de [`FLAGS_KNOWN`] ; bits 2-3 à 0
/// sans [`FLAG_MIXED`] ; `v = 3` refusé ; mire et types mêlés jamais ensemble.
pub const fn flags_valid(flags: u8) -> bool {
    if flags & !FLAGS_KNOWN != 0 {
        return false;
    }
    let v = (flags & FLAGS_PERIOD_MASK) >> FLAGS_PERIOD_SHIFT;
    if flags & FLAG_MIXED == 0 {
        v == 0
    } else {
        v != 3 && flags & FLAG_MIRE == 0
    }
}

/// Période du programme annoncée par des drapeaux cohérents de session mêlée (16, 32 ou 64) ;
/// `None` pour une session à un type ou des drapeaux refusés.
pub const fn flags_period(flags: u8) -> Option<u32> {
    if !flags_valid(flags) || flags & FLAG_MIXED == 0 {
        return None;
    }
    Some(16 << ((flags & FLAGS_PERIOD_MASK) >> FLAGS_PERIOD_SHIFT))
}

/// Drapeaux d'une session mêlée de période `period` (16, 32 ou 64 ; `None` sinon).
pub const fn mixed_flags(period: u32) -> Option<u8> {
    let v: u8 = match period {
        16 => 0,
        32 => 1,
        64 => 2,
        _ => return None,
    };
    Some(FLAG_MIXED | (v << FLAGS_PERIOD_SHIFT))
}
/// Pas du treillis de pilotes (constante de FF1 v1, `FORMAT.md` §5.1).
pub const PILOT_SPACING: u32 = 8;
/// Codes sRGB des niveaux binaires (bit 0 = noir, bit 1 = blanc).
pub const LEVEL_CODES: [u8; 2] = [0, 255];
/// Rampe photométrique (haut et bas) : noir, niveau 0, niveau 1, blanc (`FORMAT.md` §4.3,
/// identique à une condition binaire du labo de plage `[0, 255]`).
pub const RAMP: [(u8, Option<u16>); 4] = [(0, None), (0, Some(0)), (255, Some(1)), (255, None)];
/// Champ « condition » du générateur pour FF1.
pub const GEN_COND: u16 = 0xF1;
/// Flux du générateur : niveaux des pilotes (comme lab-frame).
pub const STREAM_PILOT: u32 = labgen::STREAM_PILOT;
/// Flux du générateur : bits de bourrage connus.
pub const STREAM_PAD: u32 = 4;
/// Flux du générateur : octets de la charge publique du mode mire.
pub const STREAM_MIRE: u32 = 5;
/// Le compteur d'état est un `u32` : positions comparées modulo 2³².
pub const COUNTER_CYCLE: u64 = 1 << 32;
/// Cadence nominale (états par seconde, tenue 8 à 120 Hz, ADR 0012 D2) : prédiction de l'état
/// d'une image sans bandeau lisible tant que la pente compteur / horodatage n'est pas mesurée.
pub const NOMINAL_STATES_PER_S: f64 = 15.0;

/// Étiquette sur 64 bits (gros-boutiste).
#[inline]
pub fn tag_u64(tag: &[u8; 8]) -> u64 {
    u64::from_be_bytes(*tag)
}

/// Graine de brouillage du bloc `block` de l'état `counter` (ADR 0012 D3) :
/// `mix64(étiquette_u64 ⊕ mix64((compteur << 16) | bloc))`.
#[inline]
pub fn scramble_seed(tag: &[u8; 8], counter: u32, block: u16) -> u64 {
    mix64(tag_u64(tag) ^ mix64((u64::from(counter) << 16) | u64::from(block)))
}

/// Clé d'un flux du générateur pour l'état `counter`.
#[inline]
pub fn stream_key(tag: &[u8; 8], counter: u32, stream: u32) -> u64 {
    labgen::stream_key(tag_u64(tag), GEN_COND, counter, stream)
}

/// Niveaux (0 ou 1) des `count` pilotes de l'état `counter` (`FORMAT.md` §5.1, deux niveaux).
pub fn pilot_levels(tag: &[u8; 8], counter: u32, count: usize) -> Vec<u8> {
    labgen::pilot_levels(tag_u64(tag), GEN_COND, counter, count, 2)
}

/// Comme [`pilot_levels`], dans `out` (un niveau par pilote, `out.len()` pilotes), sans
/// allocation : niveau du pilote `idx` = `symbol_16(flux 3, 3·idx) mod 2`.
pub fn pilot_levels_into(tag: &[u8; 8], counter: u32, out: &mut [u8]) {
    let key = stream_key(tag, counter, STREAM_PILOT);
    for (i, v) in out.iter_mut().enumerate() {
        *v = (labgen::symbol(key, 3 * i as u64, 16) % 2) as u8;
    }
}

/// Bit de bourrage `k` de l'état de clé `key` (= [`stream_key`]`(…, STREAM_PAD)`).
#[inline]
pub fn pad_bit(key: u64, k: u64) -> u8 {
    labgen::symbol(key, k, 1) as u8
}

/// Charge publique du bloc `block` de l'état `counter` en mode mire (`len` octets) : un bloc de
/// bourrage bien formé (en-tête de type 2, ESI 0, champ chunk = compteur) dont les cases portent
/// le flux 5 du générateur (octet `i` des cases du bloc `b` = octet `b·(len − 8) + i` du flux,
/// `FORMAT.md` §2) : le récepteur la connaît et peut compter les erreurs ; le transport l'ignore.
pub fn mire_payload(tag: &[u8; 8], counter: u32, block: u16, len: usize) -> Vec<u8> {
    let mut out = vec![0u8; len];
    mire_payload_into(tag, counter, block, &mut out);
    out
}

/// Comme [`mire_payload`], dans `out` (`len = out.len()`), sans allocation.
pub fn mire_payload_into(tag: &[u8; 8], counter: u32, block: u16, out: &mut [u8]) {
    let key = stream_key(tag, counter, STREAM_MIRE);
    let body = out.len().saturating_sub(packet::BLOCK_HEADER_LEN);
    let base = u64::from(block) * body as u64;
    let head = packet::BlockHeader {
        kind: packet::BlockKind::Padding,
        first_esi: 0,
        chunk: counter,
    }
    .to_bytes();
    let h = head.len().min(out.len());
    out[..h].copy_from_slice(&head[..h]);
    for (i, b) in out[h..].iter_mut().enumerate() {
        let j = base + i as u64;
        *b = (vq_softfec::prng::word(key, j / 8) >> (8 * (j % 8))) as u8;
    }
}

/// Format de condition (connu du récepteur) d'une trame FF1 de cellule `cell_px`.
pub fn cond_format(cell_px: u32) -> crate::layout::CondFormat {
    crate::layout::CondFormat {
        binary: true,
        cell_px,
        pilot_spacing: PILOT_SPACING,
        level_codes: LEVEL_CODES.to_vec(),
        ramp: RAMP.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_and_streams_depend_on_every_input() {
        let t = *b"FF1-TEST";
        let s = scramble_seed(&t, 7, 3);
        assert_ne!(s, scramble_seed(&t, 7, 4));
        assert_ne!(s, scramble_seed(&t, 8, 3));
        assert_ne!(s, scramble_seed(&[0; 8], 7, 3));
        // Formule de l'ADR, écrite à la main.
        let tu = u64::from_be_bytes(t);
        assert_eq!(s, mix64(tu ^ mix64((7u64 << 16) | 3)));
        assert_ne!(
            stream_key(&t, 1, STREAM_PAD),
            stream_key(&t, 1, STREAM_PILOT)
        );
        let p = mire_payload(&[0; 8], 5, 2, packet::payload_len(3));
        assert_eq!(p.len(), 776);
        assert_eq!(p, mire_payload(&[0; 8], 5, 2, 776));
        assert_ne!(&p[8..], &mire_payload(&[0; 8], 6, 2, 776)[8..]);
        assert_ne!(&p[8..], &mire_payload(&[0; 8], 5, 3, 776)[8..]);
        let v = packet::BlockView::parse(&p, 3).unwrap();
        assert_eq!(v.header.kind, packet::BlockKind::Padding);
        assert_eq!(v.header.chunk, 5);
        let lv = pilot_levels(&t, 9, 1000);
        let ones = lv.iter().filter(|&&x| x == 1).count();
        assert!((400..600).contains(&ones), "{ones}");
        // Variantes sans allocation : mêmes valeurs.
        let mut buf = vec![7u8; 1000];
        pilot_levels_into(&t, 9, &mut buf);
        assert_eq!(buf, lv);
        let mut mb = vec![9u8; 776];
        mire_payload_into(&[0; 8], 5, 2, &mut mb);
        assert_eq!(mb, p);
        let mut short = [0u8; 5];
        mire_payload_into(&[0; 8], 5, 2, &mut short);
        assert_eq!(short[..], p[..5]);
    }

    /// Révision FF1-H § 2 : table exhaustive des 256 octets de drapeaux.
    #[test]
    fn flags_byte_is_checked_exhaustively() {
        let mut admitted = Vec::new();
        for f in 0..=255u8 {
            if flags_valid(f) {
                admitted.push(f);
            }
        }
        // 0 (FF1 à un type), mire, et les trois périodes d'une session mêlée sans mire.
        assert_eq!(admitted, vec![0x00, 0x01, 0x02, 0x06, 0x0A]);
        assert_eq!(flags_period(0x00), None);
        assert_eq!(flags_period(FLAG_MIRE), None);
        assert_eq!(flags_period(0x02), Some(16));
        assert_eq!(flags_period(0x06), Some(32));
        assert_eq!(flags_period(0x0A), Some(64));
        // v = 3, bits 2-3 sans bit 1, mire avec bit 1, bits 4 à 7 : refusés.
        for f in [0x0E, 0x04, 0x08, 0x0C, 0x03, 0x07, 0x12, 0x80, 0xF0] {
            assert!(!flags_valid(f), "{f:#04x}");
            assert_eq!(flags_period(f), None, "{f:#04x}");
        }
        for (p, f) in [(16, 0x02), (32, 0x06), (64, 0x0A)] {
            assert_eq!(mixed_flags(p), Some(f));
            assert_eq!(flags_period(f), Some(p));
        }
        for p in [0, 1, 8, 15, 17, 48, 128, u32::MAX] {
            assert_eq!(mixed_flags(p), None, "{p}");
        }
    }
}
