//! Progression exacte de la collecte (`Progress::symbols_needed`, `Progress::symbols_useful`) :
//! réception entrelacée sur tous les chunks, chunk vérifié, dernier chunk complété, fichier
//! d'un seul chunk, reprise depuis un magasin rouvert ; sur le système de fichiers et sur le
//! stockage en mémoire. En compilation de débogage, chaque instantané compare aussi la somme
//! tenue par transitions au parcours complet des chunks (assertion de `Receiver::snapshot`).

mod common;

use std::path::Path;

use common::{random_bytes, Tx};
use vq_rx::{ChunkState, Limits, MemoryStorage, Receiver};

/// Deux stockages : répertoire du système de fichiers, ou mémoire gardée par l'hôte.
enum Backing {
    Fs(std::path::PathBuf),
    Mem(MemoryStorage),
}

impl Backing {
    fn both(dir: &Path) -> [Backing; 2] {
        [
            Backing::Fs(dir.join("rx")),
            Backing::Mem(MemoryStorage::new()),
        ]
    }

    fn open(&self) -> Receiver {
        match self {
            Backing::Fs(root) => Receiver::open(root, Limits::default()).expect("open"),
            Backing::Mem(m) => {
                Receiver::with_storage(Box::new(m.clone()), Limits::default()).expect("open")
            }
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Backing::Fs(_) => "fs",
            Backing::Mem(_) => "mémoire",
        }
    }
}

/// Symboles des ESI `0..count` de chaque bloc, calculés bloc par bloc (un encodeur par bloc).
fn symbols(tx: &mut Tx, count: u32) -> Vec<Vec<[u8; 256]>> {
    (0..tx.c())
        .map(|b| (0..count).map(|e| tx.symbol(b, e)).collect())
        .collect()
}

fn counts(rx: &Receiver) -> (u64, u64) {
    let p = rx.snapshot();
    (p.symbols_needed, p.symbols_useful)
}

/// Trois chunks reçus en entrelacé (un symbole de chaque chunk à tour de rôle, comme le
/// carrousel) : les octets vérifiés restent à 0 alors que `symbols_useful` suit chaque symbole
/// nouveau ; doublons et symboles au-delà de K ne comptent pas ; un chunk vérifié compte K ; le
/// dernier chunk (plus court en octets) demande aussi K symboles ; tout vérifié : égalité.
#[test]
fn interleaved_reception_counts_each_new_symbol() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(3 * 262_144 - 1000, 41);
    let mut tx = Tx::from_bytes(dir.path(), "entrelace.bin", &data);
    let (c, k) = (tx.c(), tx.k());
    assert_eq!(c, 3);
    let syms = symbols(&mut tx, k + 2);
    for backing in Backing::both(dir.path()) {
        let who = backing.name();
        let mut rx = backing.open();
        assert_eq!(counts(&rx), (0, 0), "{who} : sans session");
        common::announce(&mut rx, &tx);
        let needed = u64::from(c) * u64::from(k);
        assert_eq!(counts(&rx), (needed, 0), "{who} : session ouverte");

        // K − 1 tours : aucun chunk complet, rien de vérifié.
        for e in 0..k - 1 {
            for b in 0..c {
                rx.ingest_symbol(tx.tag, b, e, &syms[b as usize][e as usize]);
            }
            if e % 128 == 0 || e == k - 2 {
                let p = rx.snapshot();
                assert_eq!(p.symbols_useful, 3 * u64::from(e + 1), "{who} : tour {e}");
                assert_eq!(p.verified_bytes, 0, "{who}");
            }
        }
        let mut useful = 3 * u64::from(k - 1);
        // Doublon : inchangé.
        rx.ingest_symbol(tx.tag, 0, 0, &syms[0][0]);
        assert_eq!(counts(&rx).1, useful, "{who} : doublon");
        // Symbole de réparation du bloc 1 : un symbole utile de plus (K atteint).
        rx.ingest_symbol(tx.tag, 1, k + 1, &syms[1][(k + 1) as usize]);
        useful += 1;
        assert_eq!(counts(&rx).1, useful, "{who} : réparation");
        // Au-delà de K pour le bloc 1 : plafonné à K.
        rx.ingest_symbol(tx.tag, 1, k - 1, &syms[1][(k - 1) as usize]);
        assert_eq!(counts(&rx).1, useful, "{who} : plafond K du bloc 1");

        // Dernier chunk complété puis vérifié : K, et pas davantage.
        rx.ingest_symbol(tx.tag, 2, k - 1, &syms[2][(k - 1) as usize]);
        useful += 1;
        assert_eq!(counts(&rx).1, useful, "{who} : dernier chunk complet");
        rx.run_until_idle().expect("décodage");
        assert_eq!(rx.chunk_state(2), Some(ChunkState::Verified), "{who}");
        assert_eq!(rx.chunk_state(1), Some(ChunkState::Verified), "{who}");
        assert_eq!(rx.chunk_state(0), Some(ChunkState::Partial), "{who}");
        let p = rx.snapshot();
        assert!(p.verified_bytes > 0, "{who}");
        assert_eq!(
            p.symbols_useful, useful,
            "{who} : chunks vérifiés comptés K"
        );
        assert_eq!(
            p.symbols_useful,
            2 * u64::from(k) + u64::from(k - 1),
            "{who}"
        );
        // Symbole d'un chunk déjà vérifié : refusé, inchangé.
        rx.ingest_symbol(tx.tag, 2, k, &syms[2][k as usize]);
        assert_eq!(counts(&rx).1, useful, "{who} : chunk déjà vérifié");

        // Fin du fichier : symboles utiles = nécessaires, avant et après la publication.
        rx.ingest_symbol(tx.tag, 0, k - 1, &syms[0][(k - 1) as usize]);
        rx.run_until_idle().expect("décodage");
        let p = rx.snapshot();
        assert_eq!(p.chunks.verified, c, "{who}");
        assert_eq!(
            (p.symbols_needed, p.symbols_useful),
            (needed, needed),
            "{who}"
        );
        rx.finalize().expect("finalisation");
        assert_eq!(counts(&rx), (needed, needed), "{who} : publié");
    }
}

/// Reprise : les symboles déjà dans le magasin et les chunks déjà vérifiés sont comptés dès la
/// réouverture, alors que les compteurs d'événements du nouveau récepteur partent de zéro.
#[test]
fn resume_counts_symbols_already_in_the_store() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(3 * 262_144 - 1000, 42);
    let mut tx = Tx::from_bytes(dir.path(), "reprise.bin", &data);
    let (c, k) = (tx.c(), tx.k());
    let syms = symbols(&mut tx, k);
    let needed = u64::from(c) * u64::from(k);
    for backing in Backing::both(dir.path()) {
        let who = backing.name();
        let mut rx = backing.open();
        common::announce(&mut rx, &tx);
        // Bloc 0 complet (vérifié), blocs 1 et 2 partiels, en entrelacé.
        for e in 0..k {
            rx.ingest_symbol(tx.tag, 0, e, &syms[0][e as usize]);
            if e < 300 {
                rx.ingest_symbol(tx.tag, 1, e, &syms[1][e as usize]);
            }
            if e < 700 {
                rx.ingest_symbol(tx.tag, 2, e, &syms[2][e as usize]);
            }
        }
        rx.run_until_idle().expect("décodage");
        assert_eq!(rx.chunk_state(0), Some(ChunkState::Verified), "{who}");
        let before = counts(&rx);
        assert_eq!(before, (needed, u64::from(k) + 300 + 700), "{who}");
        drop(rx);

        let mut rx = backing.open();
        assert_eq!(counts(&rx), (0, 0), "{who} : avant le manifeste");
        common::announce(&mut rx, &tx);
        let p = rx.snapshot();
        assert_eq!(p.counters.sessions_resumed, 1, "{who}");
        assert_eq!(
            p.counters.symbols_unique, 0,
            "{who} : compteur du handle à zéro"
        );
        assert_eq!(
            (p.symbols_needed, p.symbols_useful),
            before,
            "{who} : reprise comptée"
        );
        // Un symbole nouveau du bloc 1 après la reprise ; un ancien (doublon) ne compte pas.
        rx.ingest_symbol(tx.tag, 1, 300, &syms[1][300]);
        rx.ingest_symbol(tx.tag, 2, 0, &syms[2][0]);
        assert_eq!(counts(&rx).1, before.1 + 1, "{who}");
        // Fin.
        for e in 0..k {
            rx.ingest_symbol(tx.tag, 1, e, &syms[1][e as usize]);
            rx.ingest_symbol(tx.tag, 2, e, &syms[2][e as usize]);
        }
        rx.run_until_idle().expect("décodage");
        rx.finalize().expect("finalisation");
        assert_eq!(counts(&rx), (needed, needed), "{who} : publié");
        drop(rx);

        // Session finalisée rouverte : tout est vérifié, plus de magasin.
        let mut rx = backing.open();
        common::announce(&mut rx, &tx);
        assert_eq!(
            counts(&rx),
            (needed, needed),
            "{who} : session terminée rouverte"
        );
    }
}

/// Fichier d'un seul chunk : K = 1024, C·K = 1024.
#[test]
fn single_chunk_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(1000, 43);
    let mut tx = Tx::from_bytes(dir.path(), "petit.bin", &data);
    let (c, k) = (tx.c(), tx.k());
    assert_eq!((c, k), (1, 1024));
    let syms = symbols(&mut tx, k);
    for backing in Backing::both(dir.path()) {
        let who = backing.name();
        let mut rx = backing.open();
        common::announce(&mut rx, &tx);
        assert_eq!(counts(&rx), (1024, 0), "{who}");
        for e in 0..500 {
            rx.ingest_symbol(tx.tag, 0, e, &syms[0][e as usize]);
        }
        assert_eq!(counts(&rx), (1024, 500), "{who}");
        for e in 500..k {
            rx.ingest_symbol(tx.tag, 0, e, &syms[0][e as usize]);
        }
        rx.run_until_idle().expect("décodage");
        let p = rx.snapshot();
        assert_eq!(p.chunks.verified, 1, "{who}");
        assert_eq!((p.symbols_needed, p.symbols_useful), (1024, 1024), "{who}");
    }
}
