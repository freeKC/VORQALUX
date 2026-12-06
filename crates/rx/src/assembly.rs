//! Assemblage des fragments V1 en symboles et manifestes de 256 octets (DOSSIER §5), et
//! tampon borné des symboles reçus avant manifeste validé.
//!
//! Identité d'un fragment : (tag, type, bloc, ESI, fragment). Le type est implicite dans la
//! clé : un manifeste porte toujours le bloc 0xffffffff, interdit aux données. Voie, tuile et
//! horodatage n'y participent pas.
//!
//! Conflits : toute copie d'un même fragment doit être identique. Une copie différente n'écrase
//! rien et n'est pas ignorée : les versions sont gardées avec leur nombre d'apparitions et le
//! symbole reste en quarantaine tant qu'aucune version ne mène d'au moins `lead` répétitions.
//! Ce n'est jamais « premier arrivé gagne ». Les versions livrées sont identifiées par une
//! empreinte non linéaire (SHA-256 tronqué), jamais par un CRC : un faux de même CRC32C reste
//! une version distincte.
//!
//! Persistance : le LRU d'assemblage est en RAM. Un symbole incomplet évincé est rendu à
//! l'appelant ([`Pushed::evicted`]), qui peut en écrire les fragments dans le magasin de la
//! session ; à la création d'une entrée, l'appelant peut fournir les fragments persistés
//! ([`Restored`]), qui comptent comme une apparition chacun et restent soumis à la détection
//! des conflits.

use std::collections::{HashSet, VecDeque};

use vq_wire::NO_BLOCK;

use crate::lru::Lru;
use crate::progress::Counters;
use crate::store::{fingerprint, Fingerprint};

pub(crate) const FRAGMENTS: usize = 8;
pub(crate) const FRAGMENT_LEN: usize = 32;
/// Versions conflictuelles gardées par fragment en plus de la première.
pub(crate) const MAX_ALT_VERSIONS: usize = 3;

/// Clé d'un symbole en cours d'assemblage ; `block == NO_BLOCK` désigne le manifeste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct AsmKey {
    pub tag: [u8; 8],
    pub block: u32,
    pub esi: u32,
}

impl AsmKey {
    pub(crate) fn manifest(tag: [u8; 8]) -> AsmKey {
        AsmKey {
            tag,
            block: NO_BLOCK,
            esi: 0,
        }
    }

    pub(crate) fn is_manifest(&self) -> bool {
        self.block == NO_BLOCK
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Alt {
    pub frag: u8,
    pub payload: [u8; FRAGMENT_LEN],
    votes: u16,
    /// Déjà écrite dans le magasin de la session.
    pub persisted: bool,
}

/// Fragments persistés d'un symbole incomplet, relus du magasin.
#[derive(Debug, Clone)]
pub(crate) struct Restored {
    /// Fragments primaires présents.
    pub mask: u8,
    pub data: [u8; 256],
    /// Copies différentes d'un fragment déjà présent (conflits persistés).
    pub alts: Vec<(u8, [u8; FRAGMENT_LEN])>,
}

impl Restored {
    pub(crate) fn fragment_count(&self) -> u64 {
        u64::from(self.mask.count_ones()) + self.alts.len() as u64
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Partial {
    pub data: [u8; 256],
    pub present: u8,
    votes: [u16; FRAGMENTS],
    pub alts: Vec<Alt>,
    /// Empreinte du dernier symbole livré : une même version n'est livrée qu'une fois.
    emitted: Option<Fingerprint>,
    quarantined: bool,
    /// Fragments primaires déjà écrits dans le magasin de la session.
    pub persisted: u8,
    /// L'entrée a été amorcée par des fragments persistés.
    restored: bool,
}

impl Partial {
    fn new() -> Partial {
        Partial {
            data: [0; 256],
            present: 0,
            votes: [0; FRAGMENTS],
            alts: Vec::new(),
            emitted: None,
            quarantined: false,
            persisted: 0,
            restored: false,
        }
    }

    fn from_restored(r: Restored) -> Partial {
        let mut p = Partial::new();
        p.data = r.data;
        p.present = r.mask;
        p.persisted = r.mask;
        p.restored = true;
        for (f, v) in p.votes.iter_mut().enumerate() {
            if r.mask & (1 << f) != 0 {
                *v = 1;
            }
        }
        p.alts = r
            .alts
            .into_iter()
            .map(|(frag, payload)| Alt {
                frag,
                payload,
                votes: 1,
                persisted: true,
            })
            .collect();
        p
    }

    #[cfg(test)]
    pub(crate) fn fragment_count(&self) -> u64 {
        u64::from(self.present.count_ones()) + self.alts.len() as u64
    }

    /// Fragments (primaires et versions) pas encore écrits dans le magasin.
    pub(crate) fn unpersisted_count(&self) -> u64 {
        u64::from((self.present & !self.persisted).count_ones())
            + self.alts.iter().filter(|a| !a.persisted).count() as u64
    }

    /// Version retenue du fragment `f`, ou `None` si le conflit n'est pas tranché.
    fn resolve(&self, f: usize, lead: u16) -> Option<[u8; FRAGMENT_LEN]> {
        let mut primary = [0u8; FRAGMENT_LEN];
        primary.copy_from_slice(&self.data[f * FRAGMENT_LEN..(f + 1) * FRAGMENT_LEN]);
        let mut best = (primary, self.votes[f]);
        let mut second = 0u16;
        let mut contested = false;
        for alt in self.alts.iter().filter(|a| usize::from(a.frag) == f) {
            contested = true;
            if alt.votes > best.1 {
                second = best.1;
                best = (alt.payload, alt.votes);
            } else {
                second = second.max(alt.votes);
            }
        }
        if !contested || best.1 >= second.saturating_add(lead) {
            Some(best.0)
        } else {
            None
        }
    }
}

/// Issue de l'ajout d'un fragment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FragOutcome {
    New,
    Duplicate,
    Conflict,
    Refused,
}

pub(crate) struct Pushed {
    pub outcome: FragOutcome,
    /// Symbole (ou manifeste) complet et non ambigu, livré une seule fois par version.
    pub symbol: Option<[u8; 256]>,
    /// Symbole incomplet évincé du LRU par cette insertion : à persister ou à compter perdu.
    pub evicted: Option<(AsmKey, Partial)>,
}

pub(crate) struct Assembler {
    lru: Lru<AsmKey, Partial>,
    lead: u16,
}

impl Assembler {
    pub(crate) fn new(capacity: usize, lead: u16) -> Assembler {
        Assembler {
            lru: Lru::new(capacity),
            lead,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.lru.len()
    }

    pub(crate) fn contains(&self, key: &AsmKey) -> bool {
        self.lru.contains(key)
    }

    pub(crate) fn estimated_bytes(&self) -> u64 {
        let alts: u64 = self
            .lru
            .values()
            .map(|p| (p.alts.capacity() * std::mem::size_of::<Alt>()) as u64)
            .sum();
        // Entrée de HashMap (clé + valeur + estampille) et entrée de l'index d'ordre.
        let per_entry =
            std::mem::size_of::<(AsmKey, (Partial, u64))>() + std::mem::size_of::<(u64, AsmKey)>();
        self.lru.len() as u64 * per_entry as u64 + alts
    }

    /// Un manifeste est-il en cours d'assemblage (fragments reçus, non encore livré) ?
    pub(crate) fn has_pending_manifest(&self) -> bool {
        self.lru
            .keys()
            .any(|k| k.is_manifest() && self.lru.peek(k).is_some_and(|p| p.emitted.is_none()))
    }

    /// Oublie tout ce qui concerne `tag` (collision de tag).
    pub(crate) fn forget_tag(&mut self, tag: &[u8; 8]) {
        let keys: Vec<AsmKey> = self.lru.keys().filter(|k| &k.tag == tag).copied().collect();
        for k in keys {
            self.lru.remove(&k);
        }
    }

    /// Visite les symboles de données incomplets de `tag` (persistance avant fermeture).
    pub(crate) fn for_each_incomplete(
        &mut self,
        tag: &[u8; 8],
        f: &mut dyn FnMut(&AsmKey, &mut Partial),
    ) {
        let keys: Vec<AsmKey> = self
            .lru
            .keys()
            .filter(|k| &k.tag == tag && !k.is_manifest())
            .copied()
            .collect();
        for k in keys {
            if let Some(p) = self.lru.peek_mut(&k) {
                if p.emitted.is_none() {
                    f(&k, p);
                }
            }
        }
    }

    /// Ajoute un fragment. `restored` (fragments persistés) n'est utilisé que si la clé
    /// n'est pas déjà en cours d'assemblage.
    pub(crate) fn push(
        &mut self,
        key: AsmKey,
        frag: u8,
        payload: &[u8; FRAGMENT_LEN],
        restored: Option<Restored>,
        counters: &mut Counters,
    ) -> Pushed {
        let f = usize::from(frag);
        if f >= FRAGMENTS {
            // Exclu par la validation de vq-wire ; défense en profondeur sans panique.
            counters.packets_invalid += 1;
            return Pushed {
                outcome: FragOutcome::Refused,
                symbol: None,
                evicted: None,
            };
        }
        let mut evicted = None;
        if !self.lru.contains(&key) {
            let fresh = match restored {
                Some(r) => Partial::from_restored(r),
                None => Partial::new(),
            };
            if let Some((k, old)) = self.lru.insert(key, fresh) {
                if old.emitted.is_some() {
                    counters.assembly_evictions_complete += 1;
                } else {
                    counters.assembly_evictions_incomplete += 1;
                    evicted = Some((k, old));
                }
            }
        }
        let lead = self.lead;
        let Some(p) = self.lru.get_mut(&key) else {
            // Impossible : l'entrée vient d'être insérée (capacité ≥ 1).
            return Pushed {
                outcome: FragOutcome::Refused,
                symbol: None,
                evicted,
            };
        };
        let bit = 1u8 << f;
        let range = f * FRAGMENT_LEN..(f + 1) * FRAGMENT_LEN;
        let outcome = if p.present & bit == 0 {
            p.data[range].copy_from_slice(payload);
            p.present |= bit;
            p.votes[f] = 1;
            counters.fragments_new += 1;
            FragOutcome::New
        } else if &p.data[range] == payload.as_slice() {
            p.votes[f] = p.votes[f].saturating_add(1);
            counters.fragments_duplicate += 1;
            FragOutcome::Duplicate
        } else if let Some(alt) = p
            .alts
            .iter_mut()
            .find(|a| usize::from(a.frag) == f && &a.payload == payload)
        {
            alt.votes = alt.votes.saturating_add(1);
            counters.fragments_duplicate += 1;
            FragOutcome::Duplicate
        } else {
            counters.fragment_conflicts += 1;
            if p.alts.iter().filter(|a| usize::from(a.frag) == f).count() >= MAX_ALT_VERSIONS {
                counters.fragment_versions_refused += 1;
                FragOutcome::Refused
            } else {
                p.alts.push(Alt {
                    frag,
                    payload: *payload,
                    votes: 1,
                    persisted: false,
                });
                FragOutcome::Conflict
            }
        };

        if p.present != 0xff {
            return Pushed {
                outcome,
                symbol: None,
                evicted,
            };
        }
        let mut sym = [0u8; 256];
        for i in 0..FRAGMENTS {
            match p.resolve(i, lead) {
                Some(v) => sym[i * FRAGMENT_LEN..(i + 1) * FRAGMENT_LEN].copy_from_slice(&v),
                None => {
                    if !p.quarantined {
                        p.quarantined = true;
                        counters.assembly_quarantined_symbols += 1;
                    }
                    return Pushed {
                        outcome,
                        symbol: None,
                        evicted,
                    };
                }
            }
        }
        p.quarantined = false;
        let fp = fingerprint(&sym);
        if p.emitted == Some(fp) {
            return Pushed {
                outcome,
                symbol: None,
                evicted,
            };
        }
        if p.emitted.is_none() && p.restored {
            counters.symbols_completed_from_persisted += 1;
        }
        p.emitted = Some(fp);
        Pushed {
            outcome,
            symbol: Some(sym),
            evicted,
        }
    }
}

/// Symbole reçu avant que son manifeste soit validé et confirmé.
#[derive(Debug, Clone)]
pub(crate) struct PreSymbol {
    pub tag: [u8; 8],
    pub block: u32,
    pub esi: u32,
    pub data: Box<[u8; 256]>,
    at_ms: u64,
    fp: Fingerprint,
}

/// Coût comptable d'un symbole en attente : données + métadonnées + entrée de déduplication.
pub(crate) const PRE_SYMBOL_COST: usize = 352;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PreOutcome {
    Buffered,
    Duplicate,
    Dropped,
}

/// Tampon FIFO borné en octets et en âge (DOSSIER §5 : 4 Mio / 30 s, sinon jeter).
pub(crate) struct PreBuffer {
    queue: VecDeque<PreSymbol>,
    keys: HashSet<([u8; 8], u32, u32, Fingerprint)>,
    bytes: usize,
    cap: usize,
    max_age_ms: u64,
}

impl PreBuffer {
    pub(crate) fn new(cap: usize, max_age_ms: u64) -> PreBuffer {
        PreBuffer {
            queue: VecDeque::new(),
            keys: HashSet::new(),
            bytes: 0,
            cap,
            max_age_ms,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.queue.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    pub(crate) fn bytes(&self) -> usize {
        self.bytes
    }

    fn pop_front(&mut self) -> Option<PreSymbol> {
        let s = self.queue.pop_front()?;
        self.keys.remove(&(s.tag, s.block, s.esi, s.fp));
        self.bytes = self.bytes.saturating_sub(PRE_SYMBOL_COST);
        Some(s)
    }

    /// Jette les symboles plus vieux que l'âge maximal (horloge fournie par l'appelant).
    pub(crate) fn expire(&mut self, now_ms: u64, counters: &mut Counters) {
        while let Some(front) = self.queue.front() {
            if now_ms.saturating_sub(front.at_ms) <= self.max_age_ms {
                break;
            }
            self.pop_front();
            counters.prebuffer_expired += 1;
        }
    }

    pub(crate) fn push(
        &mut self,
        tag: [u8; 8],
        block: u32,
        esi: u32,
        data: &[u8; 256],
        now_ms: u64,
        counters: &mut Counters,
    ) -> PreOutcome {
        self.expire(now_ms, counters);
        let fp = fingerprint(data);
        if self.keys.contains(&(tag, block, esi, fp)) {
            counters.prebuffer_duplicates += 1;
            return PreOutcome::Duplicate;
        }
        if PRE_SYMBOL_COST > self.cap {
            counters.prebuffer_overflow += 1;
            return PreOutcome::Dropped;
        }
        while self.bytes + PRE_SYMBOL_COST > self.cap {
            if self.pop_front().is_none() {
                break;
            }
            counters.prebuffer_overflow += 1;
        }
        self.keys.insert((tag, block, esi, fp));
        self.queue.push_back(PreSymbol {
            tag,
            block,
            esi,
            data: Box::new(*data),
            at_ms: now_ms,
            fp,
        });
        self.bytes += PRE_SYMBOL_COST;
        counters.prebuffer_buffered += 1;
        PreOutcome::Buffered
    }

    /// Retire et rend, dans l'ordre d'arrivée, tous les symboles de `tag`.
    pub(crate) fn drain_tag(&mut self, tag: &[u8; 8]) -> Vec<PreSymbol> {
        let mut out = Vec::new();
        let mut keep = VecDeque::with_capacity(self.queue.len());
        for s in self.queue.drain(..) {
            if &s.tag == tag {
                out.push(s);
            } else {
                keep.push_back(s);
            }
        }
        self.queue = keep;
        for s in &out {
            self.keys.remove(&(s.tag, s.block, s.esi, s.fp));
        }
        self.bytes = self.queue.len() * PRE_SYMBOL_COST;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frag(i: u8, v: u8) -> [u8; 32] {
        [v.wrapping_add(i); 32]
    }

    fn key() -> AsmKey {
        AsmKey {
            tag: [1; 8],
            block: 3,
            esi: 9,
        }
    }

    #[test]
    fn assembles_once_and_counts_duplicates() {
        let mut a = Assembler::new(16, 2);
        let mut c = Counters::default();
        let mut done = None;
        for i in (0..8u8).rev() {
            let r = a.push(key(), i, &frag(i, 10), None, &mut c);
            assert_eq!(r.outcome, FragOutcome::New);
            if r.symbol.is_some() {
                done = r.symbol;
            }
        }
        let sym = done.expect("symbole complet");
        assert_eq!(sym[0], 10);
        assert_eq!(sym[255], 17);
        let r = a.push(key(), 3, &frag(3, 10), None, &mut c);
        assert_eq!(r.outcome, FragOutcome::Duplicate);
        assert!(r.symbol.is_none(), "un symbole n'est livré qu'une fois");
        assert_eq!((c.fragments_new, c.fragments_duplicate), (8, 1));
    }

    #[test]
    fn conflict_holds_symbol_until_majority() {
        let mut a = Assembler::new(16, 2);
        let mut c = Counters::default();
        for i in 0..7u8 {
            assert!(a
                .push(key(), i, &frag(i, 10), None, &mut c)
                .symbol
                .is_none());
        }
        // Le fragment 7 arrive d'abord corrompu, puis la bonne version.
        assert!(a
            .push(key(), 7, &[0xee; 32], None, &mut c)
            .symbol
            .is_some_and(|s| s[255] == 0xee));
        // La version corrompue a déjà été livrée (rien ne la contredisait) : c'est le magasin
        // puis Merkle qui trancheront. Une copie différente met le symbole en quarantaine.
        let r = a.push(key(), 7, &frag(7, 10), None, &mut c);
        assert_eq!(r.outcome, FragOutcome::Conflict);
        assert!(r.symbol.is_none());
        assert_eq!(c.assembly_quarantined_symbols, 1);
        // 1 contre 2 : pas encore d'avance suffisante.
        assert!(a
            .push(key(), 7, &frag(7, 10), None, &mut c)
            .symbol
            .is_none());
        // 1 contre 3 : la bonne version l'emporte et le symbole corrigé est livré.
        let r = a.push(key(), 7, &frag(7, 10), None, &mut c);
        assert_eq!(r.symbol.map(|s| s[255]), Some(17));
        assert_eq!(c.fragment_conflicts, 1);
    }

    #[test]
    fn conflict_before_completion_is_never_first_wins() {
        let mut a = Assembler::new(16, 2);
        let mut c = Counters::default();
        a.push(key(), 0, &[1; 32], None, &mut c);
        a.push(key(), 0, &[2; 32], None, &mut c);
        for i in 1..8u8 {
            assert!(a.push(key(), i, &frag(i, 0), None, &mut c).symbol.is_none());
        }
        a.push(key(), 0, &[2; 32], None, &mut c);
        let r = a.push(key(), 0, &[2; 32], None, &mut c);
        assert_eq!(r.symbol.map(|s| s[0]), Some(2));
    }

    #[test]
    fn eviction_returns_incomplete_symbol() {
        let mut a = Assembler::new(2, 2);
        let mut c = Counters::default();
        let mut evicted = Vec::new();
        for esi in 0..3 {
            let k = AsmKey {
                tag: [0; 8],
                block: 0,
                esi,
            };
            if let Some(e) = a.push(k, 0, &[0; 32], None, &mut c).evicted {
                evicted.push(e);
            }
        }
        assert_eq!(a.len(), 2);
        assert_eq!(c.assembly_evictions_incomplete, 1);
        assert_eq!(evicted.len(), 1);
        assert_eq!(evicted[0].0.esi, 0);
        assert_eq!(evicted[0].1.fragment_count(), 1);
        assert_eq!(evicted[0].1.unpersisted_count(), 1);
    }

    #[test]
    fn restored_fragments_complete_and_conflict() {
        let mut a = Assembler::new(4, 2);
        let mut c = Counters::default();
        let mut data = [0u8; 256];
        for i in 0..7usize {
            data[i * 32..(i + 1) * 32].copy_from_slice(&frag(i as u8, 10));
        }
        let restored = Restored {
            mask: 0x7f,
            data,
            alts: Vec::new(),
        };
        let r = a.push(key(), 7, &frag(7, 10), Some(restored.clone()), &mut c);
        assert_eq!(r.symbol.map(|s| s[255]), Some(17));
        assert_eq!(c.symbols_completed_from_persisted, 1);
        // Un fragment différent d'un fragment persisté est un conflit.
        let other = AsmKey { esi: 10, ..key() };
        let r = a.push(other, 0, &[0x55; 32], Some(restored), &mut c);
        assert_eq!(r.outcome, FragOutcome::Conflict);
    }

    #[test]
    fn prebuffer_bounds_size_and_age() {
        let mut c = Counters::default();
        let mut p = PreBuffer::new(3 * PRE_SYMBOL_COST, 30_000);
        for esi in 0..5 {
            assert_eq!(
                p.push([1; 8], 0, esi, &[esi as u8; 256], 0, &mut c),
                PreOutcome::Buffered
            );
        }
        assert_eq!(p.len(), 3);
        assert_eq!(c.prebuffer_overflow, 2);
        assert_eq!(
            p.push([1; 8], 0, 4, &[4; 256], 10, &mut c),
            PreOutcome::Duplicate
        );
        p.expire(30_001, &mut c);
        assert_eq!(p.len(), 0);
        assert_eq!(c.prebuffer_expired, 3);
        p.push([1; 8], 0, 1, &[0; 256], 40_000, &mut c);
        p.push([2; 8], 0, 1, &[0; 256], 40_000, &mut c);
        assert_eq!(p.drain_tag(&[2; 8]).len(), 1);
        assert_eq!(p.len(), 1);
        assert_eq!(p.bytes(), PRE_SYMBOL_COST);
    }
}
