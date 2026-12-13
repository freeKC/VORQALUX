//! Bilan d'émission au format `emission` du contrat (docs/TRACE_FUNNEL.md §6.2) et journal
//! par présentation (lignes `present`), écrits par `vorqalux-lab sim --tx-report / --tx-log` pour
//! l'émetteur SIMULÉ du même processus, et relus par `vorqalux-lab analyze-trace`.
//!
//! Le format est celui que l'émetteur réel `vorqalux` écrit (`send --report`, `--txlog`) ;
//! ce module n'en dépend pas : il suit le document. Lecture tolérante (`#[serde(default)]`) :
//! un champ absent prend sa valeur par défaut, un champ inconnu est ignoré. Les lignes
//! `present` écrites ici ont la forme de celles de `vorqalux` (`interval_ns` absent de la
//! première, `logical`, `underflow`, `state_index`, champs par type de chaque état, `work_ns`
//! à `null`) ; la ligne `start` n'en porte qu'un sous-ensemble.
//!
//! En simulation, l'horloge de présentation est celle de l'écran simulé (`vq-sim`) : la
//! présentation `n` commence à `n / refresh_hz` s après la présentation 0 ; l'émetteur simulé
//! présente à chaque rafraîchissement, sans pause ni retard (compteurs de retard à 0 par
//! construction). Les rafraîchissements « répétés » du modèle d'écran (`repeat_prob`) sont un
//! effet du canal que l'émetteur ne voit pas : ils ne sont pas comptés ici.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use vq_phy::profile::TILE_COUNT;
use vq_phy::Lane;
use vq_rx::FunnelGeometry;
use vq_sched::TickFrame;
use vq_wire::{PacketType, PacketV1};

use crate::common::{lane_name, CliError, IoCtx};

/// Version de l'objet `emission`.
pub const EMISSION_VERSION: u64 = 1;

/// Compteurs d'une voie (`lanes[]`) ; `totals` a les mêmes champs numériques.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmissionLane {
    pub lane: String,
    pub active: bool,
    pub states_displayed: u64,
    pub states_prolonged: u64,
    pub packets: u64,
    pub packets_manifest: u64,
    pub packets_data: u64,
    pub packets_idle: u64,
    pub fragments_source: u64,
    pub fragments_repair: u64,
    pub symbols_source: u64,
    pub symbols_repair: u64,
    pub codeword_bytes: u64,
    pub packet_bytes: u64,
    pub payload_bytes: u64,
}

/// Sommes des champs numériques de `lanes[]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmissionTotals {
    pub states_displayed: u64,
    pub states_prolonged: u64,
    pub packets: u64,
    pub packets_manifest: u64,
    pub packets_data: u64,
    pub packets_idle: u64,
    pub fragments_source: u64,
    pub fragments_repair: u64,
    pub symbols_source: u64,
    pub symbols_repair: u64,
    pub codeword_bytes: u64,
    pub packet_bytes: u64,
    pub payload_bytes: u64,
}

impl EmissionTotals {
    pub fn of(lanes: &[EmissionLane]) -> EmissionTotals {
        let mut t = EmissionTotals::default();
        for l in lanes {
            t.states_displayed = t.states_displayed.saturating_add(l.states_displayed);
            t.states_prolonged = t.states_prolonged.saturating_add(l.states_prolonged);
            t.packets = t.packets.saturating_add(l.packets);
            t.packets_manifest = t.packets_manifest.saturating_add(l.packets_manifest);
            t.packets_data = t.packets_data.saturating_add(l.packets_data);
            t.packets_idle = t.packets_idle.saturating_add(l.packets_idle);
            t.fragments_source = t.fragments_source.saturating_add(l.fragments_source);
            t.fragments_repair = t.fragments_repair.saturating_add(l.fragments_repair);
            t.symbols_source = t.symbols_source.saturating_add(l.symbols_source);
            t.symbols_repair = t.symbols_repair.saturating_add(l.symbols_repair);
            t.codeword_bytes = t.codeword_bytes.saturating_add(l.codeword_bytes);
            t.packet_bytes = t.packet_bytes.saturating_add(l.packet_bytes);
            t.payload_bytes = t.payload_bytes.saturating_add(l.payload_bytes);
        }
        t
    }
}

/// Objet `emission` (docs/TRACE_FUNNEL.md §6.2).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Emission {
    pub emission_version: u64,
    pub run_id: String,
    pub profile: String,
    pub schedule: String,
    /// Hexadécimal.
    pub manifest_id: String,
    pub geometry: Option<FunnelGeometry>,
    pub tiles_per_state: u64,
    /// Horloge murale ; `null` en simulation (un temps simulé n'a pas d'heure UTC).
    pub utc_start: Option<String>,
    pub utc_end: Option<String>,
    pub first_present_ns: Option<u64>,
    pub last_present_ns: Option<u64>,
    pub duration_s: f64,
    pub paused_s: f64,
    pub presentations: u64,
    pub presentations_paused: u64,
    pub missed_refreshes: u64,
    pub late_presentations: u64,
    pub pipeline_underflows: u64,
    pub journal_dropped: u64,
    pub lanes: Vec<EmissionLane>,
    pub totals: EmissionTotals,
    /// Ajout de vorqalux (`--txlog-max-mb`) : lignes `present` non écrites, taille maximale
    /// du journal atteinte (0 pour `vorqalux-lab sim`, dont le journal n'est pas borné).
    pub journal_truncated: u64,
    // --- Extensions hors contrat v1 (simulation) ---
    /// Nature des compteurs (`simulation` pour `vorqalux-lab sim`) ; absent chez l'émetteur réel.
    pub source: Option<String>,
    /// Simulation seulement : instant de la présentation 0 sur l'horloge `sim_time_ns` du
    /// récepteur du même processus (s). Recalage exact, sans incertitude d'horloge.
    pub rx_clock_offset_s: Option<f64>,
}

/// Bilan d'émission écrit par `--tx-report` : un objet `emission` (même place que dans le
/// bilan `send --report` de l'émetteur réel).
#[derive(Debug, Clone, Serialize)]
pub struct EmissionReport {
    pub source: String,
    pub emission: Emission,
}

/// Une entrée de `states[]` d'une ligne `present` : un état neuf d'une voie, tel que
/// `vorqalux` l'écrit (`apps/desktop/src/txlog.rs`, `StateOut`). Les champs par type sont
/// facultatifs à la lecture (journaux antérieurs) ; `vorqalux-lab sim` les écrit tous.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PresentState {
    /// Voie (index 0..3 en mémoire, lettre dans le JSON) ; 255 si absente ou inconnue.
    #[serde(with = "lane_letter")]
    pub lane: u8,
    /// Position, dans le flux de la voie, du premier paquet de l'état.
    pub slot_first: u64,
    /// Paquets de l'état (P0 : 18).
    pub packets: u64,
    /// Partition de `packets` par type.
    pub manifest: Option<u64>,
    pub data: Option<u64>,
    pub idle: Option<u64>,
    /// Partition de `data` : fragments sources (ESI < K) et de réparation.
    pub source: Option<u64>,
    pub repair: Option<u64>,
    /// Symboles dont le dernier fragment est dans l'état (émissions, pas symboles distincts).
    pub symbols_source: Option<u64>,
    pub symbols_repair: Option<u64>,
    /// `[bloc, ESI, fragment]` du premier et du dernier paquet de données de l'état.
    pub first_data: Option<[u32; 3]>,
    pub last_data: Option<[u32; 3]>,
}

impl Default for PresentState {
    fn default() -> Self {
        PresentState {
            lane: 255,
            slot_first: 0,
            packets: 0,
            manifest: None,
            data: None,
            idle: None,
            source: None,
            repair: None,
            symbols_source: None,
            symbols_repair: None,
            first_data: None,
            last_data: None,
        }
    }
}

/// Voie sérialisée par sa lettre (B, H, V, D) ; index 0..3 en mémoire, 255 si inconnue.
mod lane_letter {
    use serde::{Deserialize, Deserializer, Serializer};

    const NAMES: [&str; 4] = ["B", "H", "V", "D"];

    pub fn serialize<S: Serializer>(v: &u8, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(NAMES.get(usize::from(*v)).copied().unwrap_or("?"))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
        let s = String::deserialize(d)?;
        Ok(NAMES.iter().position(|n| *n == s).map_or(255, |i| i as u8))
    }
}

/// Ligne `present` du journal par présentation, telle que `vorqalux` l'écrit
/// (`apps/desktop/src/txlog.rs`, `PresentOut`) et que `vorqalux-lab sim` la reproduit. Lecture
/// tolérante : champ absent = valeur par défaut, champ inconnu ignoré ; un type faux rend la
/// ligne invalide (comptée, ignorée).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PresentLine {
    pub event: String,
    pub run_id: String,
    /// Rang de la présentation réelle (0 = première), unique et croissant.
    pub presentation: u64,
    /// Compteur `n` de la présentation logique affichée (n'avance pas pendant une
    /// prolongation ou une pause).
    pub logical: Option<u64>,
    /// Horloge monotone de l'émetteur (QPC en ns ; simulation : horloge de l'écran simulé).
    pub t_ns: u64,
    /// Intervalle depuis la présentation précédente : ABSENT de la première ligne (ni `null`,
    /// ni 0 fabriqué).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interval_ns: Option<u64>,
    /// Rafraîchissements manqués estimés avant cette présentation.
    pub missed_refreshes: u64,
    pub paused: bool,
    /// Aucune présentation logique prête : état prolongé.
    pub underflow: bool,
    /// Voies à état neuf, ex. `"HVD"`.
    pub updated: String,
    /// Indice (0..) de l'état affiché par chaque voie (B, H, V, D), `null` si inactive.
    pub state_index: Vec<Option<u64>>,
    /// Une entrée par voie mise à jour.
    pub states: Vec<PresentState>,
    /// Acquisition → retour de `present` (ns) ; `null` hors écran.
    pub work_ns: Option<u64>,
}

/// Comptage de l'émetteur simulé, présentation par présentation : paquets affichés par voie
/// et par type (chaque mot de code affiché est relu par `PacketV1::from_wire`), journal
/// `present` facultatif.
pub struct EmissionTracker {
    run_id: String,
    profile: String,
    schedule: String,
    manifest_id: String,
    k: u32,
    refresh_hz: f64,
    active: [bool; 4],
    lanes: [EmissionLane; 4],
    presentations: u64,
    first: Option<u64>,
    last: Option<u64>,
    /// Mots affichés qui ne se relisent pas (impossible sans bug de l'émetteur).
    pub unreadable_words: u64,
    journal: Option<BufWriter<File>>,
    /// Ligne `present` réutilisée (pas d'allocation par présentation une fois dimensionnée).
    line: PresentLine,
}

impl EmissionTracker {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        run_id: String,
        schedule: String,
        manifest_id: String,
        k: u32,
        refresh_hz: f64,
        active: [bool; 4],
        journal: Option<&Path>,
    ) -> Result<EmissionTracker, CliError> {
        let journal = match journal {
            Some(p) => Some(BufWriter::new(
                File::create(p).ctx(format!("création du journal {}", p.display()))?,
            )),
            None => None,
        };
        let mut t = EmissionTracker {
            line: PresentLine {
                event: "present".into(),
                run_id: run_id.clone(),
                states: Vec::with_capacity(4),
                updated: String::with_capacity(4),
                state_index: Vec::with_capacity(4),
                ..PresentLine::default()
            },
            run_id,
            profile: "P0".into(),
            schedule,
            manifest_id,
            k,
            refresh_hz,
            active,
            lanes: std::array::from_fn(|i| EmissionLane {
                lane: Lane::from_index(i).map(lane_name).unwrap_or("?").into(),
                active: active[i],
                ..EmissionLane::default()
            }),
            presentations: 0,
            first: None,
            last: None,
            unreadable_words: 0,
            journal,
        };
        if t.journal.is_some() {
            // Sous-ensemble des champs de la ligne `start` de vorqalux ; pas d'heure UTC en
            // simulation (`utc_ref` à null, comme `vorqalux simulate`).
            let start = serde_json::json!({
                "event": "start",
                "run_id": t.run_id,
                "emission_version": EMISSION_VERSION,
                "nature": "simulation (émetteur simulé de vorqalux-lab sim)",
                "source": "simulation",
                "profile": t.profile,
                "schedule": t.schedule,
                "manifest_id": t.manifest_id,
                "utc_ref": null,
                "t_ns_ref": 0,
                "clock": "horloge de l'écran simulé, origine = présentation 0",
                "nominal_hz": t.refresh_hz,
                "period_ns": 1e9 / t.refresh_hz,
                "tiles_per_state": TILE_COUNT,
                "geometry": FunnelGeometry::v1_p0(),
                "k": t.k,
            });
            t.write_json(&start)?;
        }
        Ok(t)
    }

    fn t_ns(&self, n: u64) -> u64 {
        (n as f64 * 1e9 / self.refresh_hz).round() as u64
    }

    fn write_json<T: Serialize>(&mut self, v: &T) -> Result<(), CliError> {
        if let Some(out) = self.journal.as_mut() {
            serde_json::to_writer(&mut *out, v)?;
            out.write_all(b"\n").ctx("écriture du journal d'émission")?;
        }
        Ok(())
    }

    /// Comptabilise la présentation `tick` (appelée une fois par présentation, dans l'ordre).
    pub fn on_present(&mut self, tick: &TickFrame) -> Result<(), CliError> {
        let n = tick.presentation;
        // Absent de la première présentation (aucune précédente), comme chez `vorqalux`.
        let interval_ns = self.last.map(|l| self.t_ns(n) - self.t_ns(l));
        self.first.get_or_insert(n);
        self.last = Some(n);
        let rank = self.presentations;
        self.presentations += 1;
        self.line.states.clear();
        self.line.updated.clear();
        for (i, &updated) in tick.updated.iter().enumerate() {
            if !updated {
                continue;
            }
            let Some(lane) = Lane::from_index(i) else {
                continue;
            };
            let st = &mut self.lanes[i];
            st.states_displayed = tick.counters.lane_updates[i];
            st.states_prolonged = tick.counters.prolonged[i];
            // Résumé de l'état (mêmes champs que `StateOut` de vorqalux).
            let mut s = PresentState {
                lane: i as u8,
                slot_first: tick.counters.slots[i].saturating_sub(TILE_COUNT as u64),
                packets: 0,
                manifest: Some(0),
                data: Some(0),
                idle: Some(0),
                source: Some(0),
                repair: Some(0),
                symbols_source: Some(0),
                symbols_repair: Some(0),
                first_data: None,
                last_data: None,
            };
            let inc = |v: &mut Option<u64>| *v = Some(v.unwrap_or(0) + 1);
            for tile in 0..TILE_COUNT {
                let Some(word) = tick.state.word(tile, lane) else {
                    continue;
                };
                st.packets += 1;
                s.packets += 1;
                let Ok((p, _)) = PacketV1::from_wire(word, &[]) else {
                    self.unreadable_words += 1;
                    continue;
                };
                match p.ptype {
                    PacketType::Manifest => {
                        st.packets_manifest += 1;
                        inc(&mut s.manifest);
                    }
                    PacketType::Idle => {
                        st.packets_idle += 1;
                        inc(&mut s.idle);
                    }
                    PacketType::Data => {
                        st.packets_data += 1;
                        inc(&mut s.data);
                        let id = [p.block, p.esi, u32::from(p.frag)];
                        s.first_data.get_or_insert(id);
                        s.last_data = Some(id);
                        let source = p.esi < self.k;
                        if source {
                            st.fragments_source += 1;
                            inc(&mut s.source);
                        } else {
                            st.fragments_repair += 1;
                            inc(&mut s.repair);
                        }
                        if p.frag == PacketV1::FRAGMENTS - 1 {
                            if source {
                                st.symbols_source += 1;
                                inc(&mut s.symbols_source);
                            } else {
                                st.symbols_repair += 1;
                                inc(&mut s.symbols_repair);
                            }
                        }
                    }
                }
            }
            self.line.updated.push_str(lane_name(lane));
            self.line.states.push(s);
        }
        if self.journal.is_some() {
            self.line.presentation = rank;
            self.line.logical = Some(n);
            self.line.t_ns = self.t_ns(n);
            self.line.interval_ns = interval_ns;
            self.line.missed_refreshes = 0;
            self.line.paused = false;
            self.line.underflow = false;
            self.line.state_index.clear();
            for i in 0..4 {
                self.line.state_index.push(if self.active[i] {
                    tick.counters.lane_updates[i].checked_sub(1)
                } else {
                    None
                });
            }
            self.line.work_ns = None;
            let line = std::mem::take(&mut self.line);
            let r = self.write_json(&line);
            self.line = line;
            r?;
        }
        Ok(())
    }

    /// Objet `emission` final ; `rx_clock_offset_s` : instant de la présentation 0 sur
    /// l'horloge simulée du récepteur.
    pub fn finish(&mut self, rx_clock_offset_s: Option<f64>) -> Result<Emission, CliError> {
        let geom = FunnelGeometry::v1_p0();
        let mut lanes: Vec<EmissionLane> = Vec::with_capacity(4);
        for (i, l) in self.lanes.iter().enumerate() {
            let mut l = l.clone();
            l.active = self.active[i];
            l.codeword_bytes = l.packets * geom.codeword_bytes;
            l.packet_bytes = l.packets * geom.packet_bytes;
            l.payload_bytes = (l.packets_manifest + l.packets_data) * geom.fragment_payload_bytes;
            lanes.push(l);
        }
        let first_ns = self.first.map(|n| self.t_ns(n));
        let last_ns = self.last.map(|n| self.t_ns(n));
        let e = Emission {
            emission_version: EMISSION_VERSION,
            run_id: self.run_id.clone(),
            profile: self.profile.clone(),
            schedule: self.schedule.clone(),
            manifest_id: self.manifest_id.clone(),
            geometry: Some(geom),
            tiles_per_state: TILE_COUNT as u64,
            utc_start: None,
            utc_end: None,
            first_present_ns: first_ns,
            last_present_ns: last_ns,
            duration_s: match (first_ns, last_ns) {
                (Some(a), Some(b)) => (b - a) as f64 / 1e9,
                _ => 0.0,
            },
            paused_s: 0.0,
            presentations: self.presentations,
            presentations_paused: 0,
            missed_refreshes: 0,
            late_presentations: 0,
            pipeline_underflows: 0,
            journal_dropped: 0,
            journal_truncated: 0,
            totals: EmissionTotals::of(&lanes),
            lanes,
            source: Some("simulation".into()),
            rx_clock_offset_s,
        };
        if self.journal.is_some() {
            let end = serde_json::json!({
                "event": "end",
                "run_id": self.run_id,
                "emission": e,
            });
            self.write_json(&end)?;
            if let Some(out) = self.journal.as_mut() {
                out.flush().ctx("écriture du journal d'émission")?;
            }
        }
        Ok(e)
    }
}

/// Écrit le bilan `--tx-report`.
pub fn write_report(path: &Path, emission: &Emission) -> Result<(), CliError> {
    let r = EmissionReport {
        source: "simulation (émetteur simulé de vorqalux-lab sim, aucune mesure matérielle)".into(),
        emission: emission.clone(),
    };
    let s = serde_json::to_string_pretty(&r)?;
    std::fs::write(path, s).ctx(format!("écriture de {}", path.display()))
}
