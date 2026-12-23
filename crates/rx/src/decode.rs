//! Reconstruction d'un bloc : RaptorQ (vq-fountain) puis preuve Merkle (vq-content), avec
//! stratégie bornée de récupération quand un symbole corrompu a franchi le CRC.
//!
//! Le travail est une fonction pure d'un [`DecodeJob`] (symboles copiés, aucun état partagé) :
//! il s'exécute indifféremment dans le thread appelant (`poll()` synchrone, déterministe) ou
//! dans un thread de travail (`WorkerPool`, canaux bornés, feature `threads`).
//!
//! Stratégie, au plus `max_attempts` reconstructions :
//! 1. tous les symboles utilisables (concaténation directe si les K sources sont présentes) ;
//! 2. si le résultat est rejeté par Merkle ou incohérent (bourrage non nul) : on écarte tour à
//!    tour des groupes contigus de symboles (un symbole corrompu unique est forcément dans un
//!    groupe écarté) ;
//! 3. puis des sous-ensembles pseudo-aléatoires de K + 2 symboles (graine déterministe).
//!
//! Un échec de rang (moins d'équations indépendantes que K) n'est pas une quarantaine : il
//! faut simplement plus de symboles.
//!
//! Voie courte (ADR 0022, module `short`) : le travail porte en plus la zone de bourrage connue
//! ([`DecodeJob::padding`]). Ses symboles, nuls, sont fabriqués ici et donnés au décodeur avec les
//! symboles reçus : il ne faut alors que K moins cette zone de symboles reçus, et seuls des
//! symboles reçus sont écartés. Zone vide : règles ordinaires.

use std::ops::Range;
#[cfg(feature = "threads")]
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
#[cfg(feature = "threads")]
use std::thread::JoinHandle;

use vq_content::{verify_record, CHUNK_SIZE};
use vq_fountain::{BlockDecoder, DecodeStatus, SYMBOL_SIZE};

use crate::util::SplitMix;

/// Marge de symboles au-delà de K pour qu'un décodage RaptorQ réussisse avec forte probabilité.
const MARGIN: usize = 2;

#[derive(Debug, Clone)]
pub(crate) struct DecodeJob {
    pub session: [u8; 32],
    pub block: u32,
    pub record_len: u64,
    pub k: u32,
    pub chunk_len: u32,
    pub depth: u32,
    pub root: [u8; 32],
    /// Symboles utilisables, ESI uniques, triés par ESI croissant.
    pub symbols: Vec<(u32, [u8; SYMBOL_SIZE])>,
    /// ESI des symboles source connus sans être reçus (nuls), absents de `symbols` ; vide pour
    /// les règles ordinaires.
    pub padding: Range<u32>,
    /// Travail de la voie courte : son résultat ne touche pas à l'état ordinaire du bloc.
    pub short: bool,
    /// Symboles du bloc dans le magasin au lancement (voie courte : symboles utiles donnés).
    pub stored_at_dispatch: u32,
    pub max_attempts: u32,
    pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Record de F octets dont la preuve Merkle, la longueur et le bourrage sont valides.
    Verified(Vec<u8>),
    /// Rang insuffisant : attendre d'autres symboles.
    NeedMore,
    /// Reconstruction(s) rejetée(s) : symbole(s) corrompu(s) probable(s).
    Quarantine,
}

#[derive(Debug, Clone)]
pub(crate) struct DecodeResult {
    pub session: [u8; 32],
    pub block: u32,
    pub verdict: Verdict,
    pub attempts: u32,
    pub fec_failures: u32,
    pub merkle_failures: u32,
    /// Repris de [`DecodeJob::short`].
    pub short: bool,
    pub stored_at_dispatch: u32,
    /// Fil de travail qui a rendu le résultat (lu par le pool de la feature `threads`).
    #[cfg_attr(not(feature = "threads"), allow(dead_code))]
    pub worker: usize,
    /// La bibliothèque de décodage a paniqué sur ce travail.
    pub panicked: bool,
}

enum Attempt {
    Verified(Vec<u8>),
    MerkleFailed,
    Inconsistent,
    Rank,
}

struct Ctx<'a> {
    job: &'a DecodeJob,
    attempts: u32,
    fec_failures: u32,
    merkle_failures: u32,
}

impl DecodeJob {
    /// Symboles reçus nécessaires : K, moins ceux de la zone connue.
    fn need(&self) -> usize {
        (self.k as usize).saturating_sub(self.padding.len())
    }
}

impl Ctx<'_> {
    fn verify(&mut self, record: Vec<u8>) -> Attempt {
        let j = self.job;
        if verify_record(&record, j.block, j.chunk_len, j.depth, &j.root).is_ok() {
            Attempt::Verified(record)
        } else {
            self.merkle_failures += 1;
            Attempt::MerkleFailed
        }
    }

    /// Concaténation des K sources : les premiers de `symbols` et la zone connue, nulle.
    fn concat_sources(&mut self) -> Attempt {
        self.attempts += 1;
        let j = self.job;
        let k = j.k as usize;
        let mut record = vec![0u8; k * SYMBOL_SIZE];
        for (esi, s) in &j.symbols[..j.need()] {
            let at = *esi as usize * SYMBOL_SIZE;
            record[at..at + SYMBOL_SIZE].copy_from_slice(s);
        }
        // F ≤ K·T par définition de K ; le bourrage RaptorQ final doit être nul.
        let f = usize::try_from(j.record_len)
            .unwrap_or(usize::MAX)
            .min(record.len());
        if record[f..].iter().any(|&b| b != 0) {
            self.fec_failures += 1;
            return Attempt::Inconsistent;
        }
        record.truncate(f);
        self.verify(record)
    }

    /// Décodage RaptorQ sur le sous-ensemble `indices` de `symbols`, plus la zone connue. Le
    /// plafond du décodeur compte les deux : sinon le second symbole utile serait refusé.
    fn fec(&mut self, indices: &mut dyn Iterator<Item = usize>, count: usize) -> Attempt {
        self.attempts += 1;
        let j = self.job;
        let limit = (count + j.padding.len()).max(1);
        let Ok(mut dec) = BlockDecoder::with_symbol_limit(j.record_len, limit) else {
            self.fec_failures += 1;
            return Attempt::Rank;
        };
        for i in indices {
            if let Some((esi, s)) = j.symbols.get(i) {
                dec.push(*esi, s);
            }
        }
        for esi in j.padding.clone() {
            dec.push(esi, &[0; SYMBOL_SIZE]);
        }
        debug_assert_eq!(
            dec.stats().refused_limit,
            0,
            "symbole refusé par le plafond"
        );
        match dec.try_decode() {
            Some(record) => self.verify(record),
            None => {
                self.fec_failures += 1;
                if dec.status() == DecodeStatus::Inconsistent {
                    Attempt::Inconsistent
                } else {
                    Attempt::Rank
                }
            }
        }
    }

    fn finish(self, verdict: Verdict) -> DecodeResult {
        DecodeResult {
            session: self.job.session,
            block: self.job.block,
            verdict,
            attempts: self.attempts,
            fec_failures: self.fec_failures,
            merkle_failures: self.merkle_failures,
            short: self.job.short,
            stored_at_dispatch: self.job.stored_at_dispatch,
            worker: 0,
            panicked: false,
        }
    }
}

/// Exécute la stratégie complète pour un bloc.
/// Comme [`run_job`], mais une panique de la bibliothèque de décodage devient un résultat
/// (quarantaine, compté comme une tentative en échec) au lieu de tuer le thread : un thread de
/// travail mort laisserait sinon son bloc indéfiniment en DECODING.
pub(crate) fn run_job_guarded(job: &DecodeJob) -> DecodeResult {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_job(job))) {
        Ok(r) => r,
        Err(_) => DecodeResult {
            session: job.session,
            block: job.block,
            verdict: Verdict::Quarantine,
            attempts: 1,
            fec_failures: 1,
            merkle_failures: 0,
            short: job.short,
            stored_at_dispatch: job.stored_at_dispatch,
            worker: 0,
            panicked: true,
        },
    }
}

pub(crate) fn run_job(job: &DecodeJob) -> DecodeResult {
    let mut ctx = Ctx {
        job,
        attempts: 0,
        fec_failures: 0,
        merkle_failures: 0,
    };
    let n = job.symbols.len();
    let need = job.need();
    if job.k == 0 || n < need {
        return ctx.finish(Verdict::NeedMore);
    }
    let max = job.max_attempts.max(1);

    // 1. Ensemble complet.
    // `symbols` est trié et sans ESI de la zone connue : si le dernier des `need` premiers est
    // une source, ils le sont tous et aucune ne manque.
    let sources_complete = need == 0 || job.symbols[need - 1].0 < job.k;
    let first = if sources_complete {
        ctx.concat_sources()
    } else {
        ctx.fec(&mut (0..n), n)
    };
    match first {
        Attempt::Verified(r) => return ctx.finish(Verdict::Verified(r)),
        Attempt::Rank => return ctx.finish(Verdict::NeedMore),
        Attempt::MerkleFailed | Attempt::Inconsistent => {}
    }

    // 2. Exclusion de groupes contigus.
    // Sans symbole nécessaire (fichier vide), aucun symbole reçu n'est en cause.
    let surplus = n - need;
    if surplus == 0 || need == 0 {
        return ctx.finish(Verdict::Quarantine);
    }
    let remaining = (max - ctx.attempts) as usize;
    if remaining == 0 {
        return ctx.finish(Verdict::Quarantine);
    }
    let group_budget = (remaining * 3).div_ceil(4).max(1);
    let group = surplus
        .saturating_sub(MARGIN)
        .max(n.div_ceil(group_budget))
        .clamp(1, surplus);
    let mut start = 0;
    while start < n && ctx.attempts < max {
        let end = (start + group).min(n);
        let count = n - (end - start);
        let mut it = (0..start).chain(end..n);
        if let Attempt::Verified(r) = ctx.fec(&mut it, count) {
            return ctx.finish(Verdict::Verified(r));
        }
        start = end;
    }

    // 3. Sous-ensembles pseudo-aléatoires du besoin + marge.
    let size = (need + MARGIN).min(n);
    let mut rng = SplitMix::new(job.seed ^ (u64::from(job.block) << 32));
    let mut idx: Vec<usize> = (0..n).collect();
    while ctx.attempts < max && size < n {
        for i in 0..size {
            let j = i + rng.below((n - i) as u64) as usize;
            idx.swap(i, j);
        }
        let mut chosen = idx[..size].to_vec();
        chosen.sort_unstable();
        if let Attempt::Verified(r) = ctx.fec(&mut chosen.into_iter(), size) {
            return ctx.finish(Verdict::Verified(r));
        }
    }
    ctx.finish(Verdict::Quarantine)
}

/// Longueur réelle d'un record valide ; les octets du chunk sont `record[..chunk_len]` et la
/// preuve `record[CHUNK_SIZE..]`.
pub(crate) fn proof_of(record: &[u8]) -> Vec<[u8; 32]> {
    record
        .get(CHUNK_SIZE..)
        .unwrap_or(&[])
        .chunks_exact(32)
        .map(|c| {
            let mut h = [0u8; 32];
            h.copy_from_slice(c);
            h
        })
        .collect()
}

/// Un à deux threads de décodage. Chaque thread a sa propre file d'un seul travail ; les
/// résultats reviennent par une file bornée au nombre de threads. Le thread propriétaire ne
/// confie un travail qu'à un thread libre : aucune file ne peut croître, aucun envoi ne bloque.
/// Feature `threads` ; sans elle, le récepteur décode sur le fil appelant.
#[cfg(feature = "threads")]
pub(crate) struct WorkerPool {
    senders: Vec<SyncSender<DecodeJob>>,
    busy: Vec<bool>,
    results: Receiver<DecodeResult>,
    handles: Vec<JoinHandle<()>>,
}

#[cfg(feature = "threads")]
impl WorkerPool {
    pub(crate) fn new(threads: usize) -> std::io::Result<WorkerPool> {
        let (res_tx, results) = mpsc::sync_channel::<DecodeResult>(threads.max(1));
        let mut senders = Vec::new();
        let mut handles = Vec::new();
        for worker in 0..threads {
            let (tx, rx) = mpsc::sync_channel::<DecodeJob>(1);
            let res_tx = res_tx.clone();
            let handle = std::thread::Builder::new()
                .name(format!("vq-rx-decode-{worker}"))
                .spawn(move || {
                    while let Ok(job) = rx.recv() {
                        let mut r = run_job_guarded(&job);
                        r.worker = worker;
                        if res_tx.send(r).is_err() {
                            break;
                        }
                    }
                })?;
            senders.push(tx);
            handles.push(handle);
        }
        Ok(WorkerPool {
            busy: vec![false; senders.len()],
            senders,
            results,
            handles,
        })
    }

    pub(crate) fn has_idle(&self) -> bool {
        self.busy.iter().any(|b| !b)
    }

    pub(crate) fn busy_count(&self) -> usize {
        self.busy.iter().filter(|b| **b).count()
    }

    /// Confie un travail à un thread libre ; s'il n'y en a pas, ou si le thread a disparu,
    /// le travail est exécuté sur place (jamais perdu).
    pub(crate) fn dispatch(&mut self, job: DecodeJob) -> Option<DecodeResult> {
        let Some(i) = self.busy.iter().position(|b| !b) else {
            return Some(run_job_guarded(&job));
        };
        match self.senders[i].try_send(job) {
            Ok(()) => {
                self.busy[i] = true;
                None
            }
            Err(TrySendError::Full(job)) | Err(TrySendError::Disconnected(job)) => {
                Some(run_job_guarded(&job))
            }
        }
    }

    fn mark(&mut self, r: &DecodeResult) {
        if let Some(b) = self.busy.get_mut(r.worker) {
            *b = false;
        }
    }

    /// Résultats disponibles, sans attendre.
    pub(crate) fn try_collect(&mut self) -> Vec<DecodeResult> {
        let mut out = Vec::new();
        // Vide ou déconnectée : rien de plus à collecter maintenant.
        while let Ok(r) = self.results.try_recv() {
            self.mark(&r);
            out.push(r);
        }
        out
    }

    /// Attend un résultat si au moins un thread travaille.
    pub(crate) fn recv_blocking(&mut self) -> Option<DecodeResult> {
        if self.busy_count() == 0 {
            return None;
        }
        match self.results.recv() {
            Ok(r) => {
                self.mark(&r);
                Some(r)
            }
            Err(_) => {
                // Tous les threads ont disparu : plus rien ne reviendra.
                self.busy.iter_mut().for_each(|b| *b = false);
                None
            }
        }
    }
}

#[cfg(feature = "threads")]
impl Drop for WorkerPool {
    fn drop(&mut self) {
        // Fermer les files de travail fait sortir les threads de leur boucle.
        self.senders.clear();
        for h in self.handles.drain(..) {
            let _ = h.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vq_content::{leaf_hash, record_len_for_depth};
    use vq_fountain::BlockEncoder;

    /// Record d'un fichier d'un seul chunk (d = 0) et sa racine (= feuille).
    fn single_chunk(len: usize) -> (Vec<u8>, [u8; 32]) {
        let f = record_len_for_depth(0).expect("F");
        let mut record = vec![0u8; f];
        for (i, b) in record[..len].iter_mut().enumerate() {
            *b = (i * 7 + 3) as u8;
        }
        let root = leaf_hash(0, &record[..len]).expect("feuille");
        (record, root)
    }

    fn job(
        record: &[u8],
        root: [u8; 32],
        len: u32,
        esis: &[u32],
        corrupt: Option<u32>,
    ) -> DecodeJob {
        let enc = BlockEncoder::new(record).expect("encodeur");
        let symbols = esis
            .iter()
            .map(|&e| {
                let mut s = enc.symbol(e);
                if Some(e) == corrupt {
                    s[17] ^= 0x40;
                }
                (e, s)
            })
            .collect();
        DecodeJob {
            session: [0; 32],
            block: 0,
            record_len: record.len() as u64,
            k: enc.k(),
            chunk_len: len,
            depth: 0,
            root,
            symbols,
            padding: 0..0,
            short: false,
            stored_at_dispatch: esis.len() as u32,
            max_attempts: 12,
            seed: 1,
        }
    }

    #[test]
    fn sources_only_and_repairs() {
        let (record, root) = single_chunk(1000);
        let k = 1024u32;
        let all: Vec<u32> = (0..k).collect();
        let r = run_job(&job(&record, root, 1000, &all, None));
        assert_eq!(r.verdict, Verdict::Verified(record.clone()));
        assert_eq!((r.attempts, r.fec_failures, r.merkle_failures), (1, 0, 0));
        // Sources manquantes remplacées par des réparations.
        let mixed: Vec<u32> = (10..k + 12).collect();
        let r = run_job(&job(&record, root, 1000, &mixed, None));
        assert_eq!(r.verdict, Verdict::Verified(record));
    }

    #[test]
    fn corrupted_symbol_is_excluded() {
        let (record, root) = single_chunk(262_144);
        let k = 1024u32;
        let esis: Vec<u32> = (0..k + 40).collect();
        let r = run_job(&job(&record, root, 262_144, &esis, Some(5)));
        assert_eq!(r.verdict, Verdict::Verified(record.clone()));
        assert!(r.merkle_failures + r.fec_failures >= 1);
        assert_eq!(r.attempts, r.merkle_failures + r.fec_failures + 1);
        // Sans surplus, impossible de savoir quel symbole écarter : quarantaine.
        let esis: Vec<u32> = (0..k).collect();
        let r = run_job(&job(&record, root, 262_144, &esis, Some(5)));
        assert_eq!(r.verdict, Verdict::Quarantine);
        // Rang insuffisant : on attend.
        let esis: Vec<u32> = (0..k - 1).collect();
        let r = run_job(&job(&record, root, 262_144, &esis, None));
        assert_eq!(r.verdict, Verdict::NeedMore);
    }
}
