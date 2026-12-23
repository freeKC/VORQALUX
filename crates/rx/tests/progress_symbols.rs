//! Progression exacte de la collecte (`Progress::symbols_needed`, `Progress::symbols_useful`) :
//! réception entrelacée sur tous les chunks, chunk vérifié, dernier chunk complété, fichier
//! d'un seul chunk, reprise depuis un magasin rouvert ; sur le système de fichiers et sur le
//! stockage en mémoire. En compilation de débogage, chaque instantané compare aussi la somme
//! tenue par transitions au parcours complet des chunks (assertion de `Receiver::snapshot`).

mod common;

use std::path::Path;

use common::{random_bytes, Tx};
use vq_rx::{ChunkState, Limits, MemoryStorage, Receiver, RxState};
use vq_wire::ManifestV1;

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
/// nouveau ; doublons et symboles au-delà de K ne comptent pas ; un chunk vérifié compte son besoin
/// entier ; le dernier chunk, plus court de 1 000 octets, demande trois symboles de moins (bourrage
/// connu, ADR 0022), et ces trois-là ne comptent pas ; tout vérifié : égalité.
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
        // Dernier chunk : ESI 0 à 1 020 et 1 024 (preuve) ; 1 021 à 1 023 sont du bourrage connu.
        let last = u64::from(k) - 3;
        let needed = 2 * u64::from(k) + last;
        assert_eq!(counts(&rx), (needed, 0), "{who} : session ouverte");

        // K − 1 tours : aucun chunk complet, rien de vérifié.
        for e in 0..k - 1 {
            for b in 0..c {
                rx.ingest_symbol(tx.tag, b, e, &syms[b as usize][e as usize]);
            }
            if e % 128 == 0 || e == k - 2 {
                let p = rx.snapshot();
                let n = u64::from(e + 1);
                assert_eq!(p.symbols_useful, 2 * n + n.min(1021), "{who} : tour {e}");
                assert_eq!(p.verified_bytes, 0, "{who}");
            }
        }
        let mut useful = 2 * u64::from(k - 1) + 1021;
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
            "{who} : chunks vérifiés comptés entiers"
        );
        assert_eq!(
            p.symbols_useful,
            u64::from(k) + last + u64::from(k - 1),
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
    let needed = u64::from(c) * u64::from(k) - 3;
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

/// Fichier d'un seul chunk de 1 000 octets : quatre symboles à réunir, le reste est du bourrage connu.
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
        assert_eq!(counts(&rx), (4, 0), "{who}");
        // Bourrage connu : stocké, non compté.
        for e in 500..510 {
            rx.ingest_symbol(tx.tag, 0, e, &syms[0][e as usize]);
        }
        assert_eq!(counts(&rx), (4, 0), "{who}");
        for e in 0..500 {
            rx.ingest_symbol(tx.tag, 0, e, &syms[0][e as usize]);
        }
        assert_eq!(counts(&rx), (4, 4), "{who} : réuni, pas encore vérifié");
        assert_eq!(rx.chunk_counts().verified, 0, "{who}");
        for e in 500..k {
            rx.ingest_symbol(tx.tag, 0, e, &syms[0][e as usize]);
        }
        rx.run_until_idle().expect("décodage");
        let p = rx.snapshot();
        assert_eq!(p.chunks.verified, 1, "{who}");
        assert_eq!((p.symbols_needed, p.symbols_useful), (4, 4), "{who}");
    }
}

/// Suit les deux valeurs après chaque symbole : besoin fixe, jamais plus d'utiles que nécessaire,
/// jamais en recul hors purge.
struct Barre {
    needed: u64,
    useful: u64,
    purges: u64,
    reculs: u32,
}

impl Barre {
    fn neuve(rx: &Receiver) -> Barre {
        let (needed, useful) = counts(rx);
        Barre {
            needed,
            useful,
            purges: rx.counters().quarantine_purges,
            reculs: 0,
        }
    }

    fn suivre(&mut self, rx: &Receiver, qui: &str) {
        let (needed, useful) = counts(rx);
        let purges = rx.counters().quarantine_purges;
        assert_eq!(needed, self.needed, "{qui} : le besoin ne change pas");
        assert!(useful <= needed, "{qui} : {useful} sur {needed}");
        if useful < self.useful {
            assert!(purges > self.purges, "{qui} : recul sans purge");
            self.reculs += 1;
        }
        if rx.chunk_counts().verified == rx.snapshot().chunk_count {
            assert_eq!(useful, needed, "{qui} : tout vérifié");
        }
        (self.useful, self.purges) = (useful, purges);
    }
}

fn recevoir(rx: &mut Receiver, tag: [u8; 8], bloc: u32, esi: u32, s: &[u8; 256]) {
    rx.ingest_symbol(tag, bloc, esi, s);
    rx.poll().expect("poll");
}

/// Besoin annoncé pour chaque taille remarquable, et suivi symbole à symbole jusqu'à la fin :
/// sources, bourrage et réparations mêlés, tous les chunks servis à égalité.
#[test]
fn small_files_need_only_their_own_symbols() {
    let dir = tempfile::tempdir().expect("tempdir");
    for (taille, besoin) in [
        (0usize, 1u64), // 0 voudrait dire « sans session »
        (1, 1),
        (55, 1),
        (256, 1),
        (257, 2),
        (10_240, 40),
        (102_400, 400),
        (261_888, 1023),
        (262_143, 1024),
        (262_144, 1024),
        (262_145, 1025 + 2),
        (307_200, 1025 + 177),
    ] {
        let mut tx = Tx::from_bytes(dir.path(), "t.bin", &random_bytes(taille, 5));
        let mut rx = Backing::Mem(MemoryStorage::new()).open();
        common::announce(&mut rx, &tx);
        let qui = format!("{taille} octets");
        assert_eq!(counts(&rx), (besoin, 0), "{qui}");
        rx.poll().expect("poll");
        let mut barre = Barre::neuve(&rx);
        let mut esis: Vec<u32> = (0..tx.k() + 600).collect();
        common::Rng::new(taille as u64 + 1).shuffle(&mut esis);
        for esi in esis {
            for bloc in 0..tx.c() {
                let s = tx.symbol(bloc, esi);
                recevoir(&mut rx, tx.tag, bloc, esi, &s);
                barre.suivre(&rx, &qui);
            }
            if rx.chunk_counts().verified == tx.c() {
                break;
            }
        }
        assert_eq!(counts(&rx), (besoin, besoin), "{qui}");
        assert_eq!(barre.reculs, 0, "{qui}");
        rx.finalize().expect("finalisation");
        assert_eq!(counts(&rx), (besoin, besoin), "{qui} : publié");
    }
}

/// Voie courte fermée par un symbole de bourrage non nul : le besoin annoncé ne change pas, les
/// utiles l'atteignent et y restent pendant que les K symboles sont réunis. L'égalité ne veut donc
/// pas dire « reçu » ; `chunks` et `state` le disent.
#[test]
fn closed_short_path_keeps_the_announced_need() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut tx = Tx::from_bytes(dir.path(), "f.bin", &random_bytes(10_240, 6));
    let mut rx = Backing::Mem(MemoryStorage::new()).open();
    common::announce(&mut rx, &tx);
    let mut barre = Barre::neuve(&rx);
    recevoir(&mut rx, tx.tag, 0, 500, &[7; 256]);
    assert_eq!(rx.short_path_counters().nonzero_padding, 1);
    barre.suivre(&rx, "bourrage non nul");
    let (mut a_egalite, mut recus) = (0, 1);
    for esi in 2000..3200 {
        if rx.chunk_counts().verified == 1 {
            break;
        }
        let s = tx.symbol(0, esi);
        recevoir(&mut rx, tx.tag, 0, esi, &s);
        recus += 1;
        barre.suivre(&rx, "voie fermée");
        if rx.chunk_counts().verified == 0 && counts(&rx) == (40, 40) {
            assert_eq!(rx.state(), RxState::Receiving, "la réception continue");
            a_egalite += 1;
        }
    }
    assert_eq!(barre.reculs, 0);
    assert!(recus >= 1024, "fini par les règles ordinaires : {recus}");
    assert!(a_egalite > 900, "{a_egalite}");
    rx.finalize().expect("fichier publié");
}

/// Plafond d'essais atteint, émission incohérente : mêmes valeurs, et le seul recul est celui de la
/// purge ordinaire, qui abandonne vraiment des symboles.
#[test]
fn exhausted_short_path_drops_only_when_the_block_is_purged() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut tx = Tx::from_bytes(dir.path(), "m.bin", &random_bytes(55, 7));
    let menteur =
        ManifestV1::new(55, tx.manifest.file_sha256, [0x42; 32], "m.bin").expect("manifeste");
    let mut rx = Backing::Mem(MemoryStorage::new()).open();
    rx.ingest_manifest(menteur.tag(), &menteur.to_bytes());
    rx.confirm(menteur.id()).expect("accord");
    let mut barre = Barre::neuve(&rx);
    assert_eq!(barre.needed, 1);
    // Dispute de votes : le plafond de la voie courte est atteint sans symbole neuf.
    let a = tx.symbol(0, 9000);
    let mut b = a;
    b[0] ^= 1;
    for esi in 2000..2014 {
        let s = tx.symbol(0, esi);
        recevoir(&mut rx, menteur.tag(), 0, esi, &s);
        barre.suivre(&rx, "avant le plafond");
    }
    for s in [&a, &b, &a]
        .into_iter()
        .chain([&a, &b].into_iter().cycle().take(400))
    {
        recevoir(&mut rx, menteur.tag(), 0, 9000, s);
        barre.suivre(&rx, "dispute");
    }
    assert_eq!(rx.short_path_counters().attempts, 180);
    assert_eq!((counts(&rx), rx.state()), ((1, 1), RxState::Receiving));
    let mut esi = 20_000;
    while rx.counters().quarantine_purges == 0 {
        let s = tx.symbol(0, esi);
        recevoir(&mut rx, menteur.tag(), 0, esi, &s);
        barre.suivre(&rx, "jusqu'à la purge");
        esi += 1;
        assert!(esi < 24_000);
    }
    assert_eq!((counts(&rx), barre.reculs), ((1, 0), 1));
}

/// Reprise : le bourrage connu relu du magasin n'est pas compté non plus.
#[test]
fn resume_ignores_known_padding() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut tx = Tx::from_bytes(dir.path(), "r.bin", &random_bytes(10_240, 8));
    for backing in Backing::both(dir.path()) {
        let mut rx = backing.open();
        common::announce(&mut rx, &tx);
        for esi in (0..25).chain(100..150) {
            let s = tx.symbol(0, esi);
            recevoir(&mut rx, tx.tag, 0, esi, &s);
        }
        assert_eq!(counts(&rx), (40, 25));
        drop(rx);
        let mut rx = backing.open();
        common::announce(&mut rx, &tx);
        assert_eq!(counts(&rx), (40, 25), "{} : reprise", backing.name());
    }
}

/// Le symbole de preuve n'est pas du bourrage : compté à la réception, et encore après une reprise.
#[test]
fn proof_symbol_counts_before_and_after_resume() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut tx = Tx::from_bytes(dir.path(), "p.bin", &random_bytes(300_000, 9));
    let st = MemoryStorage::new();
    let mut rx = Backing::Mem(st.clone()).open();
    common::announce(&mut rx, &tx);
    let besoin = 1025 + 148 + 1;
    for esi in [0, 1, 500, 1024] {
        let s = tx.symbol(1, esi);
        recevoir(&mut rx, tx.tag, 1, esi, &s);
    }
    // 500 est du bourrage connu, 1 024 le symbole de preuve.
    assert_eq!(counts(&rx), (besoin, 3));
    drop(rx);
    let mut rx = Backing::Mem(st).open();
    common::announce(&mut rx, &tx);
    assert_eq!(counts(&rx), (besoin, 3), "reprise");
}

/// Deux versions d'un symbole comptent toutes les deux : la valeur ne recule pas à un conflit (écart
/// assumé avec la règle 3 de l'ADR 0022). Un doublon ne compte pas.
#[test]
fn both_versions_of_a_conflict_count() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut tx = Tx::from_bytes(dir.path(), "v.bin", &random_bytes(10_240, 10));
    let mut rx = Backing::Mem(MemoryStorage::new()).open();
    common::announce(&mut rx, &tx);
    let a = tx.symbol(0, 2000);
    let mut b = a;
    b[0] ^= 1;
    for (s, attendu) in [(&a, 1), (&b, 2), (&a, 2)] {
        recevoir(&mut rx, tx.tag, 0, 2000, s);
        assert_eq!(counts(&rx), (40, attendu));
    }
}

/// Fichier vide : un symbole de réparation reçu avant la preuve vaut le seul symbole annoncé.
#[test]
fn empty_file_counts_one_symbol() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut tx = Tx::from_bytes(dir.path(), "0.bin", &[]);
    let mut rx = Backing::Mem(MemoryStorage::new()).open();
    common::announce(&mut rx, &tx);
    for (esi, attendu) in [(3, 0), (2000, 1), (2001, 1)] {
        let s = tx.symbol(0, esi);
        rx.ingest_symbol(tx.tag, 0, esi, &s);
        assert_eq!(counts(&rx), (1, attendu), "ESI {esi}");
    }
}
