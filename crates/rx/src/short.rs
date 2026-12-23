//! Voie courte des petits contenus (ADR 0022) : le bourrage connu du récepteur.
//!
//! Le dernier chunk d'un fichier est suivi de zéros jusqu'à 262 144 octets (DOSSIER § 6). Le
//! manifeste validé donne sa longueur : les symboles source entièrement faits de ce bourrage sont
//! connus sans être reçus. Tant que le bloc a moins de K symboles, ils complètent les symboles
//! reçus et un décodage est tenté dès que le compte y est. À partir de K symboles, seules les
//! règles ordinaires s'appliquent, comme si cette voie n'existait pas.
//!
//! **Aucune trace.** Tout l'état de cette voie tient dans [`ShortPath`], en mémoire seulement :
//! ni l'état du chunk, ni ses attentes et tours de quarantaine, ni les [`crate::Counters`], ni les
//! LRU, ni le magasin ne sont modifiés par une tentative qui échoue. Seule une réussite, prouvée
//! par Merkle, agit sur la session : par le même commit que les règles ordinaires.

use std::ops::Range;

use vq_content::CHUNK_SIZE;
use vq_fountain::SYMBOL_SIZE;
use vq_wire::ManifestV1;

/// Échecs de vérification après lesquels l'attente double à chaque nouvel échec.
const FIXED_WAITS: u32 = 8;

/// Essais de décodage au plus par bloc entre deux purges, quel que soit ce qui les déclenche
/// (symbole neuf, vote, manque de rang) : 15 lancements de 12 essais, le pire cas des
/// symboles neufs seuls (ADR 0022). Un lancement abandonné après relecture du magasin compte pour
/// un essai. Au plafond, la voie se ferme jusqu'à la purge : seules les règles ordinaires restent,
/// donc une émission hostile ne peut qu'ôter le gain. Le compte est en mémoire et repart de zéro à
/// la réouverture d'une session ; une émission ne peut pas la provoquer pendant une réception, car
/// le récepteur ne change de session de lui-même que si l'active est complète ou suspendue.
const MAX_ATTEMPTS: u32 = 180;

/// Compteurs de la voie courte pour la session active, à part des [`crate::Counters`] : une
/// tentative qui échoue ne doit pas se voir dans ceux-ci.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShortPathCounters {
    /// Travaux de décodage lancés.
    pub jobs: u64,
    /// Reconstructions tentées dans ces travaux.
    pub attempts: u64,
    /// Reconstructions sans solution (rang insuffisant ou bourrage incohérent).
    pub fec_failures: u64,
    /// Reconstructions rejetées par la preuve Merkle.
    pub merkle_failures: u64,
    /// Paniques de la bibliothèque de décodage, traitées comme un échec de vérification.
    pub panics: u64,
    /// Chunks prouvés et commités par cette voie.
    pub successes: u64,
    /// Fermetures parce qu'un symbole reçu dans la zone de bourrage n'est pas nul (émetteur non
    /// conforme ou symbole corrompu).
    pub nonzero_padding: u64,
    /// Lectures du magasin ou écritures du chunk en échec : la tentative est abandonnée, les
    /// règles ordinaires traiteront l'erreur si elle se reproduit.
    pub io_failures: u64,
}

/// État de la voie courte d'une session. Un seul bloc par fichier peut porter du bourrage connu :
/// le dernier.
#[derive(Debug, Clone)]
pub(crate) struct ShortPath {
    pub block: u32,
    /// ESI des symboles source entièrement faits de bourrage.
    padding: Range<u32>,
    /// Symboles utiles nécessaires : K moins la zone connue.
    need: u32,
    /// Fermée : aucune zone connue, ou émission contredite par un symbole reçu.
    closed: bool,
    pub ready: bool,
    pub inflight: bool,
    /// Prochaine tentative quand le nombre de symboles utiles atteint cette valeur.
    retry_at: u32,
    /// Échecs de vérification.
    failures: u32,
    /// Essais comptés depuis la dernière purge, au plus [`MAX_ATTEMPTS`].
    spent: u32,
    pub counters: ShortPathCounters,
}

impl ShortPath {
    pub(crate) fn new(m: &ManifestV1) -> ShortPath {
        let block = m.chunk_count.saturating_sub(1);
        let full = (CHUNK_SIZE / SYMBOL_SIZE) as u32;
        // Le symbole à moitié rempli et les symboles de preuve (ESI ≥ `full`) sont inconnus.
        let first = m
            .chunk_len(block)
            .map_or(full, |len| len.div_ceil(SYMBOL_SIZE as u32))
            .min(full);
        let padding = first..full;
        ShortPath {
            block,
            need: m.symbols_per_block().saturating_sub(full - first),
            closed: padding.is_empty(),
            padding,
            ready: false,
            inflight: false,
            retry_at: 0,
            failures: 0,
            spent: 0,
            counters: ShortPathCounters::default(),
        }
    }

    /// Voie sans objet, fermée pour de bon : récepteur aux règles d'avant l'ADR 0022.
    #[cfg(test)]
    pub(crate) fn disabled() -> ShortPath {
        ShortPath {
            block: u32::MAX,
            padding: 0..0,
            need: u32::MAX,
            closed: true,
            ready: false,
            inflight: false,
            retry_at: 0,
            failures: 0,
            spent: 0,
            counters: ShortPathCounters::default(),
        }
    }

    /// Essais encore permis avant la prochaine purge.
    pub(crate) fn budget(&self) -> u32 {
        MAX_ATTEMPTS.saturating_sub(self.spent)
    }

    /// Compte des essais ; au plafond, la voie se ferme jusqu'à la purge.
    pub(crate) fn spend(&mut self, attempts: u32) {
        self.spent = self.spent.saturating_add(attempts);
        if self.budget() == 0 {
            self.close();
        }
    }

    pub(crate) fn padding(&self) -> &Range<u32> {
        &self.padding
    }

    pub(crate) fn need(&self) -> u32 {
        self.need
    }

    pub(crate) fn failures(&self) -> u32 {
        self.failures
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.closed
    }

    /// Ferme la voie si ce symbole contredit le bourrage nul. Vrai si elle vient de se fermer.
    pub(crate) fn contradicted_by(&mut self, esi: u32, data: &[u8; SYMBOL_SIZE]) -> bool {
        if self.closed || !self.padding.contains(&esi) || data.iter().all(|&b| b == 0) {
            return false;
        }
        self.counters.nonzero_padding += 1;
        self.close();
        true
    }

    pub(crate) fn close(&mut self) {
        self.closed = true;
        self.ready = false;
    }

    /// Le bloc repart de zéro (purge) ou redevient à recevoir (révocation) : rien de ce que la
    /// voie avait retenu des symboles précédents ne vaut encore.
    pub(crate) fn reset(&mut self) {
        self.closed = self.padding.is_empty();
        self.ready = false;
        self.retry_at = 0;
        self.failures = 0;
        self.spent = 0;
    }

    /// Lève l'attente en cours : la version retenue d'un symbole a changé.
    pub(crate) fn lift_wait(&mut self) {
        self.retry_at = 0;
    }

    /// Une tentative est-elle permise avec `useful` symboles utiles ?
    pub(crate) fn allows(&self, useful: u32) -> bool {
        !self.closed && !self.inflight && useful >= self.need && useful >= self.retry_at
    }

    /// Rang insuffisant : nouvel essai au symbole utile suivant.
    pub(crate) fn wait_one(&mut self, useful: u32) {
        self.retry_at = useful.saturating_add(1);
    }

    /// Vérification en échec : attente de max(4, besoin / 16) symboles utiles, doublée à chaque
    /// échec à partir du neuvième. Sans symbole reçu à écarter (fichier vide), un nouvel essai
    /// donnerait le même résultat : la voie se ferme.
    pub(crate) fn failed(&mut self, useful: u32) {
        if self.need == 0 {
            self.close();
            return;
        }
        self.failures = self.failures.saturating_add(1);
        let doublings = self.failures.saturating_sub(FIXED_WAITS).min(16);
        let wait = (self.need / 16).max(4) << doublings;
        self.retry_at = useful.saturating_add(wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn short(size: u64) -> ShortPath {
        ShortPath::new(&ManifestV1::new(size, [1; 32], [2; 32], "a").expect("manifeste"))
    }

    #[test]
    fn known_zone_and_need() {
        let vu = |size| {
            let s = short(size);
            (s.block, s.padding.clone(), s.need, s.closed)
        };
        assert_eq!(vu(0), (0, 0..1024, 0, false));
        assert_eq!(vu(1), (0, 1..1024, 1, false));
        assert_eq!(vu(256), (0, 1..1024, 1, false));
        assert_eq!(vu(257), (0, 2..1024, 2, false));
        assert_eq!(vu(261_888), (0, 1023..1024, 1023, false));
        assert_eq!(vu(261_889), (0, 1024..1024, 1024, true));
        assert_eq!(vu(262_144), (0, 1024..1024, 1024, true));
        // Deux blocs : K = 1025, le symbole 1024 porte la preuve et reste inconnu.
        assert_eq!(vu(262_145), (1, 1..1024, 2, false));
        assert_eq!(vu(307_200), (1, 176..1024, 177, false));
    }

    /// Au plus 15 lancements avant K = 1 024 symboles si chaque tentative est rejetée (ADR 0022).
    #[test]
    fn launches_are_bounded() {
        for u in [1u32, 2, 40, 200, 400, 800, 1000, 1023] {
            let mut s = short(u64::from(u) * 256);
            let launches = (0..1024)
                .filter(|&useful| {
                    let go = s.allows(useful);
                    if go {
                        s.failed(useful);
                    }
                    go
                })
                .count();
            assert!((1..=15).contains(&launches), "u = {u} : {launches}");
            if u == 1 {
                assert_eq!(launches, 15);
            }
        }
    }
}
