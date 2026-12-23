//! Petits contenus (ADR 0022, lot 1) : récepteur ancien contre récepteur nouveau.
//!
//! Ces essais rejouent des suites de symboles figées (graines fixes) dans un [`Receiver`] sur
//! stockage en mémoire, avec un `poll` après chaque symbole. À chaque pas, ils prennent
//! l'empreinte de TOUT ce qui s'observe : l'issue de l'ingestion, l'instantané complet (états,
//! progression, compteurs), le bilan mémoire. À la fin, celle de tous les fichiers du stockage.
//!
//! Trois récepteurs : `Anciennes` (voie courte retirée), `Nouvelles`, `Alternees` (l'un puis
//! l'autre à chaque réouverture du même magasin).
//!
//! `REFERENCES` a été relevée sur le code de `main` (commit e5cfb7f), avant toute modification du
//! cœur de réception : ce sont les traces de l'ancien récepteur.

use std::collections::BTreeSet;
use std::io;

use sha2::{Digest, Sha256};
use vq_content::{leaf_hash, CHUNK_SIZE};
use vq_fountain::BlockEncoder;
use vq_wire::{ManifestV1, PacketV1};

use crate::decode::{run_job_guarded, DecodeJob, DecodeResult, Verdict};
use crate::session::Session;
use crate::util::{hex, SplitMix};
use crate::{
    ChunkState, Counters, Limits, ListVisitor, MemoryStorage, OpenMode, Receiver, RxState,
    ShortPathCounters, Storage, StorageFile, StorePath,
};

/// Règles suivies par le récepteur essayé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Regles {
    /// Celles de `main` : rien n'est tenté avant K symboles (voie courte retirée).
    Anciennes,
    /// Celles de l'ADR 0022 : voie courte avant K symboles, puis les anciennes.
    Nouvelles,
    /// Nouvelles, puis l'autre version à chaque réouverture.
    Alternees,
    /// Anciennes, puis l'autre version à chaque réouverture.
    AlterneesAnciennesDabord,
}

impl Regles {
    /// Voie courte retirée après `n` réouvertures ?
    fn sans_voie_courte(self, n: usize) -> bool {
        match self {
            Regles::Anciennes => true,
            Regles::Nouvelles => false,
            Regles::Alternees => n % 2 == 1,
            Regles::AlterneesAnciennesDabord => n % 2 == 0,
        }
    }
}

/// Émission logique : manifeste et symboles de chaque bloc.
struct Emission {
    donnees: Vec<u8>,
    manifeste: ManifestV1,
    blocs: Vec<BlockEncoder>,
}

fn octets(n: usize, graine: u64) -> Vec<u8> {
    let mut r = SplitMix::new(graine);
    (0..n).map(|_| r.next_u64() as u8).collect()
}

/// Émission conforme de `taille` octets.
fn emission(taille: usize, graine: u64) -> Emission {
    let donnees = octets(taille, graine);
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let chemin = dir.path().join("source");
    std::fs::write(&chemin, &donnees).expect("écriture source");
    let p = vq_content::prepare(
        &chemin,
        &mut |_, _| {},
        &std::sync::atomic::AtomicBool::new(false),
    )
    .expect("préparation");
    let manifeste =
        ManifestV1::new(p.file_size, p.file_sha256, p.merkle_root, "essai.bin").expect("manifeste");
    let mut f = std::fs::File::open(&chemin).expect("source");
    let blocs = (0..manifeste.chunk_count)
        .map(|b| BlockEncoder::new(&p.read_record(&mut f, b).expect("record")).expect("encodeur"))
        .collect();
    Emission {
        donnees,
        manifeste,
        blocs,
    }
}

/// Émetteur fautif d'un seul bloc : manifeste honnête, bourrage non nul.
fn emission_bourrage_non_nul(taille: usize, graine: u64) -> Emission {
    let donnees = octets(taille, graine);
    let mut record = donnees.clone();
    record.resize(CHUNK_SIZE, 0x5a);
    let racine = leaf_hash(0, &donnees).expect("feuille");
    let sha: [u8; 32] = Sha256::digest(&donnees).into();
    Emission {
        manifeste: ManifestV1::new(taille as u64, sha, racine, "essai.bin").expect("manifeste"),
        donnees,
        blocs: vec![BlockEncoder::new(&record).expect("encodeur")],
    }
}

/// Même émission sous un manifeste qui annonce une racine Merkle fausse.
fn avec_racine_fausse(mut e: Emission) -> Emission {
    let m = &e.manifeste;
    e.manifeste =
        ManifestV1::new(m.file_size, m.file_sha256, [0x42; 32], "essai.bin").expect("manifeste");
    e
}

#[derive(Debug, Clone, Copy)]
enum Ordre {
    /// Symboles de réparation seuls, dans l'ordre d'émission.
    Reparations,
    /// Symboles source, dans l'ordre, puis réparations.
    Sources,
    /// Sources et réparations (K + 700 ESI) mélangées.
    Melange,
}

#[derive(Debug, Clone, Copy)]
enum Fautes {
    Aucune,
    /// Le symbole de ce rang d'arrivée (à partir de 0) est corrompu.
    Rang(usize),
    /// Part de symboles corrompus, en dix millièmes.
    Part(u64),
}

#[derive(Debug, Clone)]
struct Arrivee {
    bloc: u32,
    esi: u32,
    symbole: [u8; 256],
}

fn corrompre(s: &mut [u8; 256], r: &mut SplitMix) {
    s[r.below(256) as usize] ^= 1 + r.below(255) as u8;
}

/// `par_bloc` symboles de chaque bloc, servis à tour de rôle ; `repetitions` : part (en dix
/// millièmes) de symboles renvoyés aussitôt, une fois sur deux avec d'autres octets.
fn suite(
    e: &Emission,
    ordre: Ordre,
    fautes: Fautes,
    repetitions: u64,
    par_bloc: u32,
    graine: u64,
) -> Vec<Arrivee> {
    let mut r = SplitMix::new(graine ^ 0x0022);
    let k = e.manifeste.symbols_per_block();
    let esis: Vec<Vec<u32>> = e
        .blocs
        .iter()
        .map(|_| match ordre {
            Ordre::Reparations => {
                let debut = k + r.below(1 << 20) as u32;
                (debut..debut + par_bloc).collect()
            }
            Ordre::Sources => (0..par_bloc).collect(),
            Ordre::Melange => {
                let mut v: Vec<u32> = (0..k + 700).collect();
                for i in (1..v.len()).rev() {
                    v.swap(i, r.below(i as u64 + 1) as usize);
                }
                v.truncate(par_bloc as usize);
                v
            }
        })
        .collect();
    let mut out = Vec::new();
    for i in 0..par_bloc as usize {
        for (b, bloc) in e.blocs.iter().enumerate() {
            let Some(&esi) = esis[b].get(i) else {
                continue;
            };
            let juste = bloc.symbol(esi);
            let mut symbole = juste;
            let faux = match fautes {
                Fautes::Aucune => false,
                Fautes::Rang(n) => out.len() == n,
                Fautes::Part(p) => r.below(10_000) < p,
            };
            if faux {
                corrompre(&mut symbole, &mut r);
            }
            let bloc = b as u32;
            out.push(Arrivee { bloc, esi, symbole });
            if r.below(10_000) < repetitions {
                let mut copie = juste;
                if r.below(2) == 0 {
                    corrompre(&mut copie, &mut r);
                }
                out.push(Arrivee {
                    bloc,
                    esi,
                    symbole: copie,
                });
            }
        }
    }
    out
}

/// Conditions de lecture d'une suite.
#[derive(Debug, Clone)]
struct Lecture {
    limites: Limits,
    /// Fermeture puis réouverture du récepteur avant ces rangs d'arrivée.
    reouvertures: Vec<usize>,
    /// Symboles remis par fragments V1 (profil P0), le huitième fragment d'un symbole sur trois
    /// n'arrivant que 20 symboles plus tard.
    fragments: bool,
    /// Prendre l'empreinte de l'observable à chaque pas.
    observer: bool,
    /// Un `poll` tous les tant de symboles.
    poll_tous_les: usize,
}

impl Default for Lecture {
    fn default() -> Lecture {
        Lecture {
            limites: Limits::default(),
            reouvertures: Vec::new(),
            fragments: false,
            observer: true,
            poll_tous_les: 1,
        }
    }
}

/// Ce qu'une réception a laissé voir.
struct Trace {
    /// Rang (à partir de 1) du symbole qui termine le fichier ; 0 : avant tout symbole.
    fin: Option<usize>,
    /// Empreinte de tout l'observable après chaque pas (le pas 0 suit l'accord).
    pas: Vec<[u8; 32]>,
    /// Pas où le dernier chunk du fichier est prouvé.
    dernier_chunk: Option<usize>,
    /// Symboles utiles (hors bourrage connu) distincts reçus du dernier chunk jusqu'à sa preuve.
    utiles: usize,
    voie_courte: ShortPathCounters,
    /// Chemin et contenu de chaque fichier du stockage, récepteur fermé.
    fichiers: Vec<(String, Vec<u8>)>,
}

impl Trace {
    fn empreinte(&self) -> String {
        let mut h = Sha256::new();
        for p in &self.pas {
            h.update(p);
        }
        for (n, c) in &self.fichiers {
            h.update((n.len() as u64).to_be_bytes());
            h.update(n.as_bytes());
            h.update((c.len() as u64).to_be_bytes());
            h.update(c);
        }
        hex(&h.finalize())[..32].to_owned()
    }
}

fn fichiers(st: &MemoryStorage) -> Vec<(String, Vec<u8>)> {
    st.files()
        .iter()
        .map(|p| (p.to_string(), st.read_file(p).expect("fichier")))
        .collect()
}

fn ouvrir(st: &MemoryStorage, l: &Lecture, sans_voie_courte: bool) -> Receiver {
    let mut rx =
        Receiver::with_storage(Box::new(st.clone()), l.limites.clone()).expect("ouverture");
    if sans_voie_courte {
        rx.disable_short_path_for_tests();
    }
    rx
}

/// Premier ESI du bourrage connu du dernier chunk, d'après la taille annoncée.
fn premier_bourrage(e: &Emission) -> u32 {
    let m = &e.manifeste;
    m.chunk_len(m.chunk_count - 1)
        .expect("dernier chunk")
        .div_ceil(256)
}

/// u de l'ADR 0022 : symboles du dernier chunk qui ne sont pas du bourrage connu.
fn besoin(e: &Emission) -> usize {
    (premier_bourrage(e) + e.manifeste.symbols_per_block()) as usize - 1024
}

fn annoncer(rx: &mut Receiver, e: &Emission) {
    rx.ingest_manifest(e.manifeste.tag(), &e.manifeste.to_bytes());
    if let Some(m) = rx.pending_manifest() {
        rx.confirm(m.manifest_id).expect("accord");
    }
}

fn observer(rx: &Receiver, issue: &str) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(issue.as_bytes());
    // Sans l'emplacement du fichier publié : sa forme dépend du système et de la feature `fs`.
    let mut v = serde_json::to_value(rx.snapshot()).expect("instantané");
    if let Some(f) = v["final_file"].as_object_mut() {
        f.remove("path");
    }
    // Progression dans les termes de `main` : le lot 2 n'a changé que ces deux valeurs. Les traces
    // de référence restent ainsi celles du code d'origine, et couvrent tout le reste.
    let (needed, useful) = rx.old_symbol_counts_for_tests();
    v["symbols_needed"] = needed.into();
    v["symbols_useful"] = useful.into();
    h.update(v.to_string().as_bytes());
    h.update(format!("{:?}", rx.memory_report()).as_bytes());
    h.finalize().into()
}

fn fragments(tag: [u8; 8], a: &Arrivee) -> Vec<PacketV1> {
    (0..8u8)
        .map(|f| {
            let mut p = [0u8; 32];
            let o = usize::from(f) * 32;
            p.copy_from_slice(&a.symbole[o..o + 32]);
            PacketV1::data(tag, a.bloc, a.esi, f, p).expect("fragment")
        })
        .collect()
}

/// Remet la suite au récepteur, un `poll` après chaque symbole, jusqu'à la fin du fichier.
/// Le fichier publié est comparé octet pour octet à la source : jamais un fichier faux.
fn recevoir(e: &Emission, arrivees: &[Arrivee], l: &Lecture, regles: Regles) -> Trace {
    let st = MemoryStorage::new();
    let mut ouvertures = 0;
    let mut rx = ouvrir(&st, l, regles.sans_voie_courte(0));
    annoncer(&mut rx, e);
    rx.poll().expect("poll");
    let tag = e.manifeste.tag();
    let mut pas = vec![observer(&rx, "accord")];
    let fini = |rx: &Receiver| rx.chunk_counts().verified == e.manifeste.chunk_count;
    let mut fin = fini(&rx).then_some(0);
    let dernier = e.manifeste.chunk_count - 1;
    let prouve = |rx: &Receiver| rx.chunk_state(dernier) == Some(ChunkState::Verified);
    let mut dernier_chunk = prouve(&rx).then_some(0);
    let bourrage = premier_bourrage(e)..1024;
    let mut utiles = BTreeSet::new();
    let mut retard: Vec<(usize, PacketV1)> = Vec::new();
    for (i, a) in arrivees.iter().enumerate() {
        if fin.is_some() {
            break;
        }
        if l.reouvertures.contains(&i) {
            drop(rx);
            ouvertures += 1;
            rx = ouvrir(&st, l, regles.sans_voie_courte(ouvertures));
            annoncer(&mut rx, e);
            rx.poll().expect("poll");
            if fini(&rx) {
                fin = Some(i);
                dernier_chunk.get_or_insert(i);
                break;
            }
        }
        rx.set_time(i as u64 * 37);
        let issue = if l.fragments {
            let mut s = String::new();
            let mut envoi: Vec<PacketV1> = Vec::new();
            retard.retain(|(quand, p)| {
                let du = *quand <= i;
                if du {
                    envoi.push(*p);
                }
                !du
            });
            let mut f = fragments(tag, a);
            if i % 3 == 0 {
                let p = f.pop().expect("huit fragments");
                retard.push((i + 20, p));
            }
            envoi.extend(f);
            for p in &envoi {
                s += &format!("{:?}", rx.ingest_v1(p));
            }
            s
        } else {
            format!("{:?}", rx.ingest_symbol(tag, a.bloc, a.esi, &a.symbole))
        };
        if (i + 1) % l.poll_tous_les == 0 {
            rx.poll().expect("poll");
        }
        if l.observer {
            pas.push(observer(&rx, &issue));
        }
        if dernier_chunk.is_none() {
            if a.bloc == dernier && !bourrage.contains(&a.esi) {
                utiles.insert(a.esi);
            }
            dernier_chunk = prouve(&rx).then_some(i + 1);
        }
        if fini(&rx) {
            fin = Some(i + 1);
        }
    }
    if fin.is_some() {
        let f = rx.finalize().expect("finalisation");
        assert_eq!(f.size, e.donnees.len() as u64);
        let lieu = rx.final_location().expect("fichier publié");
        assert!(
            st.read_file(&lieu).expect("fichier publié") == e.donnees,
            "fichier publié différent de la source"
        );
        pas.push(observer(&rx, "publié"));
    } else {
        assert!(rx.finalize().is_err(), "rien à publier");
        assert!(rx.final_location().is_none());
        assert_ne!(rx.state(), RxState::Complete);
    }
    let voie_courte = rx.short_path_counters();
    drop(rx);
    Trace {
        fin,
        pas,
        dernier_chunk,
        utiles: utiles.len(),
        voie_courte,
        fichiers: fichiers(&st),
    }
}

struct Cas {
    nom: &'static str,
    emission: Emission,
    arrivees: Vec<Arrivee>,
    lecture: Lecture,
}

/// Suites figées, rejouées sur le code de `main` pour établir `REFERENCES`.
fn cas_de_reference() -> Vec<Cas> {
    use Fautes::{Aucune, Part, Rang};
    use Ordre::{Melange, Reparations, Sources};
    let mut v = Vec::new();
    let mut cas = |nom, emission: Emission, o, f, rep, n, lecture| {
        let graine = v.len() as u64 + 1;
        let arrivees = suite(&emission, o, f, rep, n, graine);
        v.push(Cas {
            nom,
            emission,
            arrivees,
            lecture,
        });
    };
    let l = Lecture::default;
    cas("vide", emission(0, 1), Reparations, Aucune, 0, 1100, l());
    cas(
        "55 réparations",
        emission(55, 2),
        Reparations,
        Aucune,
        0,
        1100,
        l(),
    );
    cas("55 sources", emission(55, 2), Sources, Aucune, 0, 1100, l());
    cas("55 mélange", emission(55, 2), Melange, Aucune, 0, 1100, l());
    cas("55, 1 %", emission(55, 2), Melange, Part(100), 0, 1700, l());
    cas(
        "10 Kio, 0,2 %",
        emission(10_240, 3),
        Reparations,
        Part(20),
        0,
        1700,
        l(),
    );
    cas(
        "10 Kio, 1 %",
        emission(10_240, 3),
        Melange,
        Part(100),
        0,
        1700,
        l(),
    );
    cas(
        "100 Kio, 0,2 %",
        emission(102_400, 4),
        Melange,
        Part(20),
        0,
        1700,
        l(),
    );
    cas(
        "100 Kio, 5 % de répétitions",
        emission(102_400, 4),
        Melange,
        Aucune,
        500,
        1700,
        l(),
    );
    // Contre-exemple de la relecture (constat I1) : u = 1 000, le 683e symbole reçu est faux.
    cas(
        "256 000, 683e faux",
        emission(256_000, 5),
        Reparations,
        Rang(682),
        0,
        1700,
        l(),
    );
    cas(
        "256 000, 0,2 %",
        emission(256_000, 5),
        Reparations,
        Part(20),
        0,
        3000,
        l(),
    );
    cas(
        "256 000, 0,5 %",
        emission(256_000, 5),
        Reparations,
        Part(50),
        0,
        3400,
        l(),
    );
    cas(
        "262 144, 1er faux",
        emission(262_144, 6),
        Reparations,
        Rang(0),
        0,
        1700,
        l(),
    );
    cas(
        "300 Kio, 0,04 %",
        emission(307_200, 7),
        Melange,
        Part(4),
        0,
        1700,
        l(),
    );
    // Cinq blocs, un seul bloc gardé en mémoire : évictions et relectures du magasin.
    let serre = Lecture {
        limites: Limits {
            active_decoders: 1,
            tracked_blocks: 2,
            open_segments: 1,
            group_blocks: 2,
            ..Limits::default()
        },
        ..l()
    };
    cas(
        "5 blocs, mémoire serrée",
        emission(1_100_000, 8),
        Melange,
        Aucune,
        100,
        1400,
        serre,
    );
    let reprise = Lecture {
        reouvertures: vec![1, 40, 500, 1023, 1030],
        ..l()
    };
    cas(
        "55, reprises",
        emission(55, 2),
        Melange,
        Rang(0),
        300,
        1700,
        reprise.clone(),
    );
    cas(
        "100 Kio, reprises",
        emission(102_400, 4),
        Melange,
        Part(20),
        300,
        1700,
        reprise,
    );
    let p0 = Lecture {
        limites: Limits {
            assembly_capacity: 4,
            ..Limits::default()
        },
        reouvertures: vec![300],
        fragments: true,
        ..l()
    };
    cas(
        "55 par fragments",
        emission(55, 2),
        Melange,
        Aucune,
        0,
        1700,
        p0,
    );
    // Disque temporaire plafonné à 300 symboles : l'ancien récepteur n'y arrive jamais.
    let plafond = Lecture {
        limites: Limits {
            temp_cap: Some(300 * 276),
            ..Limits::default()
        },
        ..l()
    };
    cas(
        "10 Kio, disque plafonné",
        emission(10_240, 3),
        Melange,
        Aucune,
        0,
        1100,
        plafond,
    );
    cas(
        "bourrage non nul",
        emission_bourrage_non_nul(55, 9),
        Melange,
        Aucune,
        0,
        1300,
        l(),
    );
    cas(
        "racine fausse",
        avec_racine_fausse(emission(55, 2)),
        Reparations,
        Aucune,
        0,
        2200,
        l(),
    );
    v
}

/// Traces du code de `main` (e5cfb7f) : nom du cas, rang du symbole de fin, empreinte de tous les
/// pas et de tous les fichiers.
const REFERENCES: &[(&str, Option<usize>, &str)] = &[
    ("vide", Some(1024), "58226c85044986a755ed7e1a7d71a314"),
    (
        "55 réparations",
        Some(1024),
        "8379ed13a5371000706c4b51800d9b9a",
    ),
    ("55 sources", Some(1024), "8379ed13a5371000706c4b51800d9b9a"),
    ("55 mélange", Some(1024), "8379ed13a5371000706c4b51800d9b9a"),
    ("55, 1 %", None, "b778c0ae74b9730939f758141ebef34d"),
    (
        "10 Kio, 0,2 %",
        Some(1152),
        "f31af1030cd1d061a4d0af079fc8726f",
    ),
    ("10 Kio, 1 %", None, "b58a42add4aee80c5a7bab68e0bedeec"),
    (
        "100 Kio, 0,2 %",
        Some(1408),
        "c9e886ed503055d9ecfbf585c49b6390",
    ),
    (
        "100 Kio, 5 % de répétitions",
        Some(1119),
        "5eb195f103d6831414d0903cd2a17188",
    ),
    (
        "256 000, 683e faux",
        Some(1088),
        "cbb659854a4b747b58687b0c68c7ac12",
    ),
    (
        "256 000, 0,2 %",
        Some(1024),
        "b52a3ed884f375643118b65d1606affe",
    ),
    (
        "256 000, 0,5 %",
        Some(3328),
        "6b3243cda88f0ec449764167165df048",
    ),
    (
        "262 144, 1er faux",
        Some(1088),
        "2118978f471803959ae65f39a634fc8d",
    ),
    (
        "300 Kio, 0,04 %",
        Some(2050),
        "0ccdcb4388785e7e0b18104781b00b8c",
    ),
    (
        "5 blocs, mémoire serrée",
        Some(5206),
        "e3c921d059d3c1f4a81438799c15ea7b",
    ),
    (
        "55, reprises",
        Some(1205),
        "a9a3bf205daaf42ac2ee80b8d3c20e4d",
    ),
    (
        "100 Kio, reprises",
        None,
        "2755db7a800b5bf6dfeb542d08cb3c60",
    ),
    (
        "55 par fragments",
        Some(1181),
        "cd21953d0390ccec3c626f8350ef5cb5",
    ),
    (
        "10 Kio, disque plafonné",
        None,
        "d194250bc83b3130c40d57e4e39bdf0b",
    ),
    ("bourrage non nul", None, "9ddb585911d72bfcb13ec79164325ca4"),
    ("racine fausse", None, "ef16c968b12eee2c57898f9a4d14a17d"),
];

#[test]
fn anciennes_regles_identiques_aux_traces_de_main() {
    let vues: Vec<(&str, Option<usize>, String)> = cas_de_reference()
        .iter()
        .map(|c| {
            let t = recevoir(&c.emission, &c.arrivees, &c.lecture, Regles::Anciennes);
            (c.nom, t.fin, t.empreinte())
        })
        .collect();
    let lignes: Vec<String> = vues.iter().map(|v| format!("    {v:?},")).collect();
    let attendues: Vec<String> = REFERENCES.iter().map(|v| format!("    {v:?},")).collect();
    assert!(
        lignes == attendues,
        "traces différentes de celles de main ; vues :\n{}",
        lignes.join("\n")
    );
}

// ------------------------------------------------------------------ ancien contre nouveau

/// Compare les deux récepteurs sur la même suite et rend leurs traces.
///
/// 1. Le nouveau ne finit jamais plus tard, en symboles reçus.
/// 2. Tant que la voie courte n'a pas prouvé le dernier chunk, TOUT l'observable est identique à
///    chaque pas (compteurs, quarantaines et purges compris) : elle ne laisse aucune trace.
/// 3. Si elle ne le prouve jamais, le contenu du stockage est identique aussi ; si elle le
///    prouve, le stockage final est celui que l'ancien récepteur aurait laissé.
fn comparer(qui: &str, e: &Emission, arrivees: &[Arrivee], l: &Lecture) -> (Trace, Trace) {
    let a = recevoir(e, arrivees, l, Regles::Anciennes);
    let n = recevoir(e, arrivees, l, Regles::Nouvelles);
    let jamais = usize::MAX;
    assert!(
        n.fin.unwrap_or(jamais) <= a.fin.unwrap_or(jamais),
        "{qui} : nouveau {:?} après ancien {:?}",
        n.fin,
        a.fin
    );
    let par_la_voie_courte = n.voie_courte.successes > 0;
    let commun = if par_la_voie_courte {
        n.dernier_chunk.expect("dernier chunk prouvé")
    } else {
        assert_eq!(n.fin, a.fin, "{qui}");
        assert_eq!(n.pas.len(), a.pas.len(), "{qui}");
        n.pas.len()
    };
    for (i, (x, y)) in n.pas.iter().zip(&a.pas).take(commun).enumerate() {
        assert!(x == y, "{qui} : la voie courte se voit au pas {i}");
    }
    if n.fin.is_some() == a.fin.is_some() {
        // Plusieurs chunks : le journal porte les mêmes entrées, dans un autre ordre possible.
        let un_seul = e.manifeste.chunk_count == 1;
        let vus = |t: &Trace| -> Vec<(String, Vec<u8>)> {
            t.fichiers
                .iter()
                .cloned()
                .map(|(p, mut c)| {
                    if p.ends_with("commits.log") && !un_seul {
                        c.sort_unstable();
                    }
                    (p, c)
                })
                .collect()
        };
        assert!(vus(&n) == vus(&a), "{qui} : stockages différents");
    }
    (a, n)
}

#[test]
fn nouveau_jamais_plus_tard_et_sans_trace() {
    for c in cas_de_reference() {
        let (a, n) = comparer(c.nom, &c.emission, &c.arrivees, &c.lecture);
        println!(
            "{:<30} ancien {:>5} nouveau {:>5}  {:?}",
            c.nom,
            a.fin.map_or("-".into(), |f| f.to_string()),
            n.fin.map_or("-".into(), |f| f.to_string()),
            n.voie_courte
        );
    }
}

/// Le contre-exemple de la relecture (constat I1) : 256 000 octets, le 683e symbole est faux.
/// Sans retour aux anciennes règles, le nouveau récepteur finirait après l'ancien.
#[test]
fn contre_exemple_de_la_relecture() {
    let e = emission(256_000, 5);
    let s = suite(&e, Ordre::Reparations, Fautes::Rang(682), 0, 1700, 10);
    let (a, n) = comparer("683e faux", &e, &s, &Lecture::default());
    assert_eq!(a.fin, Some(1088));
    assert!(n.fin <= a.fin);
    assert!(n.voie_courte.jobs > 0, "la voie courte a bien été essayée");
}

/// Balayage à graines fixes, taux de corruption de l'ADR (critère 2).
#[test]
fn balayage_avec_symboles_corrompus() {
    let l = Lecture::default();
    for (i, taille) in [55usize, 10_240, 102_400, 230_000, 256_000, 261_000]
        .into_iter()
        .enumerate()
    {
        let e = emission(taille, 20 + i as u64);
        for part in [5, 20, 100] {
            for ordre in [Ordre::Reparations, Ordre::Melange] {
                let graine = part + i as u64;
                let s = suite(&e, ordre, Fautes::Part(part), 50, 1500, graine);
                comparer(&format!("{taille}, {part}, {ordre:?}"), &e, &s, &l);
            }
        }
    }
}

/// Un symbole corrompu à chaque rang d'arrivée possible, comme le calcul de l'ADR (décision § 1).
/// Long : lancé à la main (`cargo test -p vq-rx --lib -- --ignored balayage_complet`).
#[test]
#[ignore = "long : 1 024 rangs par taille"]
fn balayage_complet_des_rangs() {
    let l = Lecture {
        observer: false,
        ..Lecture::default()
    };
    for u in [1usize, 40, 400, 1000, 1020] {
        let e = emission(u * 256, u as u64);
        let (mut pire_a, mut pire_n, mut plus_tot) = (0, 0, 0);
        for rang in 0..1024 {
            let s = suite(
                &e,
                Ordre::Reparations,
                Fautes::Rang(rang),
                0,
                1300,
                rang as u64,
            );
            let a = recevoir(&e, &s, &l, Regles::Anciennes).fin.expect("ancien");
            let n = recevoir(&e, &s, &l, Regles::Nouvelles)
                .fin
                .expect("nouveau");
            assert!(n <= a, "u = {u}, rang {rang} : {n} après {a}");
            pire_a = pire_a.max(a);
            pire_n = pire_n.max(n);
            plus_tot += usize::from(n < a);
        }
        println!(
            "u = {u:4} : pire ancien {pire_a}, pire nouveau {pire_n}, plus tôt {plus_tot}/1024"
        );
    }
}

// ------------------------------------------------------------------ gain

/// Symboles reçus nécessaires, par taille et par ordre d'arrivée, sans symbole corrompu
/// (critère 1 de l'ADR : au plus u + 2 symboles utiles).
#[test]
fn gain_par_taille() {
    let l = Lecture {
        observer: false,
        ..Lecture::default()
    };
    println!("taille | u | réparations | sources | mélange (reçus ; utiles)");
    for taille in [
        0usize, 1, 55, 255, 256, 257, 10_240, 102_400, 262_143, 262_144, 262_145, 307_200,
    ] {
        let e = emission(taille, taille as u64);
        let u = besoin(&e);
        let k = e.manifeste.symbols_per_block() as usize;
        let mut ligne = format!("{taille} | {u}");
        for ordre in [Ordre::Reparations, Ordre::Sources, Ordre::Melange] {
            let (mut recus, mut utiles) = (Vec::new(), Vec::new());
            for graine in 0..6 {
                let s = suite(&e, ordre, Fautes::Aucune, 0, 1040, graine);
                let t = recevoir(&e, &s, &l, Regles::Nouvelles);
                let fin = t.fin.expect("reçu");
                // Symboles reçus du dernier chunk jusqu'à sa preuve (blocs servis à égalité).
                let c = e.manifeste.chunk_count as usize;
                recus.push(t.dernier_chunk.expect("dernier chunk").div_ceil(c));
                utiles.push(t.utiles);
                assert!(
                    t.utiles <= u + 2,
                    "{taille}, {ordre:?} : {} utiles",
                    t.utiles
                );
                assert!(fin <= c * (k + 4), "{taille}, {ordre:?} : fin {fin}");
                if taille == 0 {
                    assert_eq!(fin, 0, "fichier vide : fin à l'accord");
                }
            }
            recus.sort_unstable();
            utiles.sort_unstable();
            ligne += &format!(
                " | {} à {} ; {} à {}",
                recus[0], recus[5], utiles[0], utiles[5]
            );
        }
        println!("{ligne}");
    }
}

/// Une réparation peut ne rien dire du seul symbole utile (0,4 % des ESI à u = 1) : la suivante
/// termine. Le plafond du décodeur doit compter les zéros fabriqués, sinon elle serait refusée à
/// chaque essai (constat I4 de la relecture).
#[test]
fn premiere_reparation_inutile() {
    let e = emission(55, 2);
    let muettes: Vec<u32> = (1024..12_000)
        .filter(|&esi| e.blocs[0].symbol(esi) == [0; 256])
        .collect();
    assert!(muettes.len() > 5, "{muettes:?}");
    let arrivee = |esi| Arrivee {
        bloc: 0,
        esi,
        symbole: e.blocs[0].symbol(esi),
    };
    let parlante = (1024..).find(|x| !muettes.contains(x)).expect("ESI");
    for n in [1, 5] {
        let mut s: Vec<Arrivee> = muettes[..n].iter().map(|&x| arrivee(x)).collect();
        s.push(arrivee(parlante));
        let t = recevoir(&e, &s, &Lecture::default(), Regles::Nouvelles);
        assert_eq!(t.fin, Some(n + 1));
        assert_eq!(t.voie_courte.jobs, n as u64 + 1);
        assert_eq!(t.voie_courte.merkle_failures, 0);
    }
}

// ------------------------------------------------------------------ jamais un fichier faux

/// Reçoit `s` sous le manifeste de `e` (menteur), exige qu'aucun fichier ne sorte, puis donne au
/// même récepteur une émission honnête : il repart et livre le bon fichier.
fn refuse_puis_repart(qui: &str, e: &Emission, s: &[Arrivee]) -> ShortPathCounters {
    let st = MemoryStorage::new();
    let mut rx = ouvrir(&st, &Lecture::default(), false);
    annoncer(&mut rx, e);
    for a in s {
        rx.ingest_symbol(e.manifeste.tag(), a.bloc, a.esi, &a.symbole);
        rx.poll().expect("poll");
        assert_eq!(rx.chunk_counts().verified, 0, "{qui}");
    }
    assert!(rx.finalize().is_err(), "{qui}");
    assert!(rx.final_location().is_none(), "{qui}");
    let vus = rx.short_path_counters();
    let honnete = emission(700, 77);
    annoncer(&mut rx, &honnete);
    for a in suite(&honnete, Ordre::Reparations, Fautes::Aucune, 0, 5, 1) {
        rx.ingest_symbol(honnete.manifeste.tag(), a.bloc, a.esi, &a.symbole);
        rx.poll().expect("poll");
    }
    rx.finalize().expect("émission honnête reçue ensuite");
    let lieu = rx.final_location().expect("publié");
    assert!(st.read_file(&lieu).expect("lu") == honnete.donnees, "{qui}");
    vus
}

/// Manifeste dont la taille est fausse (racine et SHA-256 du vrai fichier).
fn avec_taille(mut e: Emission, taille: u64) -> Emission {
    let m = &e.manifeste;
    e.manifeste =
        ManifestV1::new(taille, m.file_sha256, m.merkle_root, "essai.bin").expect("manifeste");
    e
}

#[test]
fn taille_annoncee_fausse() {
    for (vraie, annoncee) in [
        (55usize, 40u64),
        (55, 0),
        (55, 56),
        (55, 257),
        (55, 200_000),
        (1000, 300),
        (1000, 999),
        (102_400, 55),
        (102_400, 250_000),
        (0, 1),
    ] {
        let e = avec_taille(emission(vraie, 31), annoncee);
        for ordre in [Ordre::Reparations, Ordre::Sources, Ordre::Melange] {
            let s = suite(&e, ordre, Fautes::Aucune, 0, 1200, vraie as u64);
            let qui = format!("{vraie} annoncé {annoncee}, {ordre:?}");
            let c = refuse_puis_repart(&qui, &e, &s);
            assert_eq!(c.successes, 0, "{qui}");
        }
    }
}

/// Bourrage non nul (émetteur fautif) : refus, sauf si tous les symboles utiles sont arrivés
/// avant tout symbole de bourrage ; le fichier livré est alors exact (ADR 0022, décision § 2).
#[test]
fn bourrage_non_nul() {
    let e = emission_bourrage_non_nul(1000, 9);
    let zone = |esi: u32| (4..1024).contains(&esi);
    // Réparations seules : jamais rien.
    let s = suite(&e, Ordre::Reparations, Fautes::Aucune, 0, 1300, 1);
    let c = refuse_puis_repart("réparations", &e, &s);
    assert_eq!((c.successes, c.nonzero_padding), (0, 0));
    assert!(c.jobs > 0);
    // Un symbole de bourrage vu d'abord : voie fermée, plus aucune tentative.
    let mut s = suite(&e, Ordre::Sources, Fautes::Aucune, 0, 1300, 1);
    s.sort_by_key(|a| !zone(a.esi));
    let c = refuse_puis_repart("bourrage d'abord", &e, &s);
    assert_eq!((c.jobs, c.nonzero_padding), (0, 1));
    // Le symbole à moitié rempli (ESI 3) porte du bourrage non nul : refusé lui aussi.
    let s = suite(&e, Ordre::Sources, Fautes::Aucune, 0, 1300, 1);
    let c = refuse_puis_repart("sources", &e, &s);
    assert_eq!(c.successes, 0);
    assert!(c.merkle_failures > 0);
    // Taille multiple de 256 : pas de symbole à moitié rempli, sources utiles d'abord.
    let e = emission_bourrage_non_nul(1024, 9);
    let t = recevoir(&e, &s_sources(&e), &Lecture::default(), Regles::Nouvelles);
    assert_eq!(t.fin, Some(4));
}

fn s_sources(e: &Emission) -> Vec<Arrivee> {
    suite(e, Ordre::Sources, Fautes::Aucune, 0, 1300, 1)
}

/// Symboles d'un autre fichier : sous leur propre étiquette, ils n'atteignent pas la session ;
/// sous la même étiquette (collision supposée), ils valent des symboles corrompus.
#[test]
fn autre_emission_melee() {
    let e = emission(10_240, 41);
    let autre = emission(10_240, 42);
    let bons = suite(&e, Ordre::Melange, Fautes::Aucune, 0, 1500, 3);
    let intrus = suite(&autre, Ordre::Melange, Fautes::Aucune, 0, 1500, 4);
    let st = MemoryStorage::new();
    let mut rx = ouvrir(&st, &Lecture::default(), false);
    annoncer(&mut rx, &e);
    let mut n = 0;
    for (a, b) in bons.iter().zip(&intrus) {
        rx.ingest_symbol(autre.manifeste.tag(), b.bloc, b.esi, &b.symbole);
        rx.ingest_symbol(e.manifeste.tag(), a.bloc, a.esi, &a.symbole);
        rx.poll().expect("poll");
        n += 1;
        if rx.chunk_counts().verified == 1 {
            break;
        }
    }
    let seul = recevoir(&e, &bons, &Lecture::default(), Regles::Nouvelles);
    assert_eq!(Some(n), seul.fin, "l'autre émission ne compte pas");
    rx.finalize().expect("finalisation");
    let lieu = rx.final_location().expect("publié");
    assert!(st.read_file(&lieu).expect("lu") == e.donnees);
    // Même étiquette, un intrus sur dix : `recevoir` exige le bon fichier ou rien.
    let meles: Vec<Arrivee> = bons
        .iter()
        .zip(&intrus)
        .enumerate()
        .map(|(i, (a, b))| if i % 10 == 9 { b.clone() } else { a.clone() })
        .collect();
    comparer("intrus", &e, &meles, &Lecture::default());
}

// ------------------------------------------------------------------ magasin et reprise

/// Réception commencée par une version et finie par l'autre, dans les deux sens, sur le même
/// magasin. Corruption forte : la voie courte est tentée et échoue sans cesse ; tout l'observable
/// reste, pas à pas, celui de l'ancien récepteur.
#[test]
fn magasin_partage_avec_l_ancienne_version() {
    let l = Lecture {
        reouvertures: vec![410, 420, 700, 701, 1000, 1200],
        ..Lecture::default()
    };
    let e = emission(102_400, 4);
    let s = suite(&e, Ordre::Reparations, Fautes::Part(2000), 200, 1300, 6);
    let a = recevoir(&e, &s, &l, Regles::Anciennes);
    for r in [
        Regles::Alternees,
        Regles::AlterneesAnciennesDabord,
        Regles::Nouvelles,
    ] {
        let n = recevoir(&e, &s, &l, r);
        assert_eq!((a.fin, n.fin), (None, None));
        assert!(a.pas == n.pas, "{r:?} : la voie courte se voit");
        assert!(a.fichiers == n.fichiers, "{r:?} : magasins différents");
    }
    let n = recevoir(&e, &s, &Lecture::default(), Regles::Nouvelles);
    assert!(n.voie_courte.merkle_failures > 50, "{:?}", n.voie_courte);

    // Interrompue avant d'avoir assez de symboles : mêmes fichiers, octet pour octet.
    let s = suite(&e, Ordre::Melange, Fautes::Aucune, 0, 300, 6);
    let a = recevoir(&e, &s, &Lecture::default(), Regles::Anciennes);
    let n = recevoir(&e, &s, &Lecture::default(), Regles::Nouvelles);
    assert!(a.pas == n.pas && a.fichiers == n.fichiers);

    // Magasin de l'ancienne version, 500 symboles : la nouvelle finit à l'ouverture.
    let l = Lecture {
        reouvertures: vec![500],
        ..Lecture::default()
    };
    let petit = emission(10_240, 3);
    let s = suite(&petit, Ordre::Melange, Fautes::Aucune, 0, 1100, 7);
    let n = recevoir(&petit, &s, &l, Regles::AlterneesAnciennesDabord);
    assert_eq!(n.fin, Some(500), "à la réouverture, sans symbole de plus");

    // Commencée par la nouvelle (39 symboles, il en faut 40), finie par l'ancienne.
    let l = Lecture {
        reouvertures: vec![39],
        ..Lecture::default()
    };
    let s = suite(&petit, Ordre::Reparations, Fautes::Aucune, 0, 1100, 7);
    let n = recevoir(&petit, &s, &l, Regles::Alternees);
    let a = recevoir(&petit, &s, &l, Regles::Anciennes);
    assert_eq!(n.fin, Some(1024));
    assert!(a.pas == n.pas && a.fichiers == n.fichiers);
}

/// Fichier fini par la voie courte, rouvert par l'ancienne version : session COMPLETE, fichier
/// publié relu, journal et arborescence identiques à ceux de l'ancienne.
#[test]
fn session_finie_par_la_voie_courte_relue_par_l_ancienne() {
    for taille in [0usize, 55, 102_400] {
        let e = emission(taille, 5);
        let s = suite(&e, Ordre::Reparations, Fautes::Aucune, 0, 1100, 1);
        let st = MemoryStorage::new();
        let mut rx = ouvrir(&st, &Lecture::default(), false);
        annoncer(&mut rx, &e);
        for a in &s {
            rx.poll().expect("poll");
            if rx.chunk_counts().verified == 1 {
                break;
            }
            rx.ingest_symbol(e.manifeste.tag(), 0, a.esi, &a.symbole);
        }
        // Interrompue entre la preuve du chunk et la publication : l'ancienne publie.
        drop(rx);
        let mut rx = ouvrir(&st, &Lecture::default(), true);
        annoncer(&mut rx, &e);
        assert_eq!(rx.state(), RxState::FinalVerify, "{taille}");
        rx.finalize().expect("publication par l'ancienne");
        drop(rx);
        let a = recevoir(&e, &s, &Lecture::default(), Regles::Anciennes);
        assert!(
            fichiers(&st) == a.fichiers,
            "{taille} : fichiers différents"
        );
        let mut rx = ouvrir(&st, &Lecture::default(), true);
        annoncer(&mut rx, &e);
        assert_eq!(rx.state(), RxState::Complete, "{taille}");
    }
}

/// Un chunk prouvé par la voie courte puis altéré sur le disque : révoqué à la finalisation, il
/// redevient à recevoir et la voie courte le reprend.
#[test]
fn chunk_altere_apres_la_preuve() {
    let e = emission(1000, 12);
    let st = MemoryStorage::new();
    let mut rx = ouvrir(&st, &Lecture::default(), false);
    annoncer(&mut rx, &e);
    let s = suite(&e, Ordre::Reparations, Fautes::Aucune, 0, 20, 1);
    let donner = |rx: &mut Receiver, de: usize| {
        for a in &s[de..de + 10] {
            rx.ingest_symbol(e.manifeste.tag(), 0, a.esi, &a.symbole);
            rx.poll().expect("poll");
        }
    };
    donner(&mut rx, 0);
    assert_eq!(rx.state(), RxState::FinalVerify);
    let part = rx.session_location().expect("session").join("file.part");
    st.write_file(&part, &[7; 1000]).expect("altération");
    assert!(rx.finalize().is_err());
    donner(&mut rx, 10);
    rx.finalize().expect("finalisation");
    let lieu = rx.final_location().expect("publié");
    assert!(st.read_file(&lieu).expect("lu") == e.donnees);
}

/// Bloc absent de la mémoire (LRU serrés) : la voie courte relit le magasin sans déranger les LRU.
#[test]
fn bloc_evince_relu_du_magasin() {
    let e = emission(1_100_000, 8);
    let s = suite(&e, Ordre::Melange, Fautes::Aucune, 0, 1040, 5);
    let l = Lecture {
        limites: Limits {
            active_decoders: 1,
            tracked_blocks: 2,
            open_segments: 1,
            group_blocks: 2,
            ..Limits::default()
        },
        ..Lecture::default()
    };
    let (a, n) = comparer("mémoire serrée", &e, &s, &l);
    assert_eq!(n.voie_courte.successes, 1);
    assert!(n.dernier_chunk < a.dernier_chunk);
    // Tentatives rejetées sans cesse, entre des symboles d'autres blocs : ni relecture comptée, ni
    // éviction, ni ordre des LRU changés.
    let e = emission(600_000, 8);
    let s = suite(&e, Ordre::Reparations, Fautes::Part(1500), 0, 1040, 6);
    for (active_decoders, tracked_blocks) in [(1, 2), (2, 2)] {
        let l = Lecture {
            limites: Limits {
                active_decoders,
                tracked_blocks,
                ..l.limites.clone()
            },
            poll_tous_les: 13,
            ..l.clone()
        };
        let (_, n) = comparer("rejets en mémoire serrée", &e, &s, &l);
        assert_eq!(n.voie_courte.successes, 0);
        assert!(n.voie_courte.jobs > 8, "{:?}", n.voie_courte);
    }
}

/// Stockage en mémoire dont certaines opérations échouent toujours.
struct Capricieux {
    st: MemoryStorage,
    panne: Panne,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Panne {
    /// fsync de file.part.
    Donnees,
    /// fsync de commits.log, une fois créé.
    Journal,
    /// Ouverture d'un segment en lecture seule.
    Relecture,
}

struct FichierCapricieux(Box<dyn StorageFile>);

fn panne() -> io::Error {
    io::Error::other("panne simulée")
}

impl StorageFile for FichierCapricieux {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
    fn seek(&mut self, pos: io::SeekFrom) -> io::Result<u64> {
        self.0.seek(pos)
    }
    fn size(&self) -> io::Result<u64> {
        self.0.size()
    }
    fn set_len(&self, size: u64) -> io::Result<()> {
        self.0.set_len(size)
    }
    fn sync_all(&self) -> io::Result<()> {
        self.0.sync_all()
    }
    fn sync_data(&self) -> io::Result<()> {
        Err(panne())
    }
    fn try_clone(&self) -> io::Result<Box<dyn StorageFile>> {
        self.0.try_clone()
    }
}

impl Storage for Capricieux {
    fn create_dir_all(&mut self, dir: &StorePath) -> io::Result<()> {
        self.st.create_dir_all(dir)
    }
    fn list(&mut self, dir: &StorePath, visit: &mut ListVisitor<'_>) -> io::Result<()> {
        self.st.list(dir, visit)
    }
    fn open(&mut self, path: &StorePath, mode: OpenMode) -> io::Result<Box<dyn StorageFile>> {
        let nom = path.name().unwrap_or_default();
        if self.panne == Panne::Relecture && nom.ends_with(".seg") && mode == OpenMode::READ {
            return Err(panne());
        }
        let f = self.st.open(path, mode)?;
        let vise = match self.panne {
            Panne::Donnees => nom == "file.part",
            Panne::Journal => nom == "commits.log",
            Panne::Relecture => false,
        };
        Ok(if vise {
            Box::new(FichierCapricieux(f))
        } else {
            f
        })
    }
    fn exists(&self, path: &StorePath) -> bool {
        self.st.exists(path)
    }
    fn size(&self, path: &StorePath) -> io::Result<u64> {
        self.st.size(path)
    }
    fn rename(&mut self, from: &StorePath, to: &StorePath) -> io::Result<()> {
        self.st.rename(from, to)
    }
    fn remove_file(&mut self, path: &StorePath) -> io::Result<()> {
        self.st.remove_file(path)
    }
    fn remove_dir_all(&mut self, dir: &StorePath) -> io::Result<()> {
        self.st.remove_dir_all(dir)
    }
    fn sync_dir(&mut self, dir: &StorePath) -> io::Result<()> {
        self.st.sync_dir(dir)
    }
}

/// Panne du stockage pendant une tentative de la voie courte : la tentative est abandonnée, la
/// session n'est pas suspendue et rien ne s'en voit ; l'erreur apparaît au symbole où l'ancien
/// récepteur la rencontre.
#[test]
fn panne_du_stockage_pendant_la_voie_courte() {
    let e = emission(10_240, 3);
    let s = suite(&e, Ordre::Reparations, Fautes::Aucune, 0, 1030, 2);
    for p in [Panne::Donnees, Panne::Journal, Panne::Relecture] {
        let limites = Limits {
            fsync_interval_ms: u64::MAX,
            ..Limits::default()
        };
        let pas = |sans_voie_courte: bool| {
            // Magasin rouvert. Relecture : il a déjà de quoi finir, tentative dès l'ouverture.
            let deja = if p == Panne::Relecture { 45 } else { 30 };
            let st = MemoryStorage::new();
            let l = Lecture::default();
            let mut rx = ouvrir(&st, &l, sans_voie_courte);
            annoncer(&mut rx, &e);
            for a in &s[..deja] {
                rx.ingest_symbol(e.manifeste.tag(), 0, a.esi, &a.symbole);
            }
            drop(rx);
            let st = Capricieux { st, panne: p };
            let mut rx = Receiver::with_storage(Box::new(st), limites.clone()).expect("ouverture");
            if sans_voie_courte {
                rx.disable_short_path_for_tests();
            }
            annoncer(&mut rx, &e);
            let r = format!("{:?}", rx.poll());
            let mut pas = vec![observer(&rx, &r)];
            for a in &s[deja..] {
                let i = format!(
                    "{:?}",
                    rx.ingest_symbol(e.manifeste.tag(), 0, a.esi, &a.symbole)
                );
                let r = format!("{:?}", rx.poll());
                pas.push(observer(&rx, &(i + &r)));
            }
            (pas, rx.state(), rx.short_path_counters())
        };
        let (a, etat_a, _) = pas(true);
        let (n, etat_n, c) = pas(false);
        println!("{p:?} : {etat_n:?} {c:?}");
        assert!(c.io_failures > 0, "{p:?} : {c:?}");
        assert_eq!((etat_a, etat_n), (RxState::Error, RxState::Error), "{p:?}");
        let ecart = a.iter().zip(&n).position(|(x, y)| x != y);
        assert_eq!(ecart, None, "{p:?} : la voie courte se voit");
    }
}

/// Fils de décodage : mêmes fichiers, avec un `poll` qui n'attend pas.
#[cfg(feature = "threads")]
#[test]
fn avec_fils_de_decodage() {
    for fils in [1, 2] {
        let l = Lecture {
            limites: Limits {
                worker_threads: fils,
                ..Limits::default()
            },
            ..Lecture::default()
        };
        for (taille, part) in [
            (0usize, 0),
            (55, 0),
            (10_240, 100),
            (256_000, 20),
            (307_200, 4),
        ] {
            let e = emission(taille, 60);
            let s = suite(&e, Ordre::Melange, Fautes::Part(part), 0, 1700, 2);
            let st = MemoryStorage::new();
            let mut rx = ouvrir(&st, &l, false);
            annoncer(&mut rx, &e);
            for a in &s {
                rx.ingest_symbol(e.manifeste.tag(), a.bloc, a.esi, &a.symbole);
                rx.poll().expect("poll");
            }
            rx.run_until_idle().expect("décodage");
            // Avec des symboles faux, l'issue dépend des fils ; le contenu, jamais.
            match rx.finalize() {
                Ok(_) => {
                    let lieu = rx.final_location().expect("publié");
                    assert!(st.read_file(&lieu).expect("lu") == e.donnees, "{taille}");
                }
                Err(err) => assert!(part > 0, "{taille} : {err}"),
            }
        }
    }
}

/// Fils de décodage : un travail de la voie courte lancé à K - 1 symboles peut rendre son résultat
/// avec celui des règles ordinaires, lancé au K-ième. Le chunk n'est commité qu'une fois, dans les
/// deux ordres d'arrivée.
#[test]
fn deux_resultats_pour_le_meme_chunk() {
    let e = emission(10_240, 3);
    let s = suite(&e, Ordre::Reparations, Fautes::Aucune, 0, 1024, 2);
    for ordinaire_d_abord in [false, true] {
        let mut st = MemoryStorage::new();
        let dir = StorePath::root().join("session");
        let mut c = Counters::default();
        let mut session = Session::create(
            &mut st,
            &dir,
            e.manifeste.clone(),
            &e.manifeste.to_bytes(),
            &Limits::default(),
            0,
        )
        .expect("session");
        let mut travaux = Vec::new();
        for a in &s {
            session.ingest(&mut st, 0, a.esi, &a.symbole, 0, &mut c);
            // Le premier travail part au 1 023e symbole ; l'autre, au 1 024e, sans l'attendre.
            if c.symbols_unique >= 1023 {
                travaux.extend(session.next_job(&mut st, &mut c).expect("travail"));
            }
        }
        assert_eq!(
            travaux.iter().map(|t| t.short).collect::<Vec<_>>(),
            [true, false]
        );
        let mut resultats: Vec<_> = travaux.iter().map(run_job_guarded).collect();
        if ordinaire_d_abord {
            resultats.reverse();
        }
        session
            .apply(&mut st, resultats, &mut c)
            .expect("résultats");
        assert!(session.all_verified());
        assert_eq!((c.chunks_committed, c.decode_successes), (1, 1));
        assert_eq!((c.decode_jobs, c.decode_attempts), (1, 1));
        assert_eq!(session.verified_bytes(), 10_240);
        let f = session.finalize(&mut st, &mut c).expect("finalisation");
        assert_eq!(f.size, 10_240);
    }
}

/// Tous les symboles sont faux jusqu'à la purge ordinaire du bloc : elle survient au même symbole
/// que chez l'ancien récepteur, puis la voie courte repart de zéro avec les symboles suivants.
#[test]
fn la_purge_rearme_la_voie_courte() {
    let e = emission(10_240, 3);
    let mut s = suite(&e, Ordre::Reparations, Fautes::Part(10_000), 0, 2100, 2);
    let mut purges = Vec::new();
    for sans_voie_courte in [true, false] {
        let mut rx = ouvrir(&MemoryStorage::new(), &Lecture::default(), sans_voie_courte);
        annoncer(&mut rx, &e);
        for (i, a) in s.iter().enumerate() {
            rx.ingest_symbol(e.manifeste.tag(), 0, a.esi, &a.symbole);
            rx.poll().expect("poll");
            if rx.counters().quarantine_purges == 1 {
                purges.push(i + 1);
                break;
            }
        }
        // Tentatives bornées : quinze au plus par cycle de purge (ADR 0022, décision § 1).
        assert!(rx.short_path_counters().jobs <= 15);
    }
    assert_eq!(purges.len(), 2);
    assert_eq!(purges[0], purges[1]);
    s.truncate(purges[0]);
    s.extend(suite(&e, Ordre::Reparations, Fautes::Aucune, 0, 60, 3));
    let t = recevoir(&e, &s, &Lecture::default(), Regles::Nouvelles);
    let apres = t.fin.expect("reçu") - purges[0];
    assert!(
        (40..=42).contains(&apres),
        "{apres} symboles après la purge"
    );
}

// ------------------------------------------------------------------ ordre et arrêt des travaux

/// Session seule, sans récepteur : les travaux sont pris et rendus à la main.
struct Banc {
    st: MemoryStorage,
    session: Session,
    c: Counters,
}

impl Banc {
    fn neuf(e: &Emission) -> Banc {
        let mut st = MemoryStorage::new();
        let session = Session::create(
            &mut st,
            &StorePath::root().join("session"),
            e.manifeste.clone(),
            &e.manifeste.to_bytes(),
            &Limits::default(),
            0,
        )
        .expect("session");
        Banc {
            st,
            session,
            c: Counters::default(),
        }
    }

    fn donner(&mut self, bloc: u32, esi: u32, s: &[u8; 256]) {
        self.session
            .ingest(&mut self.st, bloc, esi, s, 0, &mut self.c);
    }

    fn reparations(&mut self, e: &Emission, bloc: u32, esis: std::ops::Range<u32>) {
        for esi in esis {
            self.donner(bloc, esi, &e.blocs[bloc as usize].symbol(esi));
        }
    }

    fn travail(&mut self) -> Option<DecodeJob> {
        self.session
            .next_job(&mut self.st, &mut self.c)
            .expect("travail")
    }

    fn rendre(&mut self, r: DecodeResult) {
        self.session
            .apply(&mut self.st, vec![r], &mut self.c)
            .expect("résultat");
    }
}

/// À K symboles stockés, la voie courte s'arrête, même si elle était prête ; que les règles
/// ordinaires puissent essayer (K symboles utilisables) ou non (deux versions du même).
#[test]
fn arret_a_k_symboles_stockes() {
    let e = emission(10_240, 3);
    let mut b = Banc::neuf(&e);
    b.reparations(&e, 0, 2000..3024);
    assert!(!b.travail().expect("travail ordinaire").short);
    assert!(b.travail().is_none(), "voie courte arrêtée à K");

    let mut b = Banc::neuf(&e);
    b.reparations(&e, 0, 2000..3022);
    let mut s = e.blocs[0].symbol(5000);
    b.donner(0, 5000, &s);
    s[0] ^= 1;
    b.donner(0, 5000, &s);
    assert_eq!((b.c.symbols_unique, b.c.symbol_conflicts), (1023, 1));
    assert!(b.travail().is_none(), "K stockés, K - 2 utilisables");
}

/// Un bloc prêt des règles ordinaires passe avant la voie courte, même prête la première.
#[test]
fn la_voie_courte_passe_apres_les_blocs_prets() {
    let e = emission(307_200, 7);
    let mut b = Banc::neuf(&e);
    b.reparations(&e, 1, 2000..2200);
    b.reparations(&e, 0, 2000..3030);
    let vus: Vec<(u32, bool)> = std::iter::from_fn(|| b.travail())
        .map(|t| (t.block, t.short))
        .collect();
    assert_eq!(vus, [(0, false), (1, true)]);
}

/// Un seul travail de la voie courte à la fois ; le suivant part au résultat du premier.
#[test]
fn un_seul_travail_court_a_la_fois() {
    let e = avec_racine_fausse(emission(10_240, 3));
    let mut b = Banc::neuf(&e);
    b.reparations(&e, 0, 2000..2040);
    let premier = b.travail().expect("premier travail");
    assert!(premier.short);
    for esi in 2040..2240 {
        b.reparations(&e, 0, esi..esi + 1);
        assert!(b.travail().is_none(), "un travail est déjà en vol");
    }
    b.rendre(run_job_guarded(&premier));
    let second = b.travail().expect("second travail");
    assert!(second.short && second.symbols.len() == 240);
    assert!(b.travail().is_none());
}

/// Symbole en conflit : écarté tant que le vote n'est pas tranché, puis seule la version retenue
/// est donnée au décodeur, et le vote tranché lève l'attente.
#[test]
fn seule_la_version_retenue_est_decodee() {
    let e = emission(55, 2);
    let bon = e.blocs[0].symbol(3000);
    let mut faux = bon;
    faux[7] ^= 0x10;
    let mut b = Banc::neuf(&e);
    b.donner(0, 3000, &faux);
    let t = b.travail().expect("première version seule");
    assert_eq!(t.symbols, [(3000, faux)]);
    b.rendre(run_job_guarded(&t));
    for _ in 0..2 {
        b.donner(0, 3000, &bon);
        assert!(b.travail().is_none(), "vote non tranché");
    }
    b.donner(0, 3000, &bon);
    let t = b.travail().expect("vote tranché");
    assert_eq!(t.symbols, [(3000, bon)]);
    b.rendre(run_job_guarded(&t));
    assert!(b.session.all_verified());
}

/// À la réouverture, les symboles relus sont comptés et contrôlés : trop peu d'utiles, pas de
/// travail ; un bourrage non nul ferme la voie.
#[test]
fn relecture_du_magasin_controlee() {
    let l = Lecture::default();
    let rouvrir = |e: &Emission, esis: &[u32]| {
        let st = MemoryStorage::new();
        let mut rx = ouvrir(&st, &l, true);
        annoncer(&mut rx, e);
        for &esi in esis {
            rx.ingest_symbol(e.manifeste.tag(), 0, esi, &e.blocs[0].symbol(esi));
        }
        drop(rx);
        let mut rx = ouvrir(&st, &l, false);
        annoncer(&mut rx, e);
        rx.poll().expect("poll");
        rx
    };
    // 30 utiles et 20 symboles de bourrage stockés ; il en faut 40 utiles.
    let e = emission(10_240, 3);
    let esis: Vec<u32> = (100..120).chain(2000..2030).collect();
    let mut rx = rouvrir(&e, &esis);
    assert_eq!(rx.short_path_counters(), ShortPathCounters::default());
    for esi in 2030..2040 {
        assert_eq!(rx.chunk_counts().verified, 0);
        rx.ingest_symbol(e.manifeste.tag(), 0, esi, &e.blocs[0].symbol(esi));
        rx.poll().expect("poll");
    }
    assert_eq!(rx.chunk_counts().verified, 1);
    // Tous les symboles utiles sont là, avec un symbole de bourrage non nul.
    let e = emission_bourrage_non_nul(1024, 9);
    let rx = rouvrir(&e, &[0, 1, 2, 3, 500]);
    let c = rx.short_path_counters();
    assert_eq!((c.jobs, c.nonzero_padding), (0, 1));
    assert_eq!(rx.chunk_counts().verified, 0);
}

/// Résultat d'un travail court rendu à une autre session : `stale_results` ne bouge pas, puisque
/// l'ancien récepteur n'aurait rien lancé. Un résultat ordinaire y est toujours compté.
#[test]
fn resultat_court_d_une_autre_session_non_compte() {
    let e = emission(10_240, 3);
    let mut a = Banc::neuf(&e);
    a.reparations(&e, 0, 2000..2040);
    let court = run_job_guarded(&a.travail().expect("travail court"));
    a.reparations(&e, 0, 2040..3024);
    let ordinaire = run_job_guarded(&a.travail().expect("travail ordinaire"));
    assert!(court.short && !ordinaire.short);
    let mut b = Banc::neuf(&emission(10_240, 4));
    b.rendre(court);
    assert_eq!(b.c, Counters::default());
    b.rendre(ordinaire);
    assert_eq!(b.c.stale_results, 1);
    assert!(!b.session.all_verified());
}

/// Une panique de la bibliothèque ne dit pas combien d'essais elle a coûté : elle est comptée au
/// plafond pour un travail entier. Quinze paniques ferment donc la voie jusqu'à la purge.
#[test]
fn les_paniques_comptent_au_plafond() {
    let e = emission(55, 2);
    let mut b = Banc::neuf(&e);
    let mut lances = 0;
    for esi in 2000..3000 {
        b.reparations(&e, 0, esi..esi + 1);
        if let Some(t) = b.travail() {
            lances += 1;
            let mut r = run_job_guarded(&t);
            r.verdict = Verdict::NeedMore;
            (r.attempts, r.panicked) = (1, true);
            b.rendre(r);
        }
    }
    assert_eq!(lances, 15);
}

/// Dispute de votes sur un bloc sans cesse évincé de la mémoire, puis relu du magasin : le plafond
/// tient aussi.
#[test]
fn plafond_tenu_pour_un_bloc_evince() {
    let e = avec_racine_fausse(emission(300_000, 8));
    let tag = e.manifeste.tag();
    let l = Lecture {
        limites: Limits {
            active_decoders: 1,
            ..Limits::default()
        },
        ..Lecture::default()
    };
    let mut rx = ouvrir(&MemoryStorage::new(), &l, false);
    annoncer(&mut rx, &e);
    let besoin = besoin(&e) as u32;
    for esi in 2000..2000 + besoin + 10 {
        rx.ingest_symbol(tag, 1, esi, &e.blocs[1].symbol(esi));
    }
    let a = e.blocs[1].symbol(9000);
    let mut b = a;
    b[0] ^= 1;
    for s in [&a, &b, &a] {
        rx.ingest_symbol(tag, 1, 9000, s);
    }
    // Le bloc 0 prend la seule place en mémoire.
    rx.ingest_symbol(tag, 0, 0, &e.blocs[0].symbol(0));
    for i in 0..400 {
        rx.ingest_symbol(tag, 1, 9000, if i % 2 == 0 { &a } else { &b });
        rx.poll().expect("poll");
    }
    let c = rx.short_path_counters();
    assert_eq!(c.attempts, 180, "{c:?}");
    assert_eq!(rx.counters().hot_evictions, 1);
}
