//! Émetteur logique de test : vq-content (records, preuves) + vq-fountain (symboles), sans
//! vq-sched. Ordre de carrousel P0 simplifié par bloc : K sources puis R = ceil(K/4)
//! réparations d'ESI K + e·R + j à la visite e.

#![allow(dead_code)]

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use vq_content::Prepared;
use vq_fountain::BlockEncoder;
use vq_rx::{ChunkState, IngestOutcome, Receiver};
use vq_wire::{ManifestV1, PacketV1};

/// SplitMix64 déterministe.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 {
            0
        } else {
            self.next_u64() % n
        }
    }
    pub fn chance(&mut self, p: f64) -> bool {
        ((self.next_u64() >> 11) as f64 / (1u64 << 53) as f64) < p
    }
    pub fn fill(&mut self, buf: &mut [u8]) {
        for chunk in buf.chunks_mut(8) {
            let v = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&v[..chunk.len()]);
        }
    }
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i as u64 + 1) as usize;
            v.swap(i, j);
        }
    }
}

pub fn random_bytes(len: usize, seed: u64) -> Vec<u8> {
    let mut v = vec![0u8; len];
    Rng::new(seed).fill(&mut v);
    v
}

pub struct Tx {
    pub path: PathBuf,
    pub prepared: Prepared,
    pub manifest: ManifestV1,
    pub bytes: [u8; 256],
    pub tag: [u8; 8],
    file: File,
    cache: Option<(u32, BlockEncoder)>,
}

impl Tx {
    pub fn from_bytes(dir: &Path, name: &str, data: &[u8]) -> Tx {
        let path = dir.join(format!("source-{}", data.len()));
        let mut f = File::create(&path).expect("création source");
        f.write_all(data).expect("écriture source");
        f.sync_all().expect("fsync source");
        drop(f);
        Tx::from_file(&path, name)
    }

    pub fn from_file(path: &Path, name: &str) -> Tx {
        let prepared =
            vq_content::prepare(path, &mut |_, _| {}, &AtomicBool::new(false)).expect("prepare");
        let manifest = ManifestV1::new(
            prepared.file_size,
            prepared.file_sha256,
            prepared.merkle_root,
            name,
        )
        .expect("manifeste");
        Tx {
            path: path.to_path_buf(),
            bytes: manifest.to_bytes(),
            tag: manifest.tag(),
            manifest,
            prepared,
            file: File::open(path).expect("ouverture source"),
            cache: None,
        }
    }

    pub fn id(&self) -> [u8; 32] {
        self.manifest.id()
    }

    pub fn k(&self) -> u32 {
        self.manifest.symbols_per_block()
    }

    pub fn c(&self) -> u32 {
        self.manifest.chunk_count
    }

    pub fn repairs_per_visit(&self) -> u32 {
        self.k().div_ceil(4)
    }

    fn encoder(&mut self, block: u32) -> &BlockEncoder {
        if self.cache.as_ref().map(|(b, _)| *b) != Some(block) {
            let record = self
                .prepared
                .read_record(&mut self.file, block)
                .expect("record");
            self.cache = Some((block, BlockEncoder::new(&record).expect("encodeur")));
        }
        &self.cache.as_ref().expect("encodeur en cache").1
    }

    pub fn symbol(&mut self, block: u32, esi: u32) -> [u8; 256] {
        self.encoder(block).symbol(esi)
    }

    pub fn manifest_packets_for(bytes: &[u8; 256], tag: [u8; 8]) -> Vec<PacketV1> {
        (0..8u8)
            .map(|f| {
                let mut p = [0u8; 32];
                let o = usize::from(f) * 32;
                p.copy_from_slice(&bytes[o..o + 32]);
                PacketV1::manifest(tag, f, p).expect("fragment manifeste")
            })
            .collect()
    }

    pub fn manifest_packets(&self) -> Vec<PacketV1> {
        Tx::manifest_packets_for(&self.bytes, self.tag)
    }

    pub fn fragments(tag: [u8; 8], block: u32, esi: u32, sym: &[u8; 256]) -> Vec<PacketV1> {
        (0..8u8)
            .map(|f| {
                let mut p = [0u8; 32];
                let o = usize::from(f) * 32;
                p.copy_from_slice(&sym[o..o + 32]);
                PacketV1::data(tag, block, esi, f, p).expect("fragment")
            })
            .collect()
    }

    /// ESI de la visite `e` d'un bloc : K sources puis R réparations propres à la visite.
    pub fn visit_esis(&self, e: u32) -> impl Iterator<Item = u32> {
        let k = self.k();
        let r = self.repairs_per_visit();
        (0..k).chain(k + e * r..k + (e + 1) * r)
    }
}

/// Plan d'un transfert logique.
#[derive(Debug, Clone)]
pub struct Plan {
    pub loss: f64,
    pub dup: f64,
    /// Fenêtre de mélange (éléments) ; 1 = ordre exact.
    pub window: usize,
    pub seed: u64,
    /// Paquets V1 fragmentés (sinon symboles bulk entiers).
    pub v1: bool,
    pub max_cycles: u32,
    /// Arrêt dès que ce nombre de chunks est vérifié (simulation d'interruption).
    pub stop_at_verified: Option<u32>,
    pub poll_every: usize,
    /// Manifeste répété tous les N éléments.
    pub manifest_every: usize,
}

impl Default for Plan {
    fn default() -> Plan {
        Plan {
            loss: 0.0,
            dup: 0.0,
            window: 1,
            seed: 1,
            v1: false,
            max_cycles: 6,
            stop_at_verified: None,
            poll_every: 64,
            manifest_every: 512,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Report {
    pub items: u64,
    pub symbols_sent: u64,
    pub cycles: u32,
}

enum Item {
    Packet(PacketV1),
    Symbol(u32, u32, Box<[u8; 256]>),
}

pub struct Feeder<'a> {
    pub rx: &'a mut Receiver,
    pub plan: Plan,
    rng: Rng,
    buffer: Vec<Item>,
    pub report: Report,
    clock: u64,
    since_poll: usize,
    since_manifest: usize,
    manifest: Vec<PacketV1>,
    manifest_bytes: [u8; 256],
    tag: [u8; 8],
}

impl<'a> Feeder<'a> {
    pub fn new(rx: &'a mut Receiver, tx: &Tx, plan: Plan) -> Feeder<'a> {
        Feeder {
            rx,
            rng: Rng::new(plan.seed),
            plan,
            buffer: Vec::new(),
            report: Report::default(),
            clock: 0,
            since_poll: 0,
            since_manifest: 0,
            manifest: tx.manifest_packets(),
            manifest_bytes: tx.bytes,
            tag: tx.tag,
        }
    }

    fn deliver(&mut self, item: Item) {
        self.clock += 1;
        let now = self.rx.now_ms().max(self.clock);
        self.rx.set_time(now);
        let out = match &item {
            Item::Packet(p) => self.rx.ingest_v1(p),
            Item::Symbol(b, e, s) => self.rx.ingest_symbol(self.tag, *b, *e, s),
        };
        if let IngestOutcome::Symbol(vq_rx::SymbolOutcome::Failed) = out {
            panic!("échec d'E/S : {:?}", self.rx.snapshot().error);
        }
        self.report.items += 1;
        self.since_poll += 1;
        if self.since_poll >= self.plan.poll_every {
            self.since_poll = 0;
            self.rx.poll().expect("poll");
        }
    }

    pub fn send_manifest(&mut self) {
        if self.plan.v1 {
            for p in self.manifest.clone() {
                self.deliver(Item::Packet(p));
            }
        } else {
            let bytes = self.manifest_bytes;
            self.rx.ingest_manifest(self.tag, &bytes);
        }
    }

    fn push(&mut self, item: Item) {
        self.buffer.push(item);
        if self.buffer.len() >= self.plan.window.max(1) {
            self.flush();
        }
    }

    pub fn flush(&mut self) {
        let mut items = std::mem::take(&mut self.buffer);
        if self.plan.window > 1 {
            self.rng.shuffle(&mut items);
        }
        for it in items {
            self.since_manifest += 1;
            if self.since_manifest >= self.plan.manifest_every {
                self.since_manifest = 0;
                self.send_manifest();
            }
            self.deliver(it);
        }
    }

    /// Émet un symbole (pertes et doublons consécutifs selon le plan).
    pub fn emit(&mut self, block: u32, esi: u32, sym: [u8; 256]) {
        if self.rng.chance(self.plan.loss) {
            return;
        }
        self.report.symbols_sent += 1;
        let copies = if self.rng.chance(self.plan.dup) { 2 } else { 1 };
        for _ in 0..copies {
            if self.plan.v1 {
                for p in Tx::fragments(self.tag, block, esi, &sym) {
                    self.push(Item::Packet(p));
                }
            } else {
                self.push(Item::Symbol(block, esi, Box::new(sym)));
            }
        }
    }

    fn verified(&self) -> u32 {
        self.rx.chunk_counts().verified
    }

    /// Diffuse le carrousel jusqu'à vérification de tous les chunks (ou du seuil d'arrêt).
    /// Retourne vrai si tous les chunks sont vérifiés.
    pub fn run(&mut self, tx: &mut Tx) -> bool {
        let c = tx.c();
        let target = self.plan.stop_at_verified.unwrap_or(c);
        for e in 0..self.plan.max_cycles {
            self.report.cycles = e + 1;
            for block in 0..c {
                if self.rx.chunk_state(block) == Some(ChunkState::Verified) {
                    // L'émetteur, aveugle, continue : quelques symboles suffisent à exercer
                    // le chemin « chunk déjà vérifié » sans payer l'encodage complet.
                    for esi in 0..2 {
                        let s = tx.symbol(block, esi);
                        self.emit(block, esi, s);
                    }
                    continue;
                }
                let esis: Vec<u32> = tx.visit_esis(e).collect();
                for esi in esis {
                    let s = tx.symbol(block, esi);
                    self.emit(block, esi, s);
                }
                self.flush();
                self.rx.poll().expect("poll");
                if self.verified() >= target {
                    return self.verified() == c;
                }
            }
            self.flush();
            self.rx.run_until_idle().expect("décodage");
            if self.verified() >= target {
                return self.verified() == c;
            }
        }
        self.flush();
        self.rx.run_until_idle().expect("décodage");
        self.verified() == c
    }
}

/// Envoie le manifeste et confirme s'il est en attente.
pub fn announce(rx: &mut Receiver, tx: &Tx) {
    for p in tx.manifest_packets() {
        rx.ingest_v1(&p);
    }
    if let Some(m) = rx.pending_manifest() {
        assert_eq!(m.manifest_id, tx.id());
        rx.confirm(m.manifest_id).expect("confirmation");
    }
}

/// Vérifie l'invariant des compteurs de décodage.
pub fn check_decode_counters(rx: &Receiver) {
    let c = rx.counters();
    assert_eq!(
        c.decode_attempts,
        c.decode_successes + c.decode_fec_failures + c.merkle_failures,
        "tentatives = succès + échecs FEC + échecs Merkle : {c:?}"
    );
}
