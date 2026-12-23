//! Voie courte des petits contenus (ADR 0022) face à une émission hostile : le nombre d'essais de
//! décodage reste borné entre deux purges du bloc, quel que soit ce qui les déclenche.
//!
//! L'ancien récepteur n'essaie rien avant K symboles : tout essai compté ici est un travail que la
//! voie courte ajoute. Un cycle de purge demande au moins K symboles neufs stockés.

mod common;

use common::{random_bytes, Tx};
use vq_rx::{ChunkState, Limits, MemoryStorage, Receiver};
use vq_wire::ManifestV1;

/// Essais de la voie courte au plus entre deux purges : 15 lancements de 12 essais (ADR 0022, § 1).
const PLAFOND: u64 = 180;

fn neuf() -> Receiver {
    Receiver::with_storage(Box::new(MemoryStorage::new()), Limits::default()).expect("récepteur")
}

fn accord(rx: &mut Receiver, tag: [u8; 8], octets: &[u8; 256]) {
    rx.ingest_manifest(tag, octets);
    let m = rx.pending_manifest().expect("manifeste");
    rx.confirm(m.manifest_id).expect("accord");
}

/// Émission d'un texte de 55 octets et manifeste qui annonce une racine fausse.
fn texte(dir: &std::path::Path) -> (Tx, ManifestV1) {
    let tx = Tx::from_bytes(dir, "h.bin", &random_bytes(55, 2));
    let menteur =
        ManifestV1::new(55, tx.manifest.file_sha256, [0x42; 32], "h.bin").expect("manifeste");
    (tx, menteur)
}

/// Les `n` premières réparations qui ne disent rien du seul symbole utile (coefficient nul).
fn muettes(tx: &mut Tx, n: usize) -> Vec<u32> {
    (1024..)
        .filter(|&esi| tx.symbol(0, esi) == [0; 256])
        .take(n)
        .collect()
}

/// Remet `s` à la session et avance d'un `poll`.
fn donner(rx: &mut Receiver, tag: [u8; 8], esi: u32, s: &[u8; 256]) {
    rx.ingest_symbol(tag, 0, esi, s);
    rx.poll().expect("poll");
}

/// Fait changer sans cesse la version retenue d'un symbole, par des doublons qui ne sont pas stockés.
fn disputer(rx: &mut Receiver, tag: [u8; 8], esi: u32, a: &[u8; 256], n: u32) {
    let mut b = *a;
    b[0] ^= 1;
    for s in [a, &b, a] {
        donner(rx, tag, esi, s);
    }
    for i in 0..n {
        donner(rx, tag, esi, if i % 2 == 0 { a } else { &b });
    }
}

fn borne(rx: &Receiver, qui: &str) {
    let (c, purges) = (rx.short_path_counters(), rx.counters().quarantine_purges);
    println!("{qui} : {} essais, {purges} purge(s), {c:?}", c.attempts);
    assert!(
        c.attempts <= PLAFOND * (purges + 1),
        "{qui} : {} essais de la voie courte pour {purges} purge(s)",
        c.attempts
    );
}

/// Manifeste menteur, deux versions d'un symbole qui se disputent le vote : chaque doublon change la
/// version retenue, rien n'est stocké, K n'est jamais atteint.
#[test]
fn dispute_de_votes_apres_un_echec_de_preuve() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (mut tx, menteur) = texte(dir.path());
    let tag = menteur.tag();
    let mut rx = neuf();
    accord(&mut rx, tag, &menteur.to_bytes());
    for esi in 2000..2014 {
        let s = tx.symbol(0, esi);
        donner(&mut rx, tag, esi, &s);
    }
    let a = tx.symbol(0, 9000);
    disputer(&mut rx, tag, 9000, &a, 400);
    borne(&rx, "votes, preuve fausse");
    assert_eq!(rx.chunk_counts().verified, 0);
}

/// Même dispute quand l'échec est un manque de rang : l'attente n'est pas celle d'une vérification.
#[test]
fn dispute_de_votes_sans_rang() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (mut tx, _) = texte(dir.path());
    let (tag, octets) = (tx.tag, tx.bytes);
    let m = muettes(&mut tx, 8);
    let mut rx = neuf();
    accord(&mut rx, tag, &octets);
    for &esi in &m[..7] {
        donner(&mut rx, tag, esi, &[0; 256]);
    }
    disputer(&mut rx, tag, m[7], &[0; 256], 600);
    borne(&rx, "votes, rang insuffisant");
}

/// Réparations vraies et inutiles : un manque de rang n'attend qu'un symbole. La voie se ferme au
/// plafond ; les règles ordinaires livrent ensuite le bon fichier.
#[test]
fn reparations_muettes_jusqu_a_k() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (mut tx, _) = texte(dir.path());
    let (tag, octets) = (tx.tag, tx.bytes);
    let mut rx = neuf();
    accord(&mut rx, tag, &octets);
    for esi in muettes(&mut tx, 1000) {
        donner(&mut rx, tag, esi, &[0; 256]);
    }
    borne(&rx, "réparations muettes");
    let mut n = 0;
    while rx.chunk_state(0) != Some(ChunkState::Verified) {
        let s = tx.symbol(0, n);
        donner(&mut rx, tag, n, &s);
        n += 1;
        assert!(n <= 1024, "les sources suffisent toujours");
    }
    rx.finalize().expect("fichier publié");
}

/// Symboles neufs seulement, trois cycles de purge : la voie se réarme et reste bornée par cycle.
#[test]
fn symboles_neufs_sur_trois_cycles() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (mut tx, menteur) = texte(dir.path());
    let tag = menteur.tag();
    let mut rx = neuf();
    accord(&mut rx, tag, &menteur.to_bytes());
    let mut esi = 100_000;
    while rx.counters().quarantine_purges < 3 {
        let s = tx.symbol(0, esi);
        donner(&mut rx, tag, esi, &s);
        esi += 1;
        assert!(esi < 110_000, "trois purges attendues");
    }
    borne(&rx, "symboles neufs");
    // Plus que deux plafonds : le compte repart bien de zéro à chaque purge.
    assert!(rx.short_path_counters().attempts > 2 * PLAFOND);
}

/// Lancements abandonnés après relecture, faute de symbole utile : entre deux `poll`, le vote est
/// tranché puis de nouveau disputé. Aucun essai n'est fait, mais chaque relecture compte au plafond :
/// la voie se ferme, et le symbole honnête qui suit ne la rouvre pas.
#[test]
fn relectures_sans_suite_comptees() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (mut tx, _) = texte(dir.path());
    let (tag, octets) = (tx.tag, tx.bytes);
    let mut rx = neuf();
    accord(&mut rx, tag, &octets);
    let (mut a, mut b) = (tx.symbol(0, 9000), tx.symbol(0, 9000));
    a[0] ^= 1;
    b[0] ^= 2;
    for s in [&a, &b, &a] {
        rx.ingest_symbol(tag, 0, 9000, s);
    }
    for _ in 0..PLAFOND {
        rx.ingest_symbol(tag, 0, 9000, &a);
        rx.ingest_symbol(tag, 0, 9000, &b);
        rx.poll().expect("poll");
    }
    let s = tx.symbol(0, 9100);
    donner(&mut rx, tag, 9100, &s);
    assert_eq!(rx.short_path_counters().jobs, 0);
    assert_eq!(rx.chunk_counts().verified, 0);
}
