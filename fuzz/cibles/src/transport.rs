//! Transport : code fontaine, récepteur persistant (paquets, blocs FF1), reprise d'une session
//! relue du stockage.
//!
//! Propriété commune, vérifiée par [`publie`] : quoi qu'il arrive, un fichier publié a la taille et
//! le SHA-256 que son manifeste annonce.

use std::cell::{Cell, RefCell};
use std::io::Read;
use std::rc::Rc;

use sha2::{Digest, Sha256};
use vq_ff1::Ff1CodeSet;
use vq_fountain::{BlockDecoder, BlockEncoder};
use vq_rx::ff1::Ff1Ingest;
use vq_rx::{ChunkState, Limits, MemoryStorage, Receiver, ResumeRule, RxError, StorePath, MIB};
use vq_wire::{crc32c, BulkV2, ManifestV1, PacketV1};

use crate::emetteur::{contenu, Contenu, CONTENUS};
use crate::lecture::{Alea, Lecture};

/// Opérations au plus par entrée : borne la durée d'un essai.
const MAX_OPS: usize = 64;

thread_local! {
    /// Fichiers publiés et contrôlés par [`publie`] sur ce fil : les essais s'en servent pour
    /// vérifier que les graines vont jusqu'au bout de la réception.
    pub static PUBLICATIONS: Cell<u64> = const { Cell::new(0) };
}

/// Limites du récepteur des cibles : celles du produit, sauf les tailles (fichier de 1 Mio au
/// plus : le stockage est en mémoire) et de petites capacités pour atteindre les évictions.
fn limites(l: &mut Lecture<'_>) -> Limits {
    let choix = l.u8();
    let petit = choix & 1 == 1;
    Limits {
        max_file_size: MIB,
        prebuffer_bytes: if petit { 4 * 256 } else { MIB as usize },
        assembly_capacity: if petit { 2 } else { 64 },
        tracked_blocks: if petit { 1 } else { 8 },
        active_decoders: 1 + usize::from(choix >> 1 & 1),
        group_blocks: 1 + u32::from(choix >> 2 & 3),
        open_segments: 1,
        extra_symbols_per_block: if choix & 0x10 != 0 { 8 } else { 1100 },
        temp_cap: (choix & 0x20 != 0).then_some(64 * 268),
        reverify_on_open: choix & 0x40 != 0,
        ..Limits::default()
    }
}

/// Récepteur sur un stockage en mémoire.
pub fn recepteur(l: &mut Lecture<'_>) -> (Receiver, MemoryStorage) {
    let st = MemoryStorage::new();
    let rx = Receiver::with_storage(Box::new(st.clone()), limites(l)).expect("récepteur");
    (rx, st)
}

/// Accorde le manifeste en attente, s'il y en a un.
pub fn accorde(rx: &mut Receiver) {
    if let Some(m) = rx.pending_manifest() {
        assert!(m.file_size <= rx.limits().max_file_size);
        crate::contenu::verifie_nom(&m.name);
        let _ = rx.confirm(m.manifest_id);
    }
}

/// Termine la réception si c'est possible. Un fichier rendu est relu : sa taille et son SHA-256
/// doivent être ceux du manifeste de la session. Rend vrai si un fichier est publié.
pub fn publie(rx: &mut Receiver) -> bool {
    let _ = rx.run_until_idle();
    let p = rx.snapshot();
    assert!(p.verified_bytes <= p.file_size || p.manifest.is_none());
    assert!(p.symbols_useful <= p.symbols_needed);
    p.to_json().expect("instantané JSON");
    // Panique de la bibliothèque RaptorQ : le récepteur natif la rattrape, un module WebAssembly ne
    // le peut pas.
    assert_eq!(
        p.counters.decode_panics, 0,
        "panique de la bibliothèque RaptorQ"
    );
    let Ok(f) = rx.finalize() else { return false };
    let m = rx.snapshot().manifest.expect("session active");
    let mut lu = Vec::new();
    rx.open_final_file()
        .expect("fichier publié")
        .read_to_end(&mut lu)
        .expect("lecture");
    let sha: [u8; 32] = Sha256::digest(&lu).into();
    assert_eq!(sha, m.file_sha256, "fichier publié au SHA-256 faux");
    assert_eq!((f.sha256, f.size), (sha, lu.len() as u64));
    assert_eq!(m.file_size, f.size);
    crate::contenu::verifie_nom(&f.safe_name);
    PUBLICATIONS.with(|p| p.set(p.get() + 1));
    true
}

/// Code fontaine : un petit bloc, des symboles justes, perdus ou altérés.
///
/// Propriétés : sans altération, un bloc rendu est le bon, et K sources suffisent toujours ; avec
/// altération, le décodeur s'arrête sans paniquer (la preuve de Merkle juge ensuite).
pub fn cible_fontaine(data: &[u8]) {
    let mut l = Lecture::new(data);
    let longueur = 4 * (1 + l.parmi(4_096));
    let record = Alea::new(l.u64()).octets(longueur);
    let enc = BlockEncoder::new(&record).expect("codeur");
    let mut dec = BlockDecoder::new(longueur as u64).expect("décodeur");
    let k = enc.k();
    assert_eq!((dec.k(), k), (k, (longueur as u32).div_ceil(256)));
    let mut faux = false;
    for _ in 0..4 * MAX_OPS {
        if l.fini() {
            break;
        }
        match l.u8() % 8 {
            // Une suite de symboles justes.
            0..=3 => {
                let debut = if l.oui() { l.u32() } else { u32::from(l.u8()) };
                // Près de u32::MAX, la suite s'arrête au dernier identifiant : pas de dépassement ici.
                let nombre = 1 + l.parmi(16) as u32;
                for esi in (0..nombre).filter_map(|i| debut.checked_add(i)) {
                    if let Ok(s) = enc.try_symbol(esi) {
                        dec.push(esi, &s);
                    }
                }
            }
            // Un symbole altéré, ou inventé.
            4 | 5 => {
                let esi = l.u32() & 0x00ff_ffff;
                let juste = enc.symbol(esi);
                let mut s = if l.oui() { juste } else { l.tableau() };
                l.altere(&mut s, 4);
                if !dec.contains(esi) && s != juste {
                    dec.push(esi, &s);
                    faux |= dec.contains(esi);
                }
            }
            6 => {
                dec.remove(l.u32());
            }
            _ => {
                if let Some(r) = dec.try_decode() {
                    assert!(faux || r == record, "bloc faux sans symbole faux");
                    assert_eq!(r.len(), longueur);
                }
            }
        }
        assert!(dec.symbols_received() <= k + k.max(64));
    }
    let _ = dec.try_decode();
    let mut dec = BlockDecoder::new(longueur as u64).expect("décodeur");
    for esi in 0..k {
        dec.push(esi, &enc.symbol(esi));
    }
    assert_eq!(dec.try_decode().as_deref(), Some(&record[..]));
}

/// Paquets V1 et V2 remis au récepteur persistant, du fil au fichier publié.
///
/// Propriété : [`publie`] ; de plus, un contenu dont tous les symboles justes sont ensuite donnés à
/// un récepteur neuf est publié (l'entrée ne peut pas avoir abîmé le matériel de la cible).
pub fn cible_recepteur_v1(data: &[u8]) {
    let mut l = Lecture::new(data);
    let (mut rx, _st) = recepteur(&mut l);
    let mut c = contenu(l.parmi(CONTENUS));
    let mut t = 0u64;
    for _ in 0..MAX_OPS {
        if l.fini() {
            break;
        }
        match l.u8() % 12 {
            0 => c = contenu(l.parmi(CONTENUS)),
            // Manifeste en huit fragments, l'un d'eux altéré à l'occasion.
            1 => {
                let gate = l.parmi(16);
                for f in 0..8u8 {
                    let o = usize::from(f) * 32;
                    let mut p: [u8; 32] = c.octets[o..o + 32].try_into().expect("32 octets");
                    if gate == usize::from(f) {
                        l.altere(&mut p, 2);
                    }
                    rx.ingest_v1(&PacketV1::manifest(c.tag, f, p).expect("fragment"));
                }
            }
            // Symbole en huit fragments : certains manquent, un autre est altéré.
            2 | 3 => {
                let (bloc, esi) = (u32::from(l.u8()), u32::from(l.u16()));
                let mut s = c.symbole(bloc, esi);
                let bloc = bloc % c.manifeste.chunk_count;
                let presents = l.u8();
                if l.oui() {
                    l.altere(&mut s, 2);
                }
                for f in (0..8u8).filter(|f| presents >> f & 1 == 1) {
                    let o = usize::from(f) * 32;
                    let p = s[o..o + 32].try_into().expect("32 octets");
                    rx.ingest_v1(&PacketV1::data(c.tag, bloc, esi, f, p).expect("fragment"));
                }
            }
            // Suite de symboles entiers.
            4 | 5 => symboles(&mut l, &mut rx, &c),
            // Mot V1 passé par le fil avec des octets faux.
            6 => {
                let mut mot = if l.oui() {
                    let p: [u8; 32] = l.tableau();
                    match PacketV1::data(c.tag, l.u32(), l.u32() >> 8, l.u8() & 7, p) {
                        Ok(p) => p.to_wire(),
                        Err(_) => l.tableau(),
                    }
                } else {
                    PacketV1::idle(c.tag).to_wire()
                };
                l.altere(&mut mot, 20);
                if let Ok((p, _)) = PacketV1::from_wire(&mot, &[]) {
                    rx.ingest_v1(&p);
                }
            }
            // Paquet V2, champs quelconques.
            7 => {
                let mut m = l.tableau::<288>();
                let genre = m[3] % 3;
                m[..4].copy_from_slice(&[b'V', b'Q', 2, genre]);
                m[4..12].copy_from_slice(&c.tag);
                m[19] = 0;
                m[20..24].copy_from_slice(&[u8::from(genre != 2), 0, 0, 0]);
                m[284..].fill(0);
                let crc = crc32c(&m[..280]).to_be_bytes();
                m[280..284].copy_from_slice(&crc);
                if let Ok(p) = BulkV2::parse_message(&m) {
                    rx.ingest_bulk(&p);
                }
            }
            8 => manifeste_forge(&mut l, &mut rx, &c),
            9 => accorde(&mut rx),
            10 => conduite(&mut l, &mut rx, &mut t),
            _ => {
                publie(&mut rx);
            }
        }
    }
    accorde(&mut rx);
    publie(&mut rx);
    borne_memoire(&rx);
}

/// Mémoire des structures du récepteur, pour les limites de ce module (contenus de deux chunks au
/// plus) : 16 Mio est très au-dessus de ce que les bornes de `Limits` permettent.
fn borne_memoire(rx: &Receiver) {
    let m = rx.memory_report();
    assert!(m.estimated_bytes < 16 * MIB, "{m:?}");
    assert!(m.assembly_entries <= rx.limits().assembly_capacity as u64);
}

/// Suite de symboles justes, l'un d'eux altéré à l'occasion.
fn symboles(l: &mut Lecture<'_>, rx: &mut Receiver, c: &Contenu) {
    let bloc = u32::from(l.u8()) % c.manifeste.chunk_count;
    let debut = if l.oui() {
        l.u32() >> 8
    } else {
        u32::from(l.u8())
    };
    let n = 1 + l.parmi(64) as u32;
    let gate = l.u8();
    for i in 0..n {
        let esi = (debut + i) & 0x00ff_ffff;
        let mut s = c.symbole(bloc, esi);
        if u32::from(gate) == i {
            l.altere(&mut s, 4);
        }
        rx.ingest_symbol(c.tag, bloc, esi, &s);
    }
}

/// Manifeste altéré, dont l'étiquette est rendue juste : il passe donc le premier contrôle.
fn manifeste_forge(l: &mut Lecture<'_>, rx: &mut Receiver, c: &Contenu) {
    let mut o = c.octets;
    match l.u8() % 4 {
        // Taille annoncée quelconque, nombre de chunks accordé.
        0 => {
            let taille = l.u64() >> (l.u8() % 64);
            if let Ok(m) = ManifestV1::new(taille, c.manifeste.file_sha256, l.tableau(), "gros.bin")
            {
                o = m.to_bytes();
            }
        }
        // Empreinte ou racine fausse : le contenu ne peut pas être publié sous ce manifeste.
        1 => {
            l.altere(&mut o[30..94], 2);
        }
        _ => {
            l.altere(&mut o, 4);
        }
    }
    let id: [u8; 32] = Sha256::digest(o).into();
    let tag = id[..8].try_into().expect("8 octets");
    rx.ingest_manifest(if l.oui() { tag } else { c.tag }, &o);
}

/// Horloge, pause, vidage, reprise explicite d'une session quelconque.
fn conduite(l: &mut Lecture<'_>, rx: &mut Receiver, t: &mut u64) {
    match l.u8() % 6 {
        0 => {
            *t = t.saturating_add(u64::from(l.u16()));
            rx.set_time(*t);
        }
        1 => rx.set_time(l.u64()),
        2 => {
            rx.pause();
            rx.resume();
        }
        3 => {
            let _ = rx.flush();
        }
        4 => {
            let id = match rx.sessions().first() {
                Some(s) if l.oui() => s.manifest_id,
                _ => l.tableau(),
            };
            let _ = rx.resume_session(id);
        }
        _ => {
            rx.set_resume_rule(match l.u8() % 3 {
                0 => ResumeRule::Auto,
                1 => ResumeRule::AutoUnlessOffered,
                _ => ResumeRule::Ask,
            });
            let _ = rx.poll();
        }
    }
}

/// Blocs FF1 remis à l'ingestion, puis au récepteur persistant, jusqu'au fichier publié.
///
/// Propriété : [`publie`].
pub fn cible_ingestion_ff1(data: &[u8]) {
    let mut l = Lecture::new(data);
    let (rx, _st) = recepteur(&mut l);
    let mut ing = Ff1Ingest::new(rx, Ff1CodeSet::Decided);
    let mut c = contenu(l.parmi(CONTENUS));
    let mut t = 0u64;
    for _ in 0..MAX_OPS {
        if l.fini() {
            break;
        }
        let code = l.u8() & 3;
        match l.u8() % 10 {
            0 => c = contenu(l.parmi(CONTENUS)),
            // Suite de blocs justes.
            1 | 2 => {
                let bloc = u32::from(l.u8());
                let debut = u32::from(l.u8()) << 8;
                for i in 0..1 + l.parmi(4) as u32 {
                    let p = c.charge(code, bloc, debut + (i << 8), i == 0);
                    ing.ingest_block(&c.bandeau(code, i), &p);
                }
            }
            // Bloc altéré après le CRC : un symbole, l'en-tête ou le manifeste.
            3 | 4 => {
                let mut p = c.charge(code, u32::from(l.u8()), l.u32() >> 8, l.oui());
                let fin = if l.oui() { 8 } else { p.len() };
                l.altere(&mut p[..fin], 4);
                ing.ingest_block(&c.bandeau(code, 7), &p);
            }
            // Bandeau dont les réglages, les drapeaux ou l'étiquette sont quelconques.
            5 => {
                let mut h = c.bandeau(code, l.u32());
                h.format.code = l.u8() & 15;
                h.flags = l.u8() & 15;
                l.altere(&mut h.tag, 8);
                let p = c.charge(code, 0, 0, true);
                ing.ingest_block(&h, &p[..p.len() - l.parmi(3)]);
            }
            // Charge brute.
            6 => {
                let n = l.parmi(2_000);
                let p = l.octets(n);
                ing.ingest_block(&c.bandeau(code, 9), p);
            }
            7 => manifeste_forge(&mut l, ing.receiver_mut(), &c),
            8 => {
                accorde(ing.receiver_mut());
                conduite(&mut l, ing.receiver_mut(), &mut t);
            }
            _ => {
                publie(ing.receiver_mut());
            }
        }
    }
    let s = *ing.stats();
    let refus = s.refused_mire
        + s.refused_no_tag
        + s.refused_code
        + s.refused_length
        + s.refused_kind
        + s.refused_esi
        + s.refused_chunk;
    assert!(refus + s.padding <= s.blocks, "{s:?}");
    let mut rx = ing.into_receiver();
    accorde(&mut rx);
    publie(&mut rx);
    borne_memoire(&rx);
}

// ------------------------------------------------------------------------------------- reprise

/// Stockage d'une session réelle.
struct Magasin {
    /// Contenu reçu (indice de [`contenu`]).
    contenu: usize,
    /// Chemin et octets de chaque fichier.
    fichiers: Vec<(StorePath, Vec<u8>)>,
}

/// Nombre de magasins de [`magasin`].
pub const MAGASINS: usize = 5;

/// Magasin réel `i` : petit fichier en cours, avec des fragments ; deux chunks dont un prouvé ;
/// fichier vide ; fichier fini ; petit fichier dont les symboles suffisent déjà.
fn magasin(i: usize) -> Rc<Magasin> {
    thread_local! {
        static T: RefCell<[Option<Rc<Magasin>>; MAGASINS]> =
            const { RefCell::new([None, None, None, None, None]) };
    }
    let i = i % MAGASINS;
    T.with(|t| {
        Rc::clone(t.borrow_mut()[i].get_or_insert_with(|| {
            let quoi = [1, 3, 2, 1, 1][i];
            let c = contenu(quoi);
            let st = MemoryStorage::new();
            let mut rx =
                Receiver::with_storage(Box::new(st.clone()), Limits::default()).expect("récepteur");
            rx.ingest_manifest(c.tag, &c.octets);
            accorde(&mut rx);
            let (chunk, n) = [(0, 6), (0, 1_025), (0, 0), (0, 20), (0, 19)][i];
            for esi in 0..n {
                rx.ingest_symbol(c.tag, chunk, esi, &c.symbole(chunk, esi));
            }
            if i == 0 {
                let s = c.symbole(0, 12);
                for f in [0u8, 3, 5] {
                    let o = usize::from(f) * 32;
                    let p = s[o..o + 32].try_into().expect("32 octets");
                    rx.ingest_v1(&PacketV1::data(c.tag, 0, 12, f, p).expect("fragment"));
                }
            }
            if i != 4 {
                rx.run_until_idle().expect("décodage");
            }
            if i == 1 {
                assert_eq!(rx.chunk_state(0), Some(ChunkState::Verified));
                for esi in 0..5 {
                    rx.ingest_symbol(c.tag, 1, esi, &c.symbole(1, esi));
                }
            }
            if i == 3 {
                rx.finalize().expect("fichier publié");
            }
            rx.flush().expect("vidage");
            drop(rx);
            let lit = |p: StorePath| st.read_file(&p).map(|o| (p, o));
            Rc::new(Magasin {
                contenu: quoi,
                fichiers: st.files().into_iter().filter_map(lit).collect(),
            })
        }))
    })
}

/// Rend juste le CRC d'un enregistrement de segment (268 octets à partir de l'octet 32) ou de
/// l'en-tête de `octets`, d'après le nom du fichier.
fn repare(nom: &str, octets: &mut [u8], position: usize) {
    let (entete, enregistrement) = if nom.ends_with(".seg") {
        (32, 268)
    } else if nom == "commits.log" {
        (52, 0)
    } else {
        return;
    };
    let (debut, fin) = if position < entete || enregistrement == 0 {
        (0, entete)
    } else {
        let d = entete + (position - entete) / enregistrement * enregistrement;
        (d, d + enregistrement)
    };
    if let Some(r) = octets.get_mut(debut..fin) {
        let n = r.len() - 4;
        let crc = crc32c(&r[..n]).to_be_bytes();
        r[n..].copy_from_slice(&crc);
    }
}

/// Entrée de journal au CRC juste, de genre et de contenu quelconques.
fn entree_forgee(l: &mut Lecture<'_>, c: &Contenu) -> Vec<u8> {
    let mut corps = vec![l.u8() % 5, 0, 0, 0];
    match corps[0] {
        1 => {
            let bloc = u32::from(l.u8() % 4);
            let longueur = c.manifeste.chunk_len(bloc).unwrap_or(l.u32());
            corps.extend_from_slice(&bloc.to_be_bytes());
            corps.extend_from_slice(&longueur.to_be_bytes());
            for _ in 0..if l.oui() {
                c.manifeste.merkle_depth() as usize
            } else {
                l.parmi(40)
            } {
                corps.extend_from_slice(&l.tableau::<32>());
            }
        }
        2 => corps.extend_from_slice(&u32::from(l.u8() % 4).to_be_bytes()),
        3 if l.oui() => corps.extend_from_slice(&c.manifeste.file_sha256),
        _ => corps.extend_from_slice(l.octets(64)),
    }
    let mut e = (corps.len() as u32).to_be_bytes().to_vec();
    e.extend_from_slice(&corps);
    let crc = crc32c(&e).to_be_bytes();
    e.extend_from_slice(&crc);
    e
}

/// Session persistée abîmée ou forgée, rouverte puis complétée avec les symboles justes.
///
/// Propriétés : l'ouverture rend un récepteur ou une erreur ; un fichier que la reprise publie a le
/// bon SHA-256, quels que soient le journal, les segments et `file.part`. Un fichier déjà publié et
/// modifié ensuite sur le disque n'est pas recontrôlé par le récepteur : il est écarté ici.
pub fn cible_reprise_session(data: &[u8]) {
    let mut l = Lecture::new(data);
    let m = magasin(l.parmi(MAGASINS));
    let c = contenu(m.contenu);
    let mut fichiers = m.fichiers.clone();
    for _ in 0..l.parmi(9) {
        if l.fini() || fichiers.is_empty() {
            break;
        }
        let i = l.parmi(fichiers.len());
        let nom = fichiers[i].0.name().unwrap_or("").to_owned();
        let o = &mut fichiers[i].1;
        match l.u8() % 8 {
            // Octets altérés, CRC rendu juste ou non.
            0..=2 => {
                let p = l.u32() as usize % o.len().max(1);
                let fin = o.len().min(p + 64);
                l.altere(&mut o[p..fin], 4);
                if l.oui() {
                    repare(&nom, o, p);
                }
            }
            3 => o.truncate(l.u32() as usize % (o.len() + 1)),
            4 => {
                let n = l.parmi(600);
                o.extend_from_slice(l.octets(n));
            }
            5 => {
                let e = entree_forgee(&mut l, &c);
                o.extend_from_slice(&e);
            }
            6 => {
                fichiers.remove(i);
            }
            // Session de plus, au manifeste valide et à la taille quelconque.
            _ => {
                let taille = l.u64() >> (l.u8() % 64);
                if let Ok(m) = ManifestV1::new(taille, l.tableau(), l.tableau(), "forge.bin") {
                    let id: String = m.id().iter().map(|b| format!("{b:02x}")).collect();
                    let dir = StorePath::root().join("sessions").join(&id);
                    fichiers.push((dir.join("manifest.bin"), m.to_bytes().to_vec()));
                }
            }
        }
    }
    let st = MemoryStorage::new();
    for (p, o) in &fichiers {
        st.write_file(p, o).expect("écriture");
    }
    let Ok(mut rx) = Receiver::with_storage(Box::new(st), limites(&mut l)) else {
        return;
    };
    for s in rx.sessions() {
        match rx.resume_session(s.manifest_id) {
            Ok(()) => assert!(
                s.file_size <= rx.limits().max_file_size,
                "reprise trop grande"
            ),
            Err(RxError::OutOfMemory { .. }) => panic!("allocation d'une taille annoncée"),
            Err(_) => continue,
        }
        let deja = rx.snapshot().final_file.is_some();
        if !deja {
            publie(&mut rx);
        }
    }
    // La même émission continue : manifeste revu, puis symboles justes.
    rx.ingest_manifest(c.tag, &c.octets);
    accorde(&mut rx);
    if rx.snapshot().final_file.is_some() {
        let _ = rx.finalize();
        return;
    }
    for esi in 0..24 {
        let bloc = c.manifeste.chunk_count - 1;
        rx.ingest_symbol(c.tag, bloc, esi, &c.symbole(bloc, esi));
    }
    publie(&mut rx);
    borne_memoire(&rx);
}
