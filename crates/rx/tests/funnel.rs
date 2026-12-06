//! Entonnoir de débits (docs/TRACE_FUNNEL.md) : invariants sur de vraies sessions vq-rx avec
//! pertes, recaptures, bourrage, pause et reprise ; sérialisation ; débits chiffrés à la main.
//!
//! Le test joue aussi le rôle de l'appelant : il tient les champs que vq-rx ne voit pas
//! (étage PHY simulé, type des paquets, symboles complétés) exactement comme le contrat le
//! demande, pour vérifier que les définitions s'emboîtent sans double compte.

mod common;

use common::{random_bytes, Rng, Tx};
use serde_json::Value;
use vq_rx::{
    ChunkState, Funnel, FunnelGeometry, FunnelRates, IngestOutcome, Limits, PhyCounters, Receiver,
    SymbolOutcome, FUNNEL_VERSION,
};
use vq_wire::{PacketType, PacketV1, NO_BLOCK};

/// Niveaux de la session active (non cumulés) : exclus du contrôle de monotonie.
const LEVELS: [&str; 4] = [
    "chunks_verified",
    "bytes_verified",
    "bytes_verified_optical",
    "bytes_verified_resumed",
];

/// Appelant simulé : canal à pertes et recaptures au niveau du paquet affiché, compteurs que
/// le contrat confie à l'appelant.
struct Caller {
    rng: Rng,
    phy: PhyCounters,
    packets_manifest: u64,
    packets_data: u64,
    symbols_completed: u64,
    slot: u64,
    manifest: Vec<PacketV1>,
}

impl Caller {
    fn new(tx: &Tx, seed: u64) -> Caller {
        Caller {
            rng: Rng::new(seed),
            phy: PhyCounters::default(),
            packets_manifest: 0,
            packets_data: 0,
            symbols_completed: 0,
            slot: 0,
            manifest: tx.manifest_packets(),
        }
    }

    /// Remet un paquet valide au récepteur et classe l'issue comme le ferait l'appelant.
    fn hand(&mut self, rx: &mut Receiver, p: &PacketV1) {
        let out = rx.ingest_v1(p);
        match out {
            IngestOutcome::Invalid | IngestOutcome::Paused => {}
            _ => match p.ptype {
                PacketType::Manifest => self.packets_manifest += 1,
                PacketType::Data => self.packets_data += 1,
                PacketType::Idle => {}
            },
        }
        if let IngestOutcome::Symbol(o) = out {
            assert_ne!(o, SymbolOutcome::Failed, "échec d'E/S");
            if o != SymbolOutcome::InvalidBlock {
                self.symbols_completed += 1;
            }
        }
    }

    /// Un paquet affiché : perdu (8 %), capté une fois, ou recapté (20 %) ; 1 % des captures
    /// valides sont abandonnées avant le récepteur (file pleine).
    fn display(&mut self, rx: &mut Receiver, p: &PacketV1) {
        if self.rng.chance(0.08) {
            return;
        }
        let captures = if self.rng.chance(0.20) { 2 } else { 1 };
        for _ in 0..captures {
            self.phy.packets_valid += 1;
            if self.rng.chance(0.01) {
                self.phy.packets_dropped += 1;
                continue;
            }
            self.hand(rx, p);
        }
    }

    /// Flux d'une voie : un slot sur 16 porte un fragment du manifeste, un sur 97 du bourrage.
    fn slot(&mut self, rx: &mut Receiver, tag: [u8; 8], p: &PacketV1) {
        self.slot += 1;
        if self.slot % 16 == 0 {
            let m = self.manifest[((self.slot / 16) % 8) as usize];
            self.display(rx, &m);
        }
        if self.slot % 97 == 0 {
            self.display(rx, &PacketV1::idle(tag));
        }
        self.display(rx, p);
        if self.slot % 64 == 0 {
            rx.poll().expect("poll");
        }
    }

    /// Manifeste remis par le canal (une capture par fragment), puis accord s'il est attendu.
    fn announce(&mut self, rx: &mut Receiver) {
        for p in self.manifest.clone() {
            self.phy.packets_valid += 1;
            self.hand(rx, &p);
        }
        if let Some(m) = rx.pending_manifest() {
            rx.confirm(m.manifest_id).expect("confirmation");
        }
    }

    fn funnel(&self, rx: &Receiver) -> Funnel {
        let mut f = Funnel::from_progress(&rx.snapshot());
        f.set_phy(&self.phy);
        f.packets_manifest = Some(self.packets_manifest);
        f.packets_data = Some(self.packets_data);
        f.symbols_completed = Some(self.symbols_completed);
        f
    }
}

/// Visite de carrousel simplifiée (K sources puis R réparations) de chaque bloc non vérifié ;
/// deux symboles seulement pour un bloc déjà vérifié (l'émetteur, aveugle, continue).
fn cycle(rx: &mut Receiver, tx: &mut Tx, caller: &mut Caller, e: u32, snaps: &mut Vec<Funnel>) {
    for block in 0..tx.c() {
        let esis: Vec<u32> = if rx.chunk_state(block) == Some(ChunkState::Verified) {
            vec![0, 1]
        } else {
            tx.visit_esis(e).collect()
        };
        for esi in esis {
            let s = tx.symbol(block, esi);
            for p in Tx::fragments(tx.tag, block, esi, &s) {
                caller.slot(rx, tx.tag, &p);
            }
        }
        rx.poll().expect("poll");
        snaps.push(caller.funnel(rx));
    }
    rx.run_until_idle().expect("décodage");
    snaps.push(caller.funnel(rx));
}

/// Invariants du contrat (TRACE_FUNNEL.md §3) vrais pour ce scénario : chemin V1 seul, sans
/// collision de tag, sans bloc invalide, sans tampon avant manifeste, sans erreur d'E/S.
fn check_invariants(f: &Funnel) {
    let manifest = f.packets_manifest.expect("rempli par l'appelant");
    let data = f.packets_data.expect("rempli par l'appelant");
    let completed = f.symbols_completed.expect("rempli par l'appelant");
    // I1 : partition des paquets acceptés.
    assert_eq!(
        f.packets_accepted,
        f.packets_ignored_paused + f.packets_idle + manifest + data,
        "{f:?}"
    );
    // I2 : chaque paquet de manifeste ou de données donne exactement une issue de fragment.
    assert_eq!(manifest + data, f.fragments_routed(), "{f:?}");
    // I3 : chaque symbole complété donne exactement une issue de symbole.
    assert_eq!(
        completed,
        f.symbols_new
            + f.symbols_duplicate
            + f.symbol_conflicts
            + f.symbols_for_verified_chunks
            + f.symbols_after_complete
            + f.symbols_refused_block_full
            + f.symbols_refused_low_storage,
        "{f:?}"
    );
    assert!(f.symbols_new <= completed);
    // I4 : décodage.
    assert_eq!(
        f.decode_attempts,
        f.decode_successes + f.decode_fec_failures + f.merkle_failures
    );
    assert_eq!(f.decode_successes, f.chunks_committed);
    // I5 : remise PHY → récepteur (file vidée : tout est ingéré de façon synchrone ici).
    let valid = f.phy_packets_valid.expect("PHY rempli");
    let dropped = f.phy_packets_dropped.expect("PHY rempli");
    assert_eq!(valid - dropped, f.packets_accepted + f.packets_invalid);
    // I6 : octets ; sans entrée rejouée, tout est optique, sinon le partage est inconnu.
    if f.commit_entries_replayed == 0 {
        assert_eq!(f.bytes_verified_optical, Some(f.bytes_verified));
        assert_eq!(f.bytes_verified_resumed, Some(0));
    } else {
        assert_eq!(f.bytes_verified_optical, None);
        assert_eq!(f.bytes_verified_resumed, None);
    }
    assert!(f.chunks_verified <= f.chunks_committed + f.commit_entries_replayed);
}

/// Tous les champs cumulés sont monotones d'un relevé au suivant.
fn check_monotonic(a: &Funnel, b: &Funnel) {
    let (Value::Object(a), Value::Object(b)) = (
        serde_json::to_value(a).expect("json"),
        serde_json::to_value(b).expect("json"),
    ) else {
        panic!("objet JSON attendu");
    };
    for (k, va) in &a {
        if LEVELS.contains(&k.as_str()) {
            continue;
        }
        if let (Some(x), Some(y)) = (va.as_u64(), b[k].as_u64()) {
            assert!(y >= x, "{k} a reculé : {x} → {y}");
        }
    }
}

#[test]
fn funnel_invariants_hold_on_a_lossy_v1_session() {
    let dir = tempfile::tempdir().expect("tempdir");
    // Deux chunks ; enregistrements de longueur fixe : K = 1025 pour chacun.
    let data = random_bytes(262_144 + 3_000, 7);
    let mut tx = Tx::from_bytes(dir.path(), "entonnoir.bin", &data);
    assert_eq!(tx.c(), 2);
    let mut rx = Receiver::open(&dir.path().join("rx"), Limits::default()).expect("open");
    let mut caller = Caller::new(&tx, 42);
    let mut snaps = vec![caller.funnel(&rx)];
    assert_eq!(snaps[0].bytes_verified, 0);

    caller.announce(&mut rx);
    // Un paquet aux champs invalides (données sur le bloc réservé au manifeste).
    let mut bad = PacketV1::idle(tx.tag);
    bad.ptype = PacketType::Data;
    bad.block = NO_BLOCK;
    caller.phy.packets_valid += 1;
    caller.hand(&mut rx, &bad);
    // Une courte pause : paquets comptés puis ignorés.
    rx.pause();
    let s = tx.symbol(1, 0);
    for p in Tx::fragments(tx.tag, 1, 0, &s) {
        caller.phy.packets_valid += 1;
        caller.hand(&mut rx, &p);
    }
    rx.resume();

    let mut e = 0;
    while rx.chunk_counts().verified < tx.c() {
        assert!(e < 8, "transfert incomplet : {:?}", rx.chunk_counts());
        cycle(&mut rx, &mut tx, &mut caller, e, &mut snaps);
        e += 1;
    }
    // L'émetteur continue après la vérification complète : fragments inutiles.
    cycle(&mut rx, &mut tx, &mut caller, e, &mut snaps);
    let done = rx.finalize().expect("finalisation");
    assert!(std::fs::read(&done.path).expect("lecture") == data);
    cycle(&mut rx, &mut tx, &mut caller, e + 1, &mut snaps);

    for f in &snaps {
        check_invariants(f);
    }
    for w in snaps.windows(2) {
        check_monotonic(&w[0], &w[1]);
    }
    let last = snaps.last().expect("relevé");
    assert_eq!(last.funnel_version, FUNNEL_VERSION);
    assert_eq!(last.bytes_verified, data.len() as u64);
    assert_eq!(last.chunks_verified, u64::from(tx.c()));
    assert_eq!(last.bytes_verified_optical, Some(data.len() as u64));
    assert_eq!(last.bytes_verified_resumed, Some(0));
    assert_eq!(last.packets_invalid, 1);
    assert_eq!(last.packets_ignored_paused, 8);
    assert!(last.packets_idle > 0);
    assert!(
        last.fragments_duplicate > 0,
        "recaptures et manifeste répété"
    );
    assert!(last.fragments_for_verified_chunks > 0);
    // Un symbole complet n'est livré qu'une fois par entrée d'assemblage : sans éviction, les
    // recaptures restent des doublons de fragments et n'atteignent jamais l'étage symboles.
    assert_eq!(last.symbols_duplicate, 0);
    // Sans éviction d'assemblage, un symbole complété a reçu ses 8 fragments nouveaux ; le
    // manifeste en a reçu 8 de plus.
    assert_eq!(rx.counters().assembly_evictions_incomplete, 0);
    assert_eq!(rx.counters().assembly_evictions_complete, 0);
    assert!(last.fragments_new >= 8 * last.symbols_completed.unwrap_or(0) + 8);

    // Débits sur tout le transfert (durée arbitraire de 10 s : simulation logique).
    let g = FunnelGeometry::v1_p0();
    let r = last.rates_since(&snaps[0], 10.0, &g);
    let valid = last.phy_packets_valid.unwrap_or(0) as f64;
    assert_eq!(r.brut_recu_correct_octet_s, Some(valid * 96.0 / 10.0));
    assert_eq!(r.corrige_octet_s, Some(valid * 60.0 / 10.0));
    assert_eq!(r.utile_final_octet_s, Some(data.len() as f64 / 10.0));
    let rn = r.rendement_nouveaute.expect("rendement");
    assert!(rn > 0.0 && rn < 1.0, "{rn}");
    assert!(r.rendement_global.expect("rendement") < 1.0);
    let rd = r.rendement_decodage.expect("rendement");
    assert!(rd > 0.0 && rd <= 1.0, "{rd}");
}

#[test]
fn resume_makes_optical_bytes_unknown_until_the_caller_gives_the_split() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(262_144 + 3_000, 8);
    let mut tx = Tx::from_bytes(dir.path(), "reprise.bin", &data);
    let root = dir.path().join("rx");
    let mut snaps = Vec::new();
    {
        let mut rx = Receiver::open(&root, Limits::default()).expect("open");
        let mut caller = Caller::new(&tx, 3);
        caller.announce(&mut rx);
        // Bloc 1 seul, une visite complète sans perte.
        let esis: Vec<u32> = tx.visit_esis(0).collect();
        for esi in esis {
            let s = tx.symbol(1, esi);
            for p in Tx::fragments(tx.tag, 1, esi, &s) {
                caller.hand(&mut rx, &p);
            }
        }
        rx.run_until_idle().expect("décodage");
        assert_eq!(rx.chunk_state(1), Some(ChunkState::Verified));
    }
    let mut rx = Receiver::open(&root, Limits::default()).expect("réouverture");
    let mut caller = Caller::new(&tx, 4);
    caller.announce(&mut rx);
    let resumed = Funnel::from_progress(&rx.snapshot());
    assert_eq!(resumed.sessions_resumed, 1);
    assert!(resumed.commit_entries_replayed >= 1);
    assert_eq!(resumed.bytes_verified, 3_000);
    assert_eq!(resumed.bytes_verified_optical, None);
    assert_eq!(resumed.bytes_verified_resumed, None);
    // Avant/après la reprise : différence ambiguë.
    let empty = Funnel::from_counters(&vq_rx::Counters::default(), 0, 0);
    let g = FunnelGeometry::v1_p0();
    assert_eq!(
        resumed.rates_since(&empty, 1.0, &g).utile_final_octet_s,
        None
    );

    snaps.push(caller.funnel(&rx));
    let mut e = 0;
    while rx.chunk_counts().verified < tx.c() {
        assert!(e < 8, "transfert incomplet");
        cycle(&mut rx, &mut tx, &mut caller, e, &mut snaps);
        e += 1;
    }
    let last = snaps.last().expect("relevé").clone();
    assert_eq!(last.bytes_verified, data.len() as u64);
    // Après la reprise, la différence des octets vérifiés est optique.
    let r = last.rates_since(&snaps[0], 2.0, &g);
    assert_eq!(r.utile_final_octet_s, Some(262_144.0 / 2.0));
    // L'appelant connaît le partage (octets vérifiés au rattachement).
    let mut split = last.clone();
    split.set_verified_at_attach(resumed.bytes_verified);
    assert_eq!(split.bytes_verified_resumed, Some(3_000));
    assert_eq!(split.bytes_verified_optical, Some(262_144));
    for f in &snaps {
        check_invariants(f);
    }
    for w in snaps.windows(2) {
        check_monotonic(&w[0], &w[1]);
    }
}

fn sample(valid: u64, bytes: u64) -> Funnel {
    let mut f = Funnel::from_counters(&vq_rx::Counters::default(), bytes, 0);
    f.set_phy(&PhyCounters {
        frames_demodulated: valid / 10,
        frames_locked: valid / 20,
        rs_attempts: valid * 2,
        packets_valid: valid,
        ..PhyCounters::default()
    });
    f
}

#[test]
fn rates_since_matches_a_hand_computed_case() {
    let g = FunnelGeometry::v1_p0();
    let a = sample(1_000, 0);
    let mut b = sample(3_000, 6_400);
    b.packets_accepted = 1_990;
    b.fragments_new = 1_200;
    b.fragments_duplicate = 600;
    b.fragments_for_verified_chunks = 200;
    b.symbols_new = 140;
    b.symbols_duplicate = 30;
    b.prebuffer_duplicates = 10;
    b.symbols_for_verified_chunks = 4;
    b.symbols_completed = Some(200);
    b.decode_attempts = 4;
    b.decode_successes = 3;
    let mut a2 = a.clone();
    a2.symbols_completed = Some(0);
    let r = b.rates_since(&a2, 4.0, &g);
    // Δ paquets valides = 2 000 sur 4 s.
    assert_eq!(r.seconds, 4.0);
    assert_eq!(r.brut_recu_correct_octet_s, Some(2_000.0 * 96.0 / 4.0)); // 48 000
    assert_eq!(r.corrige_octet_s, Some(2_000.0 * 60.0 / 4.0)); // 30 000
    assert_eq!(r.nouveaux_octet_s, Some(1_200.0 * 32.0 / 4.0)); // 9 600
    assert_eq!(r.doublons_octet_s, Some(600.0 * 32.0 / 4.0)); // 4 800
    assert_eq!(r.inutiles_octet_s, Some(200.0 * 32.0 / 4.0)); // 1 600
    assert_eq!(r.symboles_nouveaux_par_s, Some(35.0));
    assert_eq!(r.symboles_doublons_par_s, Some(10.0));
    assert_eq!(r.symboles_inutiles_par_s, Some(1.0));
    assert_eq!(r.utile_final_octet_s, Some(1_600.0));
    // Rendements : 100/200 images verrouillées sur démodulées, 2 000 / 4 000 tentatives RS…
    assert_eq!(r.rendement_verrouillage, Some(0.5));
    assert_eq!(r.rendement_rs, Some(0.5));
    assert_eq!(r.rendement_remise, Some(1_990.0 / 2_000.0));
    assert_eq!(r.rendement_nouveaute, Some(1_200.0 / 2_000.0));
    assert_eq!(r.rendement_symboles, Some(140.0 / 200.0));
    assert_eq!(r.rendement_decodage, Some(0.75));
    assert_eq!(r.rendement_utile, Some(6_400.0 / (1_200.0 * 32.0)));
    assert_eq!(r.rendement_global, Some(6_400.0 / (2_000.0 * 96.0)));
    // Géométrie d'un futur profil : seules les tailles changent.
    let dense = FunnelGeometry {
        codeword_bytes: 384,
        packet_bytes: 288,
        fragment_payload_bytes: 256,
        fragments_per_symbol: 1,
        symbol_bytes: 256,
    };
    let r = b.rates_since(&a2, 4.0, &dense);
    assert_eq!(r.brut_recu_correct_octet_s, Some(2_000.0 * 384.0 / 4.0));
    assert_eq!(r.nouveaux_octet_s, Some(1_200.0 * 256.0 / 4.0));
}

#[test]
fn rates_never_divide_by_zero() {
    let g = FunnelGeometry::v1_p0();
    let a = sample(1_000, 0);
    let b = sample(2_000, 512);
    for s in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let r = b.rates_since(&a, s, &g);
        assert_eq!(r.brut_recu_correct_octet_s, None, "durée {s}");
        assert_eq!(r.corrige_octet_s, None);
        assert_eq!(r.nouveaux_octet_s, None);
        assert_eq!(r.utile_final_octet_s, None);
        assert_eq!(r.symboles_nouveaux_par_s, None);
    }
    // Entrées nulles : rendements indéfinis, débits nuls.
    let r = a.rates_since(&a, 1.0, &g);
    assert_eq!(r.brut_recu_correct_octet_s, Some(0.0));
    assert_eq!(r.utile_final_octet_s, Some(0.0));
    assert_eq!(r.rendement_rs, None);
    assert_eq!(r.rendement_nouveaute, None);
    assert_eq!(r.rendement_decodage, None);
    assert_eq!(r.rendement_utile, None);
    assert_eq!(r.rendement_global, None);
    // PHY absent : débits PHY indéfinis, débits récepteur calculés.
    let mut c = Funnel::from_counters(&vq_rx::Counters::default(), 0, 0);
    let mut d = c.clone();
    d.fragments_new = 10;
    assert_eq!(d.rates_since(&c, 1.0, &g).brut_recu_correct_octet_s, None);
    assert_eq!(d.rates_since(&c, 1.0, &g).nouveaux_octet_s, Some(320.0));
    // Compteur qui recule (deux récepteurs différents) : indéfini, jamais négatif.
    c.fragments_new = 20;
    assert_eq!(d.rates_since(&c, 1.0, &g).nouveaux_octet_s, None);
    assert_eq!(d.rates_since(&c, 1.0, &g).rendement_nouveaute, None);
}

#[test]
fn funnel_json_round_trip_and_tolerance() {
    let mut f = sample(1_234, 99);
    f.packets_manifest = Some(5);
    f.symbols_completed = Some(7);
    let s = serde_json::to_string(&f).expect("json");
    // Toutes les grandeurs sont présentes, les inconnues à null.
    let v: Value = serde_json::from_str(&s).expect("json");
    assert_eq!(v["symbols_restored"], Value::Null);
    assert_eq!(v["packets_data"], Value::Null);
    assert_eq!(v["phy_packets_valid"], 1_234);
    assert_eq!(v["funnel_version"], FUNNEL_VERSION);
    let back: Funnel = serde_json::from_str(&s).expect("relecture");
    assert_eq!(back, f);
    // Version future : champ inconnu ignoré, champ absent à sa valeur par défaut.
    let fut: Funnel =
        serde_json::from_str(r#"{"funnel_version":2,"fragments_new":3,"champ_futur":[1,2]}"#)
            .expect("tolérance");
    assert_eq!(fut.funnel_version, 2);
    assert_eq!(fut.fragments_new, 3);
    assert_eq!(fut.phy_packets_valid, None);
    assert_eq!(fut.bytes_verified, 0);
    let rates = f.rates_since(&sample(0, 0), 2.0, &FunnelGeometry::v1_p0());
    let s = serde_json::to_string(&rates).expect("json");
    let back: FunnelRates = serde_json::from_str(&s).expect("relecture");
    assert_eq!(back, rates);
    let g: FunnelGeometry =
        serde_json::from_str(&serde_json::to_string(&FunnelGeometry::v1_p0()).expect("json"))
            .expect("relecture");
    assert_eq!(g, FunnelGeometry::v1_p0());
}

/// Ce que `fragments_new` ne dit pas (TRACE_FUNNEL.md §5) : après l'éviction d'un symbole
/// complet du LRU d'assemblage, une recapture de ses fragments est de nouveau « nouvelle » à
/// l'étage fragments, et le symbole réassemblé est un doublon à l'étage symboles.
#[test]
fn recapture_after_assembly_eviction_is_new_fragments_but_duplicate_symbol() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(100_000, 9);
    let mut tx = Tx::from_bytes(dir.path(), "eviction.bin", &data);
    let limits = Limits {
        assembly_capacity: 16,
        ..Limits::default()
    };
    let mut rx = Receiver::open(&dir.path().join("rx"), limits).expect("open");
    let mut caller = Caller::new(&tx, 5);
    caller.announce(&mut rx);
    for esi in 0..17 {
        let s = tx.symbol(0, esi);
        for p in Tx::fragments(tx.tag, 0, esi, &s) {
            caller.phy.packets_valid += 1;
            caller.hand(&mut rx, &p);
        }
    }
    let before = caller.funnel(&rx);
    assert_eq!(before.symbols_new, 17);
    assert!(rx.counters().assembly_evictions_complete >= 1);
    let s = tx.symbol(0, 0);
    for p in Tx::fragments(tx.tag, 0, 0, &s) {
        caller.phy.packets_valid += 1;
        caller.hand(&mut rx, &p);
    }
    let after = caller.funnel(&rx);
    check_invariants(&after);
    assert_eq!(after.fragments_new - before.fragments_new, 8);
    assert_eq!(after.fragments_duplicate, before.fragments_duplicate);
    assert_eq!(after.symbols_new, before.symbols_new);
    assert_eq!(after.symbols_duplicate - before.symbols_duplicate, 1);
}
