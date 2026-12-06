//! Entonnoir de débits du pipeline de réception (contrat normatif : docs/TRACE_FUNNEL.md).
//!
//! [`Funnel`] est un relevé cumulé, étage par étage, de la capture jusqu'aux octets prouvés par
//! Merkle. Il est dérivé sans rien changer au récepteur : [`Funnel::from_counters`] ne lit que
//! des compteurs existants de [`Counters`] (et deux niveaux de [`Progress`]) ; les étages que
//! `vq-rx` ne voit pas (capture, PHY, type des paquets, symboles complétés) valent `None`
//! (`null` en JSON) tant que l'appelant ne les a pas remplis. Une grandeur non mesurée n'est
//! jamais mise à 0.
//!
//! [`Funnel::rates_since`] calcule entre deux relevés les débits nommés du contrat
//! (`brut_recu_correct_octet_s`, `corrige_octet_s`, `nouveaux_octet_s`, …) et les rendements
//! d'étage en étage ; un débit dont une entrée manque, ou dont la durée est nulle, vaut `None`.
//!
//! Aucune allocation : toutes les grandeurs sont des entiers ou des flottants, la structure
//! peut être construite à chaque ligne de trace.

use serde::{Deserialize, Serialize};
use vq_wire::{ManifestV1, PacketV1};

use crate::progress::{Counters, Progress};

/// Version du contrat de l'entonnoir (champ `funnel_version`).
pub const FUNNEL_VERSION: u64 = 1;

/// Compteurs cumulés de la couche capture et PHY, tenus par l'appelant (thread caméra), que
/// `vq-rx` ne voit pas. Voir docs/TRACE_FUNNEL.md §2.1 pour la définition de chaque champ.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PhyCounters {
    /// Images remises à la couche capture, quelle que soit leur issue.
    pub frames_seen: u64,
    /// Images démodulées (entrée valide, démodulateur exécuté jusqu'au bout).
    pub frames_demodulated: u64,
    /// Images démodulées où l'écran était accroché (verrouillé).
    pub frames_locked: u64,
    /// Couples (tuile, voie) où la voie a été détectée active (pilotes).
    pub lane_tiles_active: u64,
    /// Couples (tuile, voie) où RS + CRC a été tenté.
    pub rs_attempts: u64,
    /// Paquets à RS + CRC valides rendus par le démodulateur (recaptures comprises).
    pub packets_valid: u64,
    /// Tentatives RS + CRC sans paquet valide.
    pub rs_failures: u64,
    /// Couples (tuile, voie) actifs mais sous le seuil de SNR de décodage, sans paquet valide.
    pub low_snr: u64,
    /// Octets corrigés par RS sur les paquets valides.
    pub rs_corrected_bytes: u64,
    /// Paquets valides jamais remis au récepteur (file d'ingestion pleine, troncature).
    pub packets_dropped: u64,
}

/// Relevé cumulé de l'entonnoir, de la capture aux octets vérifiés (docs/TRACE_FUNNEL.md §2).
///
/// Tous les champs sont des compteurs `u64` cumulés et monotones depuis l'ouverture du
/// récepteur, sauf les **niveaux** de la session active `chunks_verified`, `bytes_verified`,
/// `bytes_verified_optical` et `bytes_verified_resumed`, qui suivent la session active
/// (remis à zéro à un changement de session, diminués par une révocation). Les champs
/// `Option` valent `None` (`null`) quand la grandeur n'est pas mesurée.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Funnel {
    /// Version du contrat ([`FUNNEL_VERSION`]) ; 0 si absente d'une ligne lue.
    pub funnel_version: u64,

    // --- Étage 0 : capture et PHY (appelant, `None` tant qu'il ne les remplit pas) ---
    pub phy_frames_seen: Option<u64>,
    pub phy_frames_demodulated: Option<u64>,
    pub phy_frames_locked: Option<u64>,
    pub phy_lane_tiles_active: Option<u64>,
    pub phy_rs_attempts: Option<u64>,
    pub phy_packets_valid: Option<u64>,
    pub phy_rs_failures: Option<u64>,
    pub phy_low_snr: Option<u64>,
    pub phy_rs_corrected_bytes: Option<u64>,
    pub phy_packets_dropped: Option<u64>,

    // --- Étage 1 : paquets remis au récepteur ---
    /// Paquets V1 aux champs valides remis à `ingest_v1` (pause comprise).
    pub packets_accepted: u64,
    /// Paquets ou symboles aux champs invalides.
    pub packets_invalid: u64,
    pub packets_ignored_paused: u64,
    /// Paquets de bourrage (V1 et bulk).
    pub packets_idle: u64,
    /// Paquets V1 de manifeste / de données acceptés hors pause : `vq-rx` ne les distingue pas
    /// par un compteur ; l'appelant les compte d'après `PacketV1::ptype`.
    pub packets_manifest: Option<u64>,
    pub packets_data: Option<u64>,
    /// Chemin bulk (profils denses) : symboles et manifestes complets remis.
    pub bulk_symbols_received: u64,
    pub bulk_manifests_received: u64,

    // --- Étage 2 : fragments V1 (données et manifeste) ---
    pub fragments_new: u64,
    pub fragments_duplicate: u64,
    pub fragment_conflicts: u64,
    pub fragment_versions_refused: u64,
    pub fragments_for_verified_chunks: u64,
    pub fragments_evicted: u64,
    pub fragments_persisted: u64,
    pub fragments_restored: u64,

    // --- Étage 3 : symboles complets ---
    /// Symboles de données complétés par l'assemblage V1 : compté par l'appelant (issues
    /// `IngestOutcome::Symbol(_)` sauf `InvalidBlock`) ; `vq-rx` n'a pas de compteur.
    pub symbols_completed: Option<u64>,
    /// Nouveaux (bloc, ESI) écrits dans le magasin (`Counters::symbols_unique`).
    pub symbols_new: u64,
    pub symbols_duplicate: u64,
    pub symbol_conflicts: u64,
    pub symbols_for_verified_chunks: u64,
    pub symbols_after_complete: u64,
    pub symbols_refused_block_full: u64,
    pub symbols_refused_low_storage: u64,
    pub symbols_refused_versions: u64,
    pub symbols_dropped_collision: u64,
    pub symbols_invalid_block: u64,
    pub symbols_completed_from_persisted: u64,
    /// Symboles relus du disque : non disponible (les enregistrements relus mêlent symboles et
    /// fragments, voir `store_records_recovered`) ; toujours `None` côté `vq-rx`.
    pub symbols_restored: Option<u64>,
    pub store_records_recovered: u64,
    pub prebuffer_buffered: u64,
    pub prebuffer_duplicates: u64,
    pub prebuffer_drained: u64,
    pub prebuffer_expired: u64,
    pub prebuffer_overflow: u64,

    // --- Manifestes et sessions ---
    pub manifests_valid: u64,
    pub manifests_repeated: u64,
    pub manifests_rejected: u64,
    pub sessions_created: u64,
    pub sessions_resumed: u64,

    // --- Étage 4 : décodage et preuve ---
    pub decode_attempts: u64,
    pub decode_successes: u64,
    pub decode_fec_failures: u64,
    pub merkle_failures: u64,
    pub quarantines: u64,
    /// Chunks prouvés et commités par ce récepteur (optiques).
    pub chunks_committed: u64,
    /// Entrées du journal des commits rejouées à la reprise (chunks repris du disque).
    pub commit_entries_replayed: u64,
    pub chunks_revoked: u64,
    /// Niveau : chunks VERIFIED de la session active.
    pub chunks_verified: u64,

    // --- Étage 5 : octets vérifiés (niveaux de la session active) ---
    /// Somme exacte des longueurs des chunks VERIFIED (`Progress::verified_bytes`).
    pub bytes_verified: u64,
    /// Part prouvée par ce récepteur à partir de l'optique.
    pub bytes_verified_optical: Option<u64>,
    /// Part reprise du disque (session persistée).
    pub bytes_verified_resumed: Option<u64>,
}

impl Funnel {
    /// Relevé de tout ce que `vq-rx` sait : compteurs cumulés `c` et niveaux de la session
    /// active (`bytes_verified` = `Progress::verified_bytes`, `chunks_verified` =
    /// `Progress::chunks.verified`). Les champs PHY, `packets_manifest`, `packets_data`,
    /// `symbols_completed` et `symbols_restored` restent `None`.
    ///
    /// Partage optique / reprise : si aucune entrée de journal n'a été rejouée
    /// (`commit_entries_replayed == 0`), aucun chunk n'est venu du disque et tout est optique ;
    /// sinon le partage est inconnu (`None`) jusqu'à [`Funnel::set_verified_at_attach`].
    pub fn from_counters(c: &Counters, bytes_verified: u64, chunks_verified: u32) -> Funnel {
        let no_replay = c.commit_entries_replayed == 0;
        Funnel {
            funnel_version: FUNNEL_VERSION,

            phy_frames_seen: None,
            phy_frames_demodulated: None,
            phy_frames_locked: None,
            phy_lane_tiles_active: None,
            phy_rs_attempts: None,
            phy_packets_valid: None,
            phy_rs_failures: None,
            phy_low_snr: None,
            phy_rs_corrected_bytes: None,
            phy_packets_dropped: None,

            packets_accepted: c.packets_accepted,
            packets_invalid: c.packets_invalid,
            packets_ignored_paused: c.packets_ignored_paused,
            packets_idle: c.packets_idle,
            packets_manifest: None,
            packets_data: None,
            bulk_symbols_received: c.bulk_symbols_received,
            bulk_manifests_received: c.bulk_manifests_received,

            fragments_new: c.fragments_new,
            fragments_duplicate: c.fragments_duplicate,
            fragment_conflicts: c.fragment_conflicts,
            fragment_versions_refused: c.fragment_versions_refused,
            fragments_for_verified_chunks: c.fragments_for_verified_chunks,
            fragments_evicted: c.fragments_evicted,
            fragments_persisted: c.fragments_persisted,
            fragments_restored: c.fragments_restored,

            symbols_completed: None,
            symbols_new: c.symbols_unique,
            symbols_duplicate: c.symbols_duplicate,
            symbol_conflicts: c.symbol_conflicts,
            symbols_for_verified_chunks: c.symbols_for_verified_chunks,
            symbols_after_complete: c.symbols_after_complete,
            symbols_refused_block_full: c.symbols_refused_block_full,
            symbols_refused_low_storage: c.symbols_refused_low_storage,
            symbols_refused_versions: c.symbols_refused_versions,
            symbols_dropped_collision: c.symbols_dropped_collision,
            symbols_invalid_block: c.symbols_invalid_block,
            symbols_completed_from_persisted: c.symbols_completed_from_persisted,
            symbols_restored: None,
            store_records_recovered: c.segment_records_recovered,
            prebuffer_buffered: c.prebuffer_buffered,
            prebuffer_duplicates: c.prebuffer_duplicates,
            prebuffer_drained: c.prebuffer_drained,
            prebuffer_expired: c.prebuffer_expired,
            prebuffer_overflow: c.prebuffer_overflow,

            manifests_valid: c.manifests_valid,
            manifests_repeated: c.manifests_repeated,
            manifests_rejected: c.manifests_rejected,
            sessions_created: c.sessions_created,
            sessions_resumed: c.sessions_resumed,

            decode_attempts: c.decode_attempts,
            decode_successes: c.decode_successes,
            decode_fec_failures: c.decode_fec_failures,
            merkle_failures: c.merkle_failures,
            quarantines: c.quarantines,
            chunks_committed: c.chunks_committed,
            commit_entries_replayed: c.commit_entries_replayed,
            chunks_revoked: c.chunks_revoked,
            chunks_verified: u64::from(chunks_verified),

            bytes_verified,
            bytes_verified_optical: no_replay.then_some(bytes_verified),
            bytes_verified_resumed: no_replay.then_some(0),
        }
    }

    /// Relevé tiré d'un instantané complet du récepteur.
    pub fn from_progress(p: &Progress) -> Funnel {
        Funnel::from_counters(&p.counters, p.verified_bytes, p.chunks.verified)
    }

    /// Complète l'étage capture/PHY avec les compteurs cumulés de l'appelant.
    pub fn set_phy(&mut self, phy: &PhyCounters) {
        self.phy_frames_seen = Some(phy.frames_seen);
        self.phy_frames_demodulated = Some(phy.frames_demodulated);
        self.phy_frames_locked = Some(phy.frames_locked);
        self.phy_lane_tiles_active = Some(phy.lane_tiles_active);
        self.phy_rs_attempts = Some(phy.rs_attempts);
        self.phy_packets_valid = Some(phy.packets_valid);
        self.phy_rs_failures = Some(phy.rs_failures);
        self.phy_low_snr = Some(phy.low_snr);
        self.phy_rs_corrected_bytes = Some(phy.rs_corrected_bytes);
        self.phy_packets_dropped = Some(phy.packets_dropped);
    }

    /// Partage optique / reprise connu de l'appelant : `at_attach` = octets déjà vérifiés de
    /// la session active au moment où elle a été rattachée (reprise : venus du disque ;
    /// création : 0). Borné par `bytes_verified` (une révocation peut l'avoir réduit).
    pub fn set_verified_at_attach(&mut self, at_attach: u64) {
        let resumed = at_attach.min(self.bytes_verified);
        self.bytes_verified_resumed = Some(resumed);
        self.bytes_verified_optical = Some(self.bytes_verified - resumed);
    }

    /// Débits et rendements entre le relevé antérieur `earlier` et `self`, séparés de
    /// `seconds` secondes (docs/TRACE_FUNNEL.md §4). Un débit vaut `None` si la durée n'est
    /// pas un nombre fini strictement positif, si une entrée est `None` dans l'un des relevés
    /// ou si un compteur a reculé (relevés de deux récepteurs différents) ; un rendement vaut
    /// `None` si son entrée est nulle.
    pub fn rates_since(
        &self,
        earlier: &Funnel,
        seconds: f64,
        geom: &FunnelGeometry,
    ) -> FunnelRates {
        let ok = seconds.is_finite() && seconds > 0.0;
        let per_s = |count: Option<u64>, unit: u64| -> Option<f64> {
            if !ok {
                return None;
            }
            count.map(|n| n as f64 * unit as f64 / seconds)
        };
        let d = |a: u64, b: u64| a.checked_sub(b);
        let dopt = |a: Option<u64>, b: Option<u64>| a.zip(b).and_then(|(a, b)| a.checked_sub(b));
        let ratio = |num: Option<u64>, den: Option<u64>| -> Option<f64> {
            match (num, den) {
                (Some(n), Some(m)) if m > 0 => Some(n as f64 / m as f64),
                _ => None,
            }
        };

        let valid = dopt(self.phy_packets_valid, earlier.phy_packets_valid);
        let new = d(self.fragments_new, earlier.fragments_new);
        let dup = d(self.fragments_duplicate, earlier.fragments_duplicate);
        let useless_frags = d(
            self.fragments_for_verified_chunks,
            earlier.fragments_for_verified_chunks,
        );
        let sym_new = d(self.symbols_new, earlier.symbols_new);
        let sym_dup = d(
            sum(&[self.symbols_duplicate, self.prebuffer_duplicates]),
            sum(&[earlier.symbols_duplicate, earlier.prebuffer_duplicates]),
        );
        let sym_useless = d(
            sum(&[
                self.symbols_for_verified_chunks,
                self.symbols_after_complete,
            ]),
            sum(&[
                earlier.symbols_for_verified_chunks,
                earlier.symbols_after_complete,
            ]),
        );
        let useful = self.optical_bytes_since(earlier);
        let assembled = d(self.fragments_routed(), earlier.fragments_routed());
        let handed = d(
            sum(&[self.packets_accepted, self.packets_invalid]),
            sum(&[earlier.packets_accepted, earlier.packets_invalid]),
        );

        FunnelRates {
            seconds,
            brut_recu_correct_octet_s: per_s(valid, geom.codeword_bytes),
            corrige_octet_s: per_s(valid, geom.packet_bytes),
            nouveaux_octet_s: per_s(new, geom.fragment_payload_bytes),
            doublons_octet_s: per_s(dup, geom.fragment_payload_bytes),
            inutiles_octet_s: per_s(useless_frags, geom.fragment_payload_bytes),
            symboles_nouveaux_par_s: per_s(sym_new, 1),
            symboles_doublons_par_s: per_s(sym_dup, 1),
            symboles_inutiles_par_s: per_s(sym_useless, 1),
            utile_final_octet_s: per_s(useful, 1),

            rendement_verrouillage: ratio(
                dopt(self.phy_frames_locked, earlier.phy_frames_locked),
                dopt(self.phy_frames_demodulated, earlier.phy_frames_demodulated),
            ),
            rendement_rs: ratio(valid, dopt(self.phy_rs_attempts, earlier.phy_rs_attempts)),
            rendement_remise: ratio(handed, valid),
            rendement_nouveaute: ratio(new, assembled),
            rendement_symboles: ratio(
                sym_new,
                dopt(self.symbols_completed, earlier.symbols_completed),
            ),
            rendement_decodage: ratio(
                d(self.decode_successes, earlier.decode_successes),
                d(self.decode_attempts, earlier.decode_attempts),
            ),
            rendement_utile: ratio(
                useful,
                new.and_then(|n| n.checked_mul(geom.fragment_payload_bytes)),
            ),
            rendement_global: ratio(
                useful,
                valid.and_then(|n| n.checked_mul(geom.codeword_bytes)),
            ),
        }
    }

    /// Fragments V1 aiguillés vers l'assemblage ou écartés pour chunk déjà vérifié :
    /// `fragments_new + fragments_duplicate + fragment_conflicts + fragments_for_verified_chunks`.
    pub fn fragments_routed(&self) -> u64 {
        sum(&[
            self.fragments_new,
            self.fragments_duplicate,
            self.fragment_conflicts,
            self.fragments_for_verified_chunks,
        ])
    }

    /// Octets prouvés à partir de l'optique entre `earlier` et `self` (docs/TRACE_FUNNEL.md
    /// §4, `utile_final_octet_s`), ou `None` si le changement de session ou une reprise rend
    /// la différence ambiguë.
    fn optical_bytes_since(&self, earlier: &Funnel) -> Option<u64> {
        if self.sessions_resumed != earlier.sessions_resumed
            || self.sessions_created < earlier.sessions_created
        {
            return None;
        }
        if self.sessions_created != earlier.sessions_created {
            // Seule une création peut avoir changé la session active : la session courante est
            // née dans l'intervalle, tous ses octets vérifiés y ont été prouvés.
            return (self.commit_entries_replayed == earlier.commit_entries_replayed)
                .then_some(self.bytes_verified);
        }
        match (self.bytes_verified_optical, earlier.bytes_verified_optical) {
            (Some(a), Some(b)) => a.checked_sub(b),
            _ if self.commit_entries_replayed == earlier.commit_entries_replayed
                && self.chunks_revoked == earlier.chunks_revoked =>
            {
                self.bytes_verified.checked_sub(earlier.bytes_verified)
            }
            _ => None,
        }
    }
}

/// Somme saturée (un relevé relu d'un fichier peut porter des valeurs arbitraires).
fn sum(v: &[u64]) -> u64 {
    v.iter().fold(0u64, |a, &b| a.saturating_add(b))
}

/// Tailles qui convertissent les compteurs en octets, propres à un profil (P0 : [`v1_p0`]).
///
/// [`v1_p0`]: FunnelGeometry::v1_p0
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FunnelGeometry {
    /// Octets d'un mot de code affiché (message + parité RS).
    pub codeword_bytes: u64,
    /// Octets d'un paquet sorti de RS + CRC (en-tête, charge utile, CRC).
    pub packet_bytes: u64,
    /// Charge utile d'un fragment.
    pub fragment_payload_bytes: u64,
    /// Fragments par symbole.
    pub fragments_per_symbol: u64,
    /// Taille d'un symbole RaptorQ.
    pub symbol_bytes: u64,
}

impl FunnelGeometry {
    /// Profil P0 : paquet V1, RS(96,60), fragments de 32 octets, symboles de 256 octets.
    pub fn v1_p0() -> FunnelGeometry {
        FunnelGeometry {
            codeword_bytes: PacketV1::WIRE_LEN as u64,
            packet_bytes: PacketV1::MESSAGE_LEN as u64,
            fragment_payload_bytes: PacketV1::PAYLOAD_LEN as u64,
            fragments_per_symbol: u64::from(PacketV1::FRAGMENTS),
            symbol_bytes: u64::from(ManifestV1::SYMBOL_SIZE),
        }
    }
}

/// Débits (octets/s ou symboles/s) et rendements entre deux relevés (docs/TRACE_FUNNEL.md §4).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FunnelRates {
    /// Durée de l'intervalle (s).
    pub seconds: f64,
    pub brut_recu_correct_octet_s: Option<f64>,
    pub corrige_octet_s: Option<f64>,
    pub nouveaux_octet_s: Option<f64>,
    pub doublons_octet_s: Option<f64>,
    pub inutiles_octet_s: Option<f64>,
    pub symboles_nouveaux_par_s: Option<f64>,
    pub symboles_doublons_par_s: Option<f64>,
    pub symboles_inutiles_par_s: Option<f64>,
    pub utile_final_octet_s: Option<f64>,
    pub rendement_verrouillage: Option<f64>,
    pub rendement_rs: Option<f64>,
    pub rendement_remise: Option<f64>,
    pub rendement_nouveaute: Option<f64>,
    pub rendement_symboles: Option<f64>,
    pub rendement_decodage: Option<f64>,
    pub rendement_utile: Option<f64>,
    pub rendement_global: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p0_geometry_comes_from_vq_wire() {
        let g = FunnelGeometry::v1_p0();
        assert_eq!(
            (
                g.codeword_bytes,
                g.packet_bytes,
                g.fragment_payload_bytes,
                g.fragments_per_symbol,
                g.symbol_bytes
            ),
            (96, 60, 32, 8, 256)
        );
        assert_eq!(
            g.fragments_per_symbol * g.fragment_payload_bytes,
            g.symbol_bytes
        );
    }

    #[test]
    fn from_counters_maps_each_counter_once() {
        let c = Counters {
            packets_accepted: 1,
            packets_invalid: 2,
            fragments_new: 3,
            fragments_duplicate: 4,
            symbols_unique: 5,
            symbols_duplicate: 6,
            segment_records_recovered: 7,
            chunks_committed: 8,
            ..Counters::default()
        };
        let f = Funnel::from_counters(&c, 1000, 2);
        assert_eq!(f.funnel_version, FUNNEL_VERSION);
        assert_eq!((f.packets_accepted, f.packets_invalid), (1, 2));
        assert_eq!((f.fragments_new, f.fragments_duplicate), (3, 4));
        assert_eq!((f.symbols_new, f.symbols_duplicate), (5, 6));
        assert_eq!(f.store_records_recovered, 7);
        assert_eq!(f.chunks_committed, 8);
        assert_eq!((f.bytes_verified, f.chunks_verified), (1000, 2));
        assert_eq!(f.bytes_verified_optical, Some(1000));
        assert_eq!(f.bytes_verified_resumed, Some(0));
        assert_eq!(f.phy_packets_valid, None);
        assert_eq!(f.symbols_completed, None);
        assert_eq!(f.symbols_restored, None);
        assert_eq!((f.packets_manifest, f.packets_data), (None, None));
    }

    #[test]
    fn replay_makes_the_split_unknown_until_the_caller_gives_it() {
        let c = Counters {
            commit_entries_replayed: 3,
            ..Counters::default()
        };
        let mut f = Funnel::from_counters(&c, 900, 3);
        assert_eq!(f.bytes_verified_optical, None);
        assert_eq!(f.bytes_verified_resumed, None);
        f.set_verified_at_attach(600);
        assert_eq!(f.bytes_verified_resumed, Some(600));
        assert_eq!(f.bytes_verified_optical, Some(300));
        // Révocation : jamais plus de repris que de vérifiés.
        f.bytes_verified = 500;
        f.set_verified_at_attach(600);
        assert_eq!(
            (f.bytes_verified_resumed, f.bytes_verified_optical),
            (Some(500), Some(0))
        );
    }

    #[test]
    fn utile_final_is_none_across_a_resume() {
        let g = FunnelGeometry::v1_p0();
        let a = Funnel::from_counters(&Counters::default(), 0, 0);
        let mut b = a.clone();
        b.sessions_resumed = 1;
        b.commit_entries_replayed = 4;
        b.bytes_verified = 4 * 262_144;
        assert_eq!(b.rates_since(&a, 1.0, &g).utile_final_octet_s, None);
        // Session créée dans l'intervalle : tous ses octets y ont été prouvés.
        let mut c = a.clone();
        c.sessions_created = 1;
        c.bytes_verified = 1000;
        assert_eq!(c.rates_since(&a, 2.0, &g).utile_final_octet_s, Some(500.0));
    }
}
