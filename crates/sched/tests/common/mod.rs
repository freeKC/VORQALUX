//! Outils partagés des tests d'intégration : fichiers temporaires déterministes, générateur
//! pseudo-aléatoire et récepteur logique minimal construit UNIQUEMENT avec vq-wire,
//! vq-content et vq-fountain (la crate vq-rx n'est pas utilisée).

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use vq_fountain::BlockDecoder;
use vq_wire::{ManifestV1, PacketType, PacketV1};

/// SplitMix64 : déterministe, sans dépendance.
#[derive(Clone)]
pub struct Rng(pub u64);

impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Vrai avec probabilité `p`.
    pub fn chance(&mut self, p: f64) -> bool {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64 <= p && p > 0.0
    }

    pub fn fill(&mut self, out: &mut [u8]) {
        for chunk in out.chunks_mut(8) {
            let v = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&v[..chunk.len()]);
        }
    }
}

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// Répertoire temporaire propre à ce test (sous CARGO_TARGET_TMPDIR).
pub fn temp_dir(label: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("vq-sched-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("répertoire temporaire");
    dir
}

/// Fichier de `len` octets pseudo-aléatoires (graine `seed`).
pub fn random_file(label: &str, name: &str, len: usize, seed: u64) -> (PathBuf, Vec<u8>) {
    let dir = temp_dir(label);
    let path = dir.join(name);
    let mut data = vec![0u8; len];
    Rng(seed).fill(&mut data);
    std::fs::write(&path, &data).expect("écriture du fichier de test");
    (path, data)
}

/// Récepteur logique : fragments → symboles → RaptorQ → preuve Merkle → octets.
pub struct LogicalRx {
    pub tag: Option<[u8; 8]>,
    manifest_frags: [Option<[u8; 32]>; 8],
    pub manifest: Option<ManifestV1>,
    frags: HashMap<(u32, u32), [Option<[u8; 32]>; 8]>,
    pending: Vec<(u32, u32, [u8; 256])>,
    decoders: HashMap<u32, BlockDecoder>,
    pub chunks: HashMap<u32, Vec<u8>>,
    pub packets: u64,
    pub conflicts: u64,
}

impl Default for LogicalRx {
    fn default() -> Self {
        Self::new()
    }
}

impl LogicalRx {
    pub fn new() -> LogicalRx {
        LogicalRx {
            tag: None,
            manifest_frags: [None; 8],
            manifest: None,
            frags: HashMap::new(),
            pending: Vec::new(),
            decoders: HashMap::new(),
            chunks: HashMap::new(),
            packets: 0,
            conflicts: 0,
        }
    }

    pub fn complete(&self) -> bool {
        self.manifest
            .as_ref()
            .is_some_and(|m| self.chunks.len() == m.chunk_count as usize)
    }

    /// Fichier reconstruit (si complet).
    pub fn file(&self) -> Option<Vec<u8>> {
        if !self.complete() {
            return None;
        }
        let m = self.manifest.as_ref()?;
        let mut out = Vec::with_capacity(m.file_size as usize);
        for i in 0..m.chunk_count {
            out.extend_from_slice(self.chunks.get(&i)?);
        }
        Some(out)
    }

    pub fn ingest(&mut self, p: &PacketV1) {
        self.packets += 1;
        match self.tag {
            None => self.tag = Some(p.tag),
            Some(t) => assert_eq!(t, p.tag, "tag constant dans une session"),
        }
        match p.ptype {
            PacketType::Manifest => {
                self.manifest_frags[p.frag as usize] = Some(p.payload);
                if self.manifest.is_none() && self.manifest_frags.iter().all(Option::is_some) {
                    let mut bytes = [0u8; 256];
                    for (i, f) in self.manifest_frags.iter().enumerate() {
                        bytes[i * 32..i * 32 + 32].copy_from_slice(f.as_ref().unwrap());
                    }
                    let m = ManifestV1::parse(&bytes).expect("manifeste valide");
                    assert_eq!(m.tag(), p.tag);
                    self.manifest = Some(m);
                    for (block, esi, sym) in std::mem::take(&mut self.pending) {
                        self.push_symbol(block, esi, &sym);
                    }
                }
            }
            PacketType::Data => {
                if self.chunks.contains_key(&p.block) {
                    return;
                }
                let entry = self.frags.entry((p.block, p.esi)).or_insert([None; 8]);
                match &entry[p.frag as usize] {
                    Some(prev) if *prev != p.payload => self.conflicts += 1,
                    Some(_) => return,
                    None => entry[p.frag as usize] = Some(p.payload),
                }
                if entry.iter().all(Option::is_some) {
                    let mut sym = [0u8; 256];
                    for (i, f) in entry.iter().enumerate() {
                        sym[i * 32..i * 32 + 32].copy_from_slice(f.as_ref().unwrap());
                    }
                    self.frags.remove(&(p.block, p.esi));
                    if self.manifest.is_some() {
                        self.push_symbol(p.block, p.esi, &sym);
                    } else {
                        self.pending.push((p.block, p.esi, sym));
                    }
                }
            }
            PacketType::Idle => {}
        }
    }

    fn push_symbol(&mut self, block: u32, esi: u32, sym: &[u8; 256]) {
        if self.chunks.contains_key(&block) {
            return;
        }
        let m = self.manifest.as_ref().unwrap();
        assert!(block < m.chunk_count);
        let dec = self
            .decoders
            .entry(block)
            .or_insert_with(|| BlockDecoder::new(m.record_len()).expect("décodeur"));
        dec.push(esi, sym);
        if let Some(record) = dec.try_decode() {
            let len = m.chunk_len(block).unwrap();
            let data =
                vq_content::verify_record(&record, block, len, m.merkle_depth(), &m.merkle_root)
                    .expect("preuve Merkle du record décodé");
            self.chunks.insert(block, data.to_vec());
            self.decoders.remove(&block);
            self.frags.retain(|(b, _), _| *b != block);
        }
    }
}
