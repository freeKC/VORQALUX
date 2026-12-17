//! `vq-softfec` : blocs LDPC à décision souple pour le futur profil rapide (ADR 0011).
//!
//! Cette crate n'est branchée nulle part : P0 (RS(96,60) en décision dure) reste inchangé. Elle
//! fournit, prêts à être placés entre la couche physique (qui fournira un LLR par bit) et la
//! couche paquets :
//!
//! - [`LdpcCode`] : les codes IRA évalués par le labo (`research/lab/docs/CODES.md` §2.5, §4), même
//!   construction BIT À BIT (`LdpcCode::standard(n, num, den)`, n = 2 016 ou 16 128,
//!   rendements 1/4, 1/3, 1/2, 2/3, 3/4, 5/6, liste [`STANDARD_CODES`]) ;
//! - [`FloatMinSum`] : décodeur de référence en `f32`, mêmes décisions que le labo ;
//! - [`IntMinSum`] : décodeur du produit, entier (LLR `i8`, messages `i8`, a posteriori `i16`),
//!   identique bit à bit sur toute plateforme, mémoire de travail réutilisable ; un bloc
//!   ([`IntMinSum::decode`]) ou un lot de [`BATCH`] blocs décodés côte à côte et vectorisés par
//!   le compilateur ([`IntMinSum::decode_batch`], même résultat par bloc, débit par fil bien
//!   supérieur) ;
//! - [`BlockCodec`] : bloc complet = charge utile + CRC32C, encodage, brouillage par graine,
//!   décodage (seul ou par lots) qui ne rend une charge utile que si le syndrome est nul ET le
//!   CRC juste.
//!
//! Capacité utile d'un bloc ([`BlockCodec::payload_len`], `k/8 − 4` octets) :
//!
//! | Code | 1/4 | 1/3 | 1/2 | 2/3 | 3/4 | 5/6 |
//! |---|---|---|---|---|---|---|
//! | n = 2 016 | 59 | 80 | 122 | 164 | 185 | 206 |
//! | n = 16 128 | 500 | 668 | 1 004 | 1 340 | 1 508 | 1 676 |
//!
//! Codes FF1 à charge alignée décidés (ADR 0012 D4, [`FF1_CODES`], [`LdpcCode::ff1`]) :
//! LDPC(18720, 6240) 1/3, 776 o ; LDPC(16576, 8288) 1/2, 1 032 o ; LDPC(18088, 10336) 4/7,
//! 1 288 o ; et, décidé le 2026-12-03 (ADR 0012, « Décisions après le lot des hauts
//! rendements », sur REJEU coset), LDPC(18576, 12384) 2/3, 1 544 o (`8 + 256·m` octets :
//! en-tête de bloc FF1 puis `m` = 3, 4, 5, 6 symboles RaptorQ). Mêmes vecteurs de conformité
//! au labo (`tests/vectors/lab_ldpc_ff1_vectors.txt`, commande `vectors-ff1` de `labref`, pour
//! les identifiants 0 à 2 ; `lab_ldpc_ff1_hr_vectors.txt` pour l'identifiant 3) et vecteurs
//! figés du décodeur entier que les codes standard. Codes EXPÉRIMENTAUX de rendement élevé,
//! identifiants 4 à 6 (lot « hauts rendements », [`FF1_EXPERIMENTAL_CODES`]) :
//! LDPC(16512, 12384) 3/4, 1 544 o (`m` = 6) ; LDPC(18040, 14432) 4/5, 1 800 o (`m` = 7) ;
//! LDPC(19776, 16480) 5/6, 2 056 o (`m` = 8) ; vecteurs du labo dans
//! `tests/vectors/lab_ldpc_ff1_hr_vectors.txt` (commande `vectors-ff1-hr`, qui couvre les
//! identifiants 3 à 6). Ils ne sont décidés par aucun ADR : [`LdpcCode::ff1`] et
//! [`ff1_codes`] les refusent ; seuls les outils de labo, les bancs, les tests et l'option
//! explicite `--experimental-codes` les demandent ([`Ff1CodeSet::WithExperimental`],
//! [`LdpcCode::ff1_in`], [`ff1_codes_in`]). Ils ne sont compilés qu'avec la feature
//! `experimental`, active par défaut (règle DEP-6 de `docs/product/SDK_ARCHITECTURE.md` § 5,
//! étape MIG-9e) : sans elle, ni [`FF1_EXPERIMENTAL_CODES`], ni la variante
//! [`Ff1CodeSet::WithExperimental`], ni le module [`selftest`] (dont les vecteurs figés couvrent
//! ces codes) n'existent ; les codes décidés et leur comportement sont inchangés.
//!
//! # Échelle des LLR
//!
//! La couche physique fournit `ln P(t=0)/P(t=1)` multiplié par [`LLR_SCALE`] et arrondi, saturé
//! à ± 127 ([`quantize_llr`]). Le min-somme normalisé étant invariant par changement d'échelle,
//! une autre échelle reste décodable : elle ne change que la résolution des petits LLR et la
//! saturation des grands (choix de [`LLR_SCALE`] : `ADR 0011`, mesures du banc).
//!
//! # Vecteurs de conformité au labo
//!
//! `tests/vectors/lab_ldpc_vectors.txt` est PRODUIT PAR LE CODE DU LABO (`vq-lab-core`), au
//! moyen de la crate d'essai `crates/softfec/labref/` : un workspace à elle seule (ni membre du
//! workspace principal ni du labo), qui dépend par chemin de `vq-lab-core` et de cette crate.
//! Pour régénérer les vecteurs (aucune modification de `research/lab/` n'est nécessaire) :
//!
//! ```text
//! source tools/env.sh
//! cd crates/softfec/labref
//! cp ../../../research/lab/Cargo.lock .        # mêmes versions que le labo, résolution hors ligne
//! CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/softfec-scratch \
//!     cargo run --release --offline -- vectors ../tests/vectors/lab_ldpc_vectors.txt
//! rm Cargo.lock                       # non versionné
//! git diff --stat ../tests/vectors    # vide tant que ni le labo ni la formule n'ont changé
//! ```
//!
//! Le fichier contient, pour chaque code standard : l'empreinte SHA-256 de la liste d'arêtes de
//! `H`, deux mots de code de charges pseudo-aléatoires, et l'issue du `MinSum` du labo
//! (convergence, itérations, empreinte des décisions) sur trois blocs de LLR portables du mot
//! nul ([`awgn::portable_zero_word_llr`]) et sur trois mots de code NON nuls dont les LLR
//! portent des valeurs spéciales injectées (NaN, ± inf, ± 0, ± 1e30, 1e-30). La même crate
//! mesure le débit du décodeur du labo, entrelacé avec ceux de cette crate, avec le rapport au
//! labo passe par passe : `cargo run --release --offline -- speed <csv> [--n N]`.
//!
//! Les vecteurs figés du décodeur entier (`tests/vectors/int_decoder_vectors.txt`) sont produits
//! par cette crate : `cargo test -p vq-softfec --test int_vectors -- --ignored regenerate`. Ils
//! figent l'ENTRÉE (σ en bits, graine) autant que la sortie : leur vérification n'appelle aucune
//! fonction de la bibliothèque mathématique de la plateforme (voir [`selftest`]).

#![forbid(unsafe_code)]

pub mod awgn;
pub mod block;
pub mod code;
pub mod float;
pub mod int;
pub mod prng;
// Vecteurs figés du décodeur entier : le fichier figé couvre aussi les codes expérimentaux 4 à 6
// (lignes ajoutées à la fin), d'où la feature `experimental` (DEP-6, MIG-9e).
#[cfg(feature = "experimental")]
pub mod selftest;

pub use block::{
    BlockBatchScratch, BlockCodec, BlockScratch, DecodeError, DecodeReport, EncodeError,
};
#[cfg(feature = "experimental")]
pub use code::FF1_EXPERIMENTAL_CODES;
pub use code::{
    ff1_symbols_per_block, BuildError, Ff1CodeSet, LdpcCode, FF1_CODES, STANDARD_CODES,
};
pub use float::{FloatMinSum, FloatScratch, Outcome};
pub use int::{BatchScratch, IntMinSum, IntScratch, BATCH};

/// Échelle recommandée des LLR d'entrée : pas de quantification par népère (1 pas = 1/8 de
/// népère, saturation à ± 15,9 népères). Choisie sur la graine de réglage du banc
/// (`softfec_bench tune`, SYNTHÉTIQUE, BI-AWGN, 12 codes aux seuils du labo) parmi 2, 3, 4, 6, 8 :
/// blocs faux cumulés 652 / 283 / 268 / 245 / 238, contre 244 pour le décodeur flottant.
pub const LLR_SCALE: f32 = 8.0;

/// Longueur d'entrée fausse pour un décodeur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("longueur invalide : {got} au lieu de {expected}")]
pub struct LengthError {
    /// Longueur attendue (`n`).
    pub expected: usize,
    /// Longueur reçue.
    pub got: usize,
}

/// Quantifie un LLR flottant à l'échelle `scale` : `round(llr · scale)` saturé à ± 127, `NaN`
/// → 0. Fonction de la couche physique, hors de la boucle de décodage.
#[inline]
pub fn quantize_llr(llr: f32, scale: f32) -> i8 {
    let v = (llr * scale).round();
    if v.is_nan() {
        0
    } else {
        v.clamp(-127.0, 127.0) as i8
    }
}

/// Quantifie une suite de LLR (voir [`quantize_llr`]) dans `out` (même longueur, sinon rien
/// n'est écrit et `false` est rendu).
pub fn quantize_llrs(llr: &[f32], scale: f32, out: &mut [i8]) -> bool {
    if llr.len() != out.len() {
        return false;
    }
    for (o, &x) in out.iter_mut().zip(llr) {
        *o = quantize_llr(x, scale);
    }
    true
}

/// Les douze codes standard construits (ordre de [`STANDARD_CODES`]).
pub fn standard_codes() -> Vec<LdpcCode> {
    STANDARD_CODES
        .iter()
        .filter_map(|&(n, a, b)| LdpcCode::standard(n, a, b).ok())
        .collect()
}

/// Les codes FF1 décidés construits (ordre de [`FF1_CODES`], identifiants 0, 1, 2, 3).
pub fn ff1_codes() -> Vec<LdpcCode> {
    ff1_codes_in(Ff1CodeSet::Decided)
}

/// Les codes FF1 du jeu `set` construits, dans l'ordre des identifiants (0 à 3, puis 4 à 6
/// avec [`Ff1CodeSet::WithExperimental`]).
pub fn ff1_codes_in(set: Ff1CodeSet) -> Vec<LdpcCode> {
    set.entries()
        .filter_map(|(id, ..)| LdpcCode::ff1_in(id, set))
        .collect()
}
