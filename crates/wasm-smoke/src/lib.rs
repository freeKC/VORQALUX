//! Démonstration WebAssembly des couches 0 et 1 côté émission (MIG-9a,
//! `docs/product/SDK_ARCHITECTURE.md` § 17), première réception FF1 (MIG-9d) et première
//! reconstruction de fichier par le récepteur persistant sur un stockage en mémoire (MIG-9c).
//!
//! [`empreintes`] est une fonction pure : sans fichier, sans fil, sans horloge, elle recalcule une
//! liste d'empreintes à partir de vecteurs figés du dépôt et la rend en texte (une ligne
//! `nom valeur` par empreinte) :
//!
//! * `crc32c-123456789`, `manifeste-v1-id`, `merkle-trois-chunks-racine` : `fixtures/v1.json`
//!   (CRC32C de `vq-wire`, manifeste V1 de `vq-wire` sur les empreintes de `vq-content`, arbre
//!   Merkle de `vq-content`) ;
//! * `ff1-N-bandeau`, `ff1-N-image`, `ff1-N-charges` : les cinq réglages de
//!   `crates/fast/tests/vectors/ff1_golden_vectors.txt` (lignes `banner`, `image`, `payloads`),
//!   rendus par `vq-ff1` sans les features `rayon` ni `timing` (fil appelant) ;
//! * `vq-frame-copie-luma8` : l'image du réglage 1 relue par un bail `vq-frame` (sans PNG) ;
//! * `reception-ff1-1-charges`, `reception-ff1-1-etats` : l'image du réglage 1 (caméra identité)
//!   relue par le récepteur hors ligne de `vq-fast` (`Ff1Receiver`) sans les features `rayon`,
//!   `timing` ni `threads` : CRC32C des charges décodées, par rang de bloc (égales aux charges
//!   émises, ligne `ff1-1-charges`), et nombre d'états et de blocs décodés ;
//! * `raptorq-k40-*` : aller-retour RaptorQ de `vq-fountain` (aucun vecteur figé RaptorQ dans le
//!   dépôt, voir `crates/fountain/tests/conformance.rs` : empreinte relevée par le calcul natif) ;
//! * `reconstruction-memoire-*` : un fichier de 30 000 octets préparé depuis la mémoire, émis en
//!   états FF1 (1920 × 1080, M = 8, code 3), rendu, relu par `Ff1Receiver`, puis reçu par le
//!   récepteur persistant de `vq-rx` sur `MemoryStorage` (sans fichier ni fil) jusqu'au fichier
//!   publié, relu depuis le stockage : SHA-256 de la source et du fichier relu (égaux), bilan et
//!   fichiers du stockage avec leur taille.
//!
//! Exports C (module `.wasm`) : [`vq_smoke_calculer`] calcule la liste et rend sa longueur en
//! octets, [`vq_smoke_octet`] en rend un octet. Aucun pointeur n'est partagé avec l'hôte : il lit
//! le résultat octet par octet ; le module n'importe aucune fonction de l'hôte.

#![deny(unsafe_code)]

use std::fmt::Write as _;
use std::io::Read as _;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use vq_content::{prepare_source, MemorySource};
use vq_fast::ff1::{Ff1Receiver, Ff1ReceiverConfig};
use vq_fast::front::FrameInput;
use vq_ff1::packet::{build_payload, BlockHeader, BlockKind, SYMBOL_LEN};
use vq_ff1::{mire_payload, Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1Header, Ff1Renderer, FLAG_MIRE};
use vq_fountain::{BlockDecoder, BlockEncoder};
use vq_frame::{FrameMeta, OwnedFrame, SourceKind};
use vq_rx::ff1::{ff1_limits, Ff1Ingest};
use vq_rx::{MemoryStorage, Receiver};
use vq_softfec::prng::SplitMix;

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Réglages FF1 des vecteurs figés (copie de `configs` de `crates/fast/tests/ff1_golden.rs`).
fn ff1_configs() -> Vec<Ff1Header> {
    let f = |module, cell_px, code| Ff1Format {
        width: 1280,
        height: 800,
        module,
        cell_px,
        code,
    };
    vec![
        Ff1Header {
            format: f(8, 2, 0),
            flags: 0,
            counter: 0xFFFF_FFFE,
            tag: *b"\xF1\x0A\x11\x22\x33\x44\x55\x66",
        },
        Ff1Header {
            format: f(12, 3, 1),
            flags: 0,
            counter: 7,
            tag: *b"GOLDEN-1",
        },
        Ff1Header {
            format: f(8, 2, 2),
            flags: FLAG_MIRE,
            counter: 1234,
            tag: [0; 8],
        },
        Ff1Header {
            format: f(8, 2, 4),
            flags: 0,
            counter: 0x0001_0203,
            tag: *b"HIGHRATE",
        },
        Ff1Header {
            format: f(12, 3, 6),
            flags: 0,
            counter: 0x7FFF_FFFF,
            tag: *b"HR-5/6-3",
        },
    ]
}

/// Charges des blocs d'un état (copie de `payloads` de `crates/fast/tests/common/ff1sim.rs`) :
/// bloc 0 de type 1 (manifeste en case 0), les autres de type 0 ; contenu de graine
/// `(seed, counter)`.
fn ff1_payloads(geo: &Ff1Geometry, counter: u32, seed: u64) -> Vec<Vec<u8>> {
    let cap = geo.capacity;
    let m = cap.symbols_per_block;
    let mut rng = SplitMix::new(seed ^ (u64::from(counter) << 20) ^ 0x5EED);
    let mut sym = || {
        let mut s = [0u8; SYMBOL_LEN];
        for c in s.chunks_mut(8) {
            c.copy_from_slice(&rng.next_u64().to_le_bytes());
        }
        s
    };
    (0..cap.blocks)
        .map(|j| {
            let kind = if j == 0 {
                BlockKind::ManifestAndData
            } else {
                BlockKind::Data
            };
            let h = BlockHeader {
                kind,
                first_esi: ((u64::from(counter) * cap.blocks as u64 + j as u64) * m as u64
                    % (1 << 23)) as u32,
                chunk: counter.wrapping_add(j as u32) % 64,
            };
            let manifest = (j == 0).then(&mut sym);
            let syms: Vec<[u8; SYMBOL_LEN]> = (0..h.data_symbols(m)).map(|_| sym()).collect();
            let mut out = vec![0u8; geo.payload_len()];
            build_payload(&h, manifest.as_ref(), &syms, m, &mut out).expect("charge valide");
            out
        })
        .collect()
}

/// Rendu FF1 des cinq réglages ; rend les lignes et l'image du premier réglage.
fn ff1(s: &mut String) -> Vec<u8> {
    let mut first = Vec::new();
    for (i, h) in ff1_configs().into_iter().enumerate() {
        let n = i + 1;
        let geo = Arc::new(Ff1Geometry::new_in(h.format, Ff1CodeSet::WithExperimental).unwrap());
        let mut r = Ff1Renderer::new(Arc::clone(&geo), h.flags, h.tag).unwrap();
        let pl = if h.mire() {
            (0..geo.capacity.blocks)
                .map(|j| mire_payload(&h.tag, h.counter, j as u16, geo.payload_len()))
                .collect()
        } else {
            ff1_payloads(&geo, h.counter, 0x601D)
        };
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        let img = r.render_state(h.counter, &refs).unwrap();
        let _ = writeln!(s, "ff1-{n}-bandeau {}", hex(&h.to_message()));
        let _ = writeln!(s, "ff1-{n}-image {:08x}", vq_wire::crc32c(img));
        let crcs: Vec<String> = pl
            .iter()
            .map(|p| format!("{:08x}", vq_wire::crc32c(p)))
            .collect();
        let _ = writeln!(s, "ff1-{n}-charges {}", crcs.join(" "));
        if i == 0 {
            first = img.to_vec();
        }
    }
    first
}

/// Image luma relue par un bail `vq-frame` (plan 8 bits compact, sans PNG).
fn frame_copy(img: Vec<u8>) -> String {
    let meta = FrameMeta::packed8(0, 1280, 800, SourceKind::Synthetic);
    let frame = OwnedFrame::new(meta, img).expect("image 1280 × 800");
    let mut out = Vec::new();
    frame
        .lease()
        .and_then(|l| l.copy_luma8(&mut out))
        .expect("bail");
    format!("{:08x}", vq_wire::crc32c(&out))
}

/// Première réception (MIG-9d) : l'image `img` du réglage 1 (1280 × 800), vue telle quelle par
/// une caméra identité, passe par le récepteur hors ligne complet (front, amorçage sans
/// connaître l'écran, assemblage, étalonnage aveugle, π⁻¹, LDPC), sur le fil appelant et sans
/// horloge ; rend les lignes des charges décodées (CRC32C par rang de bloc) et du bilan.
fn reception(s: &mut String, img: &[u8]) {
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let step = rx.push_frame(&FrameInput {
        index: 0,
        ts: None,
        dropped_before: 0,
        luma: img,
        width: 1280,
        height: 800,
    });
    let mut states = step.states;
    states.extend(rx.flush());
    let mut blocks: Vec<(usize, u32)> = states
        .iter()
        .flat_map(|st| st.blocks.iter())
        .map(|b| (b.index, vq_wire::crc32c(&b.payload)))
        .collect();
    blocks.sort_unstable();
    let crcs: Vec<String> = blocks.iter().map(|(_, c)| format!("{c:08x}")).collect();
    let _ = writeln!(s, "reception-ff1-1-charges {}", crcs.join(" "));
    let lost: usize = states.iter().map(|st| st.report.lost()).sum();
    let _ = writeln!(
        s,
        "reception-ff1-1-etats {} état(s), {} bloc(s) décodé(s), {} perdu(s)",
        states.len(),
        blocks.len(),
        lost
    );
}

/// Manifeste V1 du petit fichier de `fixtures/v1.json` (« VORQALUX fixture\n », un chunk : la
/// racine est la feuille 0).
fn manifest_id() -> String {
    let data = b"VORQALUX fixture\n";
    let root = vq_content::leaf_hash(0, data).expect("feuille");
    let m = vq_wire::ManifestV1::new(
        data.len() as u64,
        vq_content::sha256(data),
        root,
        "fixture.bin",
    )
    .expect("manifeste");
    hex(&m.id())
}

/// Racine Merkle de `merkle_three_chunks` (`fixtures/v1.json`) : octets 0..=255 répétés 2048
/// fois puis « end », trois chunks, profondeur 2, une feuille de bourrage.
fn merkle_root() -> String {
    let mut data: Vec<u8> = (0..=255u8).cycle().take(256 * 2048).collect();
    data.extend_from_slice(b"end");
    let leaves: Vec<[u8; 32]> = data
        .chunks(vq_content::CHUNK_SIZE)
        .enumerate()
        .map(|(i, c)| vq_content::leaf_hash(i as u32, c).expect("feuille"))
        .chain(std::iter::once(vq_content::padding_leaf_hash(3)))
        .collect();
    let root = vq_content::parent_hash(
        &vq_content::parent_hash(&leaves[0], &leaves[1]),
        &vq_content::parent_hash(&leaves[2], &leaves[3]),
    );
    hex(&root)
}

/// Aller-retour RaptorQ : record de 10 240 octets (K = 40), dix symboles de réparation ; le
/// décodeur reçoit les sources 8..39 et les réparations (huit sources perdues).
fn raptorq(s: &mut String) {
    let record: Vec<u8> = (0..10_240u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    let enc = BlockEncoder::new(&record).expect("encodeur");
    let k = enc.k();
    let mut repair = Vec::new();
    for esi in k..k + 10 {
        repair.extend_from_slice(&enc.symbol(esi));
    }
    let mut dec = BlockDecoder::new(record.len() as u64).expect("décodeur");
    for esi in (8..k).chain(k..k + 10) {
        dec.push(esi, &enc.symbol(esi));
    }
    let ok = dec.try_decode().is_some_and(|r| r == record);
    let _ = writeln!(
        s,
        "raptorq-k{k}-reparation-sha256 {}",
        hex(&vq_content::sha256(&repair))
    );
    let _ = writeln!(
        s,
        "raptorq-k{k}-aller-retour {}",
        if ok { "ok" } else { "ECHEC" }
    );
}

/// Reconstruction d'un fichier en mémoire (MIG-9c) : 30 000 octets pseudo-aléatoires préparés
/// depuis la mémoire (`MemorySource`, préparation mono-fil de `vq-content`), émis en états FF1
/// (1920 × 1080, M = 8, code 3 : 21 blocs de 6 symboles par état ; symboles RaptorQ du chunk,
/// sources puis réparations, manifeste dans le premier bloc de chaque état ; un chunk exige
/// K = 1024 symboles, soit 9 états), rendus par `vq-ff1`, relus par
/// `Ff1Receiver` (caméra identité), remis au récepteur persistant de `vq-rx` sur
/// `MemoryStorage` (sans les features `fs` ni `threads`) jusqu'au fichier publié, relu depuis le
/// stockage. Rend les lignes du SHA-256 relu, du bilan et du contenu du stockage.
fn reconstruction(s: &mut String) {
    const TAILLE: usize = 30_000;
    const MAX_ETATS: u32 = 16;
    let mut rng = SplitMix::new(0x9C_F11E);
    let data: Vec<u8> = (0..TAILLE.div_ceil(8))
        .flat_map(|_| rng.next_u64().to_le_bytes())
        .take(TAILLE)
        .collect();
    let mut src = MemorySource::new(data.clone());
    let prepared =
        prepare_source(&mut src, &mut |_, _| {}, &AtomicBool::new(false)).expect("préparation");
    let manifest = vq_wire::ManifestV1::new(
        prepared.file_size,
        prepared.file_sha256,
        prepared.merkle_root,
        "demo-memoire.bin",
    )
    .expect("manifeste");
    let manifest_bytes = manifest.to_bytes();

    // Émission : symboles du chunk 0, sources puis réparations, dans l'ordre des blocs.
    let format = Ff1Format {
        width: 1920,
        height: 1080,
        module: 8,
        cell_px: 2,
        code: 3,
    };
    let codes = Ff1CodeSet::Decided;
    let geo = Arc::new(Ff1Geometry::new_in(format, codes).expect("géométrie"));
    let mut renderer = Ff1Renderer::new(Arc::clone(&geo), 0, manifest.tag()).expect("rendu");
    let m = geo.capacity.symbols_per_block;
    let record = prepared.read_record_from(&mut src, 0).expect("record");
    let encoder = BlockEncoder::new(&record).expect("encodeur");
    let mut esi = 0u32;
    let mut charges = || -> Vec<Vec<u8>> {
        (0..geo.capacity.blocks)
            .map(|j| {
                let kind = if j == 0 {
                    BlockKind::ManifestAndData
                } else {
                    BlockKind::Data
                };
                let h = BlockHeader {
                    kind,
                    first_esi: esi,
                    chunk: 0,
                };
                let syms: Vec<[u8; SYMBOL_LEN]> = (0..h.data_symbols(m) as u32)
                    .map(|i| encoder.symbol(esi + i))
                    .collect();
                esi += syms.len() as u32;
                let mut out = vec![0u8; geo.payload_len()];
                build_payload(&h, (j == 0).then_some(&manifest_bytes), &syms, m, &mut out)
                    .expect("charge valide");
                out
            })
            .collect()
    };

    // Réception : récepteur hors ligne, puis récepteur persistant sur un stockage en mémoire.
    let storage = MemoryStorage::new();
    let rx = Receiver::with_storage(Box::new(storage.clone()), ff1_limits(64)).expect("récepteur");
    let mut ingest = Ff1Ingest::new(rx, codes);
    let mut front = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let mut etats = 0u32;
    let avancer = |ingest: &mut Ff1Ingest, decodes: &[vq_fast::ff1::StateDecoded], n: u32| {
        for st in decodes {
            ingest.ingest_state(st);
        }
        let r = ingest.receiver_mut();
        r.set_time(u64::from(n) * 67);
        if let Some(pm) = r.pending_manifest() {
            r.confirm(pm.manifest_id).expect("accord");
        }
        r.run_until_idle().expect("décodage");
        r.chunk_counts().verified == prepared.chunk_count
    };
    let mut complet = false;
    for n in 0..MAX_ETATS {
        let counter = 0x0C00_0000 + n;
        let pl = charges();
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        let img = renderer
            .render_state(counter, &refs)
            .expect("rendu")
            .to_vec();
        let step = front.push_frame(&FrameInput {
            index: u64::from(n),
            ts: None,
            dropped_before: 0,
            luma: &img,
            width: 1920,
            height: 1080,
        });
        etats = n + 1;
        complet = avancer(&mut ingest, &step.states, n);
        if complet {
            break;
        }
    }
    if !complet {
        let reste = front.flush();
        avancer(&mut ingest, &reste, etats);
    }
    let r = ingest.receiver_mut();
    let fin = r.finalize().expect("finalisation");
    let mut relu = Vec::new();
    r.open_final_file()
        .expect("fichier publié")
        .read_to_end(&mut relu)
        .expect("lecture");
    let _ = writeln!(
        s,
        "reconstruction-memoire-source-sha256 {}",
        hex(&vq_content::sha256(&data))
    );
    let _ = writeln!(
        s,
        "reconstruction-memoire-sha256 {}",
        hex(&vq_content::sha256(&relu))
    );
    let _ = writeln!(
        s,
        "reconstruction-memoire-bilan {} état(s) émis, {} décodé(s), {} octets publiés, identique à la source : {}",
        etats,
        ingest.stats().states,
        fin.size,
        if relu == data { "oui" } else { "NON" }
    );
    let fichiers: Vec<String> = storage
        .files()
        .iter()
        .map(|p| format!("{p}:{}", storage.read_file(p).map_or(0, |b| b.len())))
        .collect();
    let _ = writeln!(s, "reconstruction-memoire-stockage {}", fichiers.join(" "));
}

/// Liste des empreintes, une ligne `nom valeur` chacune, dans un ordre fixe.
pub fn empreintes() -> String {
    let mut s = String::new();
    let _ = writeln!(s, "crc32c-123456789 {:08x}", vq_wire::crc32c(b"123456789"));
    let _ = writeln!(s, "manifeste-v1-id {}", manifest_id());
    let _ = writeln!(s, "merkle-trois-chunks-racine {}", merkle_root());
    let first = ff1(&mut s);
    reception(&mut s, &first);
    let _ = writeln!(s, "vq-frame-copie-luma8 {}", frame_copy(first));
    raptorq(&mut s);
    reconstruction(&mut s);
    s
}

/// Dernière liste calculée (lue octet par octet par l'hôte).
static SORTIE: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// Calcule la liste des empreintes, la garde dans le module et rend sa longueur en octets.
// `unsafe_code` autorisé ici pour le seul `no_mangle` (nom de symbole exporté non décoré) ;
// aucun bloc `unsafe`, aucun pointeur.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_smoke_calculer() -> u32 {
    let texte = empreintes().into_bytes();
    let n = texte.len() as u32;
    *SORTIE.lock().unwrap_or_else(|e| e.into_inner()) = texte;
    n
}

/// Octet `i` de la dernière liste calculée ; `u32::MAX` hors de la liste.
// Même motif que ci-dessus : `no_mangle` seul.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_smoke_octet(i: u32) -> u32 {
    SORTIE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(i as usize)
        .map_or(u32::MAX, |&b| u32::from(b))
}
