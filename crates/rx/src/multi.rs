//! Réception multi-sources (étapes MS1 et MS3 de `docs/DIRECTIVE_2026-12-09_rx_multicapteur.md`) :
//! 1 à N sources optiques (caméras d'un même appareil, webcams, vidéos enregistrées, sources
//! synthétiques) contribuent à UNE session locale de reconstruction.
//!
//! **EXPÉRIMENTAL ET INSTABLE** : contrat d'entrée et statistiques susceptibles de changer sans
//! préavis avant les premières validations physiques (§ 6 de la directive : « ne stabilise pas
//! prématurément une API publique »). Rien ici n'est normatif.
//!
//! # Premier niveau : union des blocs décodés
//!
//! Chaque source est démodulée INDÉPENDAMMENT par le moteur existant (un pipeline par source) ;
//! ses états décodés passent par [`MultiCollector::ingest_state`], qui les remet tels quels au
//! consommateur commun [`Ff1Ingest`] puis au [`Receiver`] persistant unique. Aucune fusion de
//! LLR, aucune synchronisation matérielle requise, aucune modification de l'émission, des
//! formats ni des identifiants. Les invariants du récepteur sont ceux d'une source unique :
//!
//! * identité de session et de contenu par l'étiquette du bandeau de CHAQUE état (un bloc n'est
//!   jamais rattaché à une autre session que celle de son état) ; deux émissions différentes ne
//!   se mélangent pas (symboles d'une autre étiquette : tampon borné avant manifeste, comptés
//!   `symbols_other_emission` quand une session est active) ;
//! * déduplication et fragments complémentaires par le magasin de `vq-rx` (clé chunk, ESI),
//!   arrivées désordonnées admises (un symbole n'a pas d'ordre) ;
//! * aucune perte quand une source disparaît ([`MultiCollector::end_source`] ne retire rien :
//!   tout ce qui a été remis est déjà dans le récepteur) ;
//! * reconstruction persistante unique, preuves Merkle, SHA-256 final : inchangés.
//!
//! Le collecteur AJOUTE seulement l'attribution par source et la détection des observations
//! contradictoires : une table bornée (FIFO de [`CollectorLimits::symbol_window`] symboles)
//! retient pour chaque symbole récent (étiquette, chunk, ESI) l'empreinte 64 bits de sa charge
//! (deux versions au plus) et l'ensemble des sources qui ont vu chaque version. Même symbole,
//! deux charges : UNE contradiction par symbole distinct, sans désigner de fautif (les deux
//! sources sont dites impliquées ; au plus [`CONTRADICTIONS_KEPT`] gardées pour l'affichage) ; le
//! symbole est remis au récepteur comme d'habitude (son arbitrage par preuve Merkle est seul
//! juge).
//!
//! # Statistiques (comparaison mono contre multi)
//!
//! Par source ([`SourceStats`]), chaque symbole remis tombe dans UNE colonne :
//!
//! * `symbols_new` (= `symbols_stored`) : écrit pour la première fois dans la session ACTIVE à son
//!   arrivée : contribution marginale certaine ;
//! * `symbols_buffered` : gardé dans le tampon avant manifeste alors qu'AUCUNE session n'est
//!   active (manifeste pas encore vu ou pas encore accepté) : contribution seulement potentielle
//!   (tampon borné, versé à la session à son acceptation sans être recompté, ou expiré) ; jamais
//!   compté nouveau ;
//! * `symbols_other_emission` : étiquette différente de celle de la session active : jamais
//!   nouveau, ni dans la table, ni dans les recouvrements ;
//! * sinon : doublon de soi ou d'une autre source (table), doublon non attribuable, chunk déjà
//!   prouvé, conflit signalé par `vq-rx`, autres.
//!
//! Croisées ([`FusionStats`]), pour UNE émission (`emission_tag` : celle de la session active,
//! sinon du manifeste en attente, sinon la plus vue) : états distincts, communs, vus par une seule
//! source ; matrices de recouvrement des états et des symboles ; les états des autres émissions
//! sont comptés à part (`states_other_emission`).
//!
//! Sémantique de CUMUL : ces compteurs comptent les premières vues dans les tables bornées ; un
//! état ou un symbole sorti de sa table (FIFO) puis revu est recompté comme neuf. Exact tant que
//! les revisites restent dans la fenêtre (`symbol_window.evicted` et `state_window.evicted`
//! disent si des sorties ont eu lieu) ; au-delà, diagonales majorées et recouvrements minorés.
//!
//! # Contrat d'entrée
//!
//! [`SourceId`] (identifiant LOCAL choisi par l'hôte), [`SourceInfo`] (description statique) et
//! [`ObservationMeta`] (métadonnées d'une image) : TOUT est facultatif, rien n'est propre à une
//! plateforme, à une API de caméra, au GPU ni à un nombre fixe de capteurs. Seul l'identifiant
//! sert au collecteur aujourd'hui ; les autres champs sont transportés et journalisés, sans
//! logique. Le collecteur suit au plus [`MAX_SOURCES`] sources distinctes (borne mémoire) ; les
//! états d'une source au-delà sont remis au récepteur sans attribution (`states_overflow`).

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};

use serde::{Deserialize, Serialize};
use vq_ff1::DecodedStateView;

use crate::ff1::{BlockOutcome, BlockRefusal, Ff1Ingest, IngestObserver, StateIngest, SymbolSeen};
use crate::{IngestOutcome, Receiver, SymbolOutcome};

/// Sources distinctes suivies au plus par un collecteur (masques de 64 bits).
pub const MAX_SOURCES: usize = 64;
/// Fenêtre par défaut de la table des symboles récents (≈ 16 s à 1 Mio/s de symboles distincts ;
/// ≈ 7 Mio pleine, estimation : table de hachage à 131 072 cases de 56 octets et file d'ordre de
/// 1 Mio ; 2¹⁸ entrées, plafond de la session rapide : ≈ 28 Mio).
pub const DEFAULT_SYMBOL_WINDOW: usize = 1 << 16;
/// Émissions (étiquettes) dont les statistiques croisées sont gardées.
const TAGS_KEPT: usize = 8;
/// Fenêtre par défaut de la table des états récents (≈ 3 min à 20 états/s).
pub const DEFAULT_STATE_WINDOW: usize = 4096;
/// Contradictions gardées pour l'affichage.
pub const CONTRADICTIONS_KEPT: usize = 32;

/// Plafonds des textes libres de [`SourceInfo`] (caractères).
const MAX_LABEL: usize = 64;
const MAX_SHORT_TEXT: usize = 32;
/// Coefficients de distorsion au plus.
const MAX_DISTORTION: usize = 16;

/// Identifiant LOCAL d'une source, choisi par l'hôte (rang de caméra, numéro de flux…) ; il
/// n'a aucun sens hors de ce récepteur et ne doit porter aucun identifiant matériel.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct SourceId(pub u32);

/// Zone de recadrage (pixels de l'image fournie).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CropZone {
    /// Abscisse du coin haut-gauche.
    pub x: u32,
    /// Ordonnée du coin haut-gauche.
    pub y: u32,
    /// Largeur.
    pub width: u32,
    /// Hauteur.
    pub height: u32,
}

/// Géométrie intrinsèque (pixels).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intrinsics {
    /// Focale horizontale.
    pub fx: f64,
    /// Focale verticale.
    pub fy: f64,
    /// Centre optique, abscisse.
    pub cx: f64,
    /// Centre optique, ordonnée.
    pub cy: f64,
    /// Cisaillement (0 le plus souvent).
    #[serde(default)]
    pub skew: f64,
}

/// Géométrie extrinsèque (pose de la source dans le repère de l'appareil, convention de l'hôte).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extrinsics {
    /// Rotation en quaternion (x, y, z, w).
    pub rotation: [f64; 4],
    /// Translation (mètres).
    pub translation: [f64; 3],
}

/// Description statique d'une source (JSON de l'hôte). Tous les champs sont facultatifs ; un
/// champ inconnu est refusé (une faute de frappe ne passe pas inaperçue). Transportée et
/// journalisée, sans logique aujourd'hui.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct SourceInfo {
    /// Nom court et libre (« grand-angle », « webcam 2 », 64 caractères au plus) ; jamais un
    /// identifiant matériel ni un numéro de série.
    pub label: Option<String>,
    /// Génération de la session de capture (incrémentée par l'hôte à chaque réouverture).
    pub generation: Option<u64>,
    /// Largeur des images (pixels).
    pub width: Option<u32>,
    /// Hauteur des images (pixels).
    pub height: Option<u32>,
    /// Format des images (texte libre, 32 caractères au plus : « Y8 », « NV12 »…).
    pub pixel_format: Option<String>,
    /// Orientation (rotation horaire pour un affichage droit : 0, 90, 180 ou 270 degrés).
    pub orientation_deg: Option<u16>,
    /// Zone de recadrage.
    pub crop: Option<CropZone>,
    /// Distance focale (mm).
    pub focal_length_mm: Option<f64>,
    /// Géométrie intrinsèque.
    pub intrinsics: Option<Intrinsics>,
    /// Géométrie extrinsèque.
    pub extrinsics: Option<Extrinsics>,
    /// Coefficients de distorsion (convention de l'hôte, 16 au plus).
    pub distortion: Option<Vec<f64>>,
    /// Base de temps des horodatages (texte libre, 32 caractères au plus : « monotone »,
    /// « temps réel », « inconnue »).
    pub timestamp_base: Option<String>,
    /// Type de synchronisation avec les autres sources (texte libre, 32 caractères au plus :
    /// « aucune », « approximative », « matérielle »).
    pub sync: Option<String>,
}

impl SourceInfo {
    /// Vérifie les bornes (textes, nombres finis, orientation).
    pub fn validate(&self) -> Result<(), String> {
        let text = |name: &str, v: &Option<String>, max: usize| match v {
            Some(s) if s.chars().count() > max => Err(format!("{name} : {max} caractères au plus")),
            Some(s) if s.chars().any(char::is_control) => {
                Err(format!("{name} : caractère de contrôle"))
            }
            _ => Ok(()),
        };
        text("label", &self.label, MAX_LABEL)?;
        text("pixel_format", &self.pixel_format, MAX_SHORT_TEXT)?;
        text("timestamp_base", &self.timestamp_base, MAX_SHORT_TEXT)?;
        text("sync", &self.sync, MAX_SHORT_TEXT)?;
        if self
            .orientation_deg
            .is_some_and(|o| o % 90 != 0 || o >= 360)
        {
            return Err("orientation_deg : 0, 90, 180 ou 270".into());
        }
        if self.width == Some(0) || self.height == Some(0) {
            return Err("width et height : strictement positifs".into());
        }
        let mut floats: Vec<f64> = Vec::new();
        floats.extend(self.focal_length_mm);
        if let Some(i) = &self.intrinsics {
            floats.extend([i.fx, i.fy, i.cx, i.cy, i.skew]);
        }
        if let Some(e) = &self.extrinsics {
            floats.extend(e.rotation);
            floats.extend(e.translation);
        }
        if let Some(d) = &self.distortion {
            if d.len() > MAX_DISTORTION {
                return Err(format!(
                    "distortion : {MAX_DISTORTION} coefficients au plus"
                ));
            }
            floats.extend(d);
        }
        if floats.iter().any(|f| !f.is_finite()) {
            return Err("nombre non fini dans la description de la source".into());
        }
        Ok(())
    }
}

/// Métadonnées d'une observation (une image d'une source). Toutes facultatives ; transportées et
/// journalisées (dernières valeurs par source), sans logique aujourd'hui.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ObservationMeta {
    /// Génération de la session de capture.
    pub generation: Option<u64>,
    /// Numéro de capture (rang de l'image dans la source).
    pub capture_number: Option<u64>,
    /// Horodatage matériel (ns, base de [`SourceInfo::timestamp_base`]).
    pub timestamp_ns: Option<i64>,
    /// Durée d'exposition (ns).
    pub exposure_ns: Option<i64>,
    /// Sensibilité ISO.
    pub iso: Option<u32>,
    /// Décalage de lecture du rolling shutter, première à dernière ligne (ns).
    pub rolling_shutter_skew_ns: Option<i64>,
    /// État de mise au point (code de l'hôte, sans interprétation).
    pub focus_state: Option<u8>,
    /// Indicateur de qualité de l'hôte (sans interprétation).
    pub quality: Option<f32>,
}

/// Plafonds mémoire du collecteur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CollectorLimits {
    /// Symboles récents suivis (attribution, recouvrement, contradictions).
    pub symbol_window: usize,
    /// États récents suivis (états communs, exclusifs).
    pub state_window: usize,
}

impl Default for CollectorLimits {
    fn default() -> CollectorLimits {
        CollectorLimits {
            symbol_window: DEFAULT_SYMBOL_WINDOW,
            state_window: DEFAULT_STATE_WINDOW,
        }
    }
}

/// Refus de blocs par cause (raisons de [`BlockRefusal`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct RefusalCounts {
    /// État en mode mire.
    pub mire: u64,
    /// Étiquette nulle.
    pub no_tag: u64,
    /// Code hors du jeu admis.
    pub code: u64,
    /// Longueur incohérente avec le code.
    pub length: u64,
    /// Type de bloc réservé.
    pub kind: u64,
    /// ESI hors bornes.
    pub esi: u64,
    /// Chunk hors fichier.
    pub chunk: u64,
}

/// Compteurs d'une source (exacts ; ceux qui passent par les tables bornées suivent la
/// sémantique de cumul du module).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct SourceStats {
    /// Identifiant local.
    pub source: SourceId,
    /// Déclarée par [`MultiCollector::declare`] (sinon apparue avec son premier état).
    pub declared: bool,
    /// Active : déclarée (ou apparue) et pas arrêtée depuis.
    pub active: bool,
    /// Arrêts signalés ([`MultiCollector::end_source`] d'une source active).
    pub ended: u64,
    /// Description statique (dernière déclarée).
    pub info: Option<SourceInfo>,
    /// États remis (toutes émissions).
    pub states: u64,
    /// Dont en mode mire.
    pub states_mire: u64,
    /// États déjà vus par cette source (même étiquette, même compteur, encore dans la table).
    pub states_repeated: u64,
    /// États distincts de l'émission `emission_tag` vus par cette source et par AUCUNE autre.
    pub states_exclusive: u64,
    /// États distincts de l'émission `emission_tag` vus aussi par au moins une autre source.
    pub states_shared: u64,
    /// États distincts d'autres émissions (autres étiquettes, mire comprise) vus par cette
    /// source.
    pub states_other_emission: u64,
    /// Symboles distincts de l'émission `emission_tag` vus par cette source et par AUCUNE
    /// autre (contenu identique ; sémantique de cumul) : exclusivité réelle de la source. Table
    /// bornée (`symbol_window`) : un symbole sorti de la table puis revu par une autre source y
    /// est recompté distinct, et exclusif des deux côtés (sans effet sur un essai court ; à
    /// considérer en endurance, voir `symbol_window.evicted`).
    pub symbols_exclusive: u64,
    /// Symboles distincts de l'émission vus aussi par au moins une autre source.
    pub symbols_shared: u64,
    /// Blocs décodés remis.
    pub blocks: u64,
    /// Remis à `vq-rx` (dont « manifeste seul »).
    pub blocks_accepted: u64,
    /// Bourrage.
    pub blocks_padding: u64,
    /// Refusés avant `vq-rx`.
    pub blocks_refused: u64,
    /// Refus par cause.
    pub refused: RefusalCounts,
    /// Manifestes remis à `vq-rx` (blocs qui en portent un).
    pub manifests: u64,
    /// Symboles remis à `vq-rx` (somme des colonnes ci-dessous, chaque symbole dans une seule).
    pub symbols: u64,
    /// Contribution marginale certaine : écrits pour la première fois dans la session active à
    /// leur arrivée (= `symbols_stored`).
    pub symbols_new: u64,
    /// Écrits dans la session active (même valeur que `symbols_new`).
    pub symbols_stored: u64,
    /// Gardés dans le tampon avant manifeste sans session active : apport seulement potentiel,
    /// jamais compté nouveau (versés à la session à son acceptation, ou expirés).
    pub symbols_buffered: u64,
    /// D'une autre étiquette que celle de la session active (jamais rattachés à elle).
    pub symbols_other_emission: u64,
    /// Non nouveaux, même contenu déjà vu par cette source (table), quelle que soit la raison du
    /// récepteur (doublon, chunk prouvé, fichier complet…).
    pub symbols_dup_self: u64,
    /// Non nouveaux, même contenu déjà vu par une autre source seulement (table).
    pub symbols_dup_other: u64,
    /// Doublons pour le récepteur, absents de la table (sortis de la fenêtre, ou reçus avant ce
    /// collecteur : reprise d'une session persistée).
    pub symbols_dup_unattributed: u64,
    /// Absents de la table, pour un chunk déjà prouvé (inutiles).
    pub symbols_for_verified: u64,
    /// Version différente d'un symbole déjà stocké, signalée par `vq-rx` (quarantaine).
    pub symbols_receiver_conflict: u64,
    /// Absents de la table, autres issues (fichier déjà complet, bloc plein, tampon plein,
    /// session suspendue, pause…).
    pub symbols_other: u64,
    /// Symboles contradictoires (même étiquette, chunk et ESI, deux charges) dont cette source a vu
    /// l'une des versions : implication, pas culpabilité.
    pub contradictions: u64,
}

/// Symbole contradictoire retenu pour l'affichage (aucune source n'est désignée fautive).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Contradiction {
    /// Étiquette (16 hex).
    pub tag: String,
    /// Chunk.
    pub chunk: u32,
    /// ESI.
    pub esi: u32,
    /// Source qui a vu la première version arrivée.
    pub source_a: SourceId,
    /// Source qui a vu l'autre version.
    pub source_b: SourceId,
}

/// Occupation d'une table bornée.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct WindowStats {
    /// Capacité.
    pub capacity: usize,
    /// Entrées.
    pub len: usize,
    /// Entrées sorties de la table (si non nul, des revisites ont pu être recomptées).
    pub evicted: u64,
}

/// Statistiques croisées du collecteur (sémantique de cumul : voir le module).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct FusionStats {
    /// Par source, dans l'ordre d'apparition (indices des matrices ci-dessous).
    pub sources: Vec<SourceStats>,
    /// Émission décrite (16 hex) : session active, sinon manifeste en attente, sinon la plus vue.
    pub emission_tag: Option<String>,
    /// États distincts de cette émission vus par au moins une source.
    pub states_distinct: u64,
    /// Dont vus par au moins deux sources.
    pub states_common: u64,
    /// Dont vus par une seule source.
    pub states_single: u64,
    /// Symboles distincts (contenu) de cette émission vus par au moins une source.
    pub symbols_distinct: u64,
    /// Dont vus par au moins deux sources.
    pub symbols_common: u64,
    /// États distincts des autres émissions (étiquettes gardées, mire comprise).
    pub states_other_emission: u64,
    /// `[i][j]` : états distincts de l'émission vus par les sources i et j (diagonale : vus par i).
    pub overlap_states: Vec<Vec<u64>>,
    /// `[i][j]` : symboles identiques (même charge) de l'émission vus par les sources i et j
    /// (diagonale : vus par i).
    pub overlap_symbols: Vec<Vec<u64>>,
    /// Symboles contradictoires distincts (toutes sources, une fois par symbole).
    pub contradictions: u64,
    /// Derniers symboles contradictoires (au plus 32).
    pub contradictions_recent: Vec<Contradiction>,
    /// États de sources au-delà de [`MAX_SOURCES`] (remis au récepteur sans attribution).
    pub states_overflow: u64,
    /// Table des symboles récents.
    pub symbol_window: WindowStats,
    /// Table des états récents.
    pub state_window: WindowStats,
}

/// Bilan de l'ingestion d'un état par le collecteur.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FusionIngest {
    /// Bilan de [`Ff1Ingest`].
    pub state: StateIngest,
    /// Premier exemplaire de cet état pour cette source.
    pub first_for_source: bool,
    /// État déjà vu par une autre source.
    pub seen_elsewhere: bool,
    /// Symboles contradictoires NOUVEAUX relevés dans cet état.
    pub contradictions: u32,
}

/// Table FIFO bornée (aucune croissance au-delà de la capacité).
struct Window<K, V> {
    map: HashMap<K, V>,
    order: VecDeque<K>,
    capacity: usize,
    evicted: u64,
}

impl<K: Copy + Eq + Hash, V> Window<K, V> {
    fn new(capacity: usize) -> Window<K, V> {
        Window {
            map: HashMap::new(),
            order: VecDeque::new(),
            capacity: capacity.max(1),
            evicted: 0,
        }
    }

    fn get_mut(&mut self, k: &K) -> Option<&mut V> {
        self.map.get_mut(k)
    }

    fn insert(&mut self, k: K, v: V) {
        if self.map.len() >= self.capacity {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
                self.evicted += 1;
            }
        }
        self.map.insert(k, v);
        self.order.push_back(k);
    }

    fn stats(&self) -> WindowStats {
        WindowStats {
            capacity: self.capacity,
            len: self.map.len(),
            evicted: self.evicted,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct SymKey {
    tag: [u8; 8],
    chunk: u32,
    esi: u32,
}

/// Un symbole récent : deux versions au plus (empreinte, sources qui l'ont vue).
struct SymEntry {
    versions: [(u64, u64); 2],
    n: u8,
    /// Sources impliquées dans la contradiction (si `n == 2`).
    involved: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct StateKey {
    tag: [u8; 8],
    counter: u32,
}

fn payload_hash(b: &[u8; 256]) -> u64 {
    let mut h = DefaultHasher::new();
    b.hash(&mut h);
    h.finish()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Matrice carrée symétrique qui grandit avec les sources.
#[derive(Default, Clone)]
struct Matrix(Vec<Vec<u64>>);

impl Matrix {
    /// Agrandit à n × n au moins (ne réduit jamais).
    fn grow(&mut self, n: usize) {
        let n = n.max(self.0.len());
        for row in &mut self.0 {
            row.resize(n, 0);
        }
        while self.0.len() < n {
            self.0.push(vec![0; n]);
        }
    }

    /// La source `s` rejoint l'ensemble `mask` (sans `s`) : +1 sur la diagonale de `s` et sur
    /// chaque paire (s, j).
    fn join(&mut self, s: usize, mask: u64) {
        let top = if mask == 0 {
            0
        } else {
            63 - mask.leading_zeros() as usize
        };
        self.grow(s.max(top) + 1);
        self.0[s][s] += 1;
        let mut m = mask;
        while m != 0 {
            let j = m.trailing_zeros() as usize;
            m &= m - 1;
            self.0[s][j] += 1;
            self.0[j][s] += 1;
        }
    }

    fn padded(&self, n: usize) -> Vec<Vec<u64>> {
        let mut m = self.clone();
        m.grow(n);
        m.0
    }
}

/// Statistiques croisées d'une émission (étiquette).
#[derive(Default, Clone)]
struct TagStats {
    tag: [u8; 8],
    distinct: u64,
    common: u64,
    /// Par source : états distincts vus, exclusifs, partagés.
    seen: Vec<u64>,
    exclusive: Vec<u64>,
    shared: Vec<u64>,
    states: Matrix,
    symbols: Matrix,
    /// Symboles (même contenu) : distincts, vus par au moins deux sources ; par source :
    /// exclusifs, partagés.
    sym_distinct: u64,
    sym_common: u64,
    sym_exclusive: Vec<u64>,
    sym_shared: Vec<u64>,
}

impl TagStats {
    /// La source `slot` voit un symbole (première version) déjà vu par `prior` (sans elle).
    fn symbol_joins(&mut self, slot: usize, prior: u64) {
        self.symbols.join(slot, prior);
        if prior == 0 {
            self.sym_distinct += 1;
            bump(&mut self.sym_exclusive, slot, 1);
            return;
        }
        if prior.count_ones() == 1 {
            let other = prior.trailing_zeros() as usize;
            bump(&mut self.sym_exclusive, other, -1);
            bump(&mut self.sym_shared, other, 1);
            self.sym_common += 1;
        }
        bump(&mut self.sym_shared, slot, 1);
    }
}

fn bump(v: &mut Vec<u64>, i: usize, d: i64) {
    if v.len() <= i {
        v.resize(i + 1, 0);
    }
    v[i] = v[i].saturating_add_signed(d);
}

fn at(v: &[u64], i: usize) -> u64 {
    v.get(i).copied().unwrap_or(0)
}

/// Émissions suivies (au plus [`TAGS_KEPT`] ; la plus ancienne hors `keep` sort d'abord).
#[derive(Default)]
struct Tags(Vec<TagStats>);

impl Tags {
    fn get(&mut self, tag: [u8; 8], keep: Option<[u8; 8]>) -> &mut TagStats {
        if let Some(i) = self.0.iter().position(|t| t.tag == tag) {
            return &mut self.0[i];
        }
        if self.0.len() >= TAGS_KEPT {
            let i = self.0.iter().position(|t| Some(t.tag) != keep).unwrap_or(0);
            self.0.remove(i);
        }
        self.0.push(TagStats {
            tag,
            ..TagStats::default()
        });
        self.0.last_mut().expect("émission ajoutée")
    }
}

/// Partie du collecteur vue par l'observateur pendant l'ingestion d'un état (le récepteur est
/// alors emprunté par [`Ff1Ingest`]).
struct Tables {
    slots: Vec<SourceStats>,
    symbols: Window<SymKey, SymEntry>,
    tags: Tags,
    contradictions: u64,
    recent: VecDeque<Contradiction>,
}

/// Observateur d'un état d'une source.
struct StateObserver<'a> {
    t: &'a mut Tables,
    slot: usize,
    active_tag: Option<[u8; 8]>,
    contradictions: u32,
}

impl StateObserver<'_> {
    /// Met à jour la table pour cet exemplaire ; rend les sources qui avaient déjà vu CETTE
    /// version (`None` : troisième version d'un symbole contradictoire).
    fn table(&mut self, seen: &SymbolSeen<'_>) -> Option<u64> {
        let slot = self.slot;
        let bit = 1u64 << slot;
        let key = SymKey {
            tag: seen.tag,
            chunk: seen.chunk,
            esi: seen.esi,
        };
        let h = payload_hash(seen.data);
        let t = &mut *self.t;
        let keep = self.active_tag;
        let Some(e) = t.symbols.get_mut(&key) else {
            t.symbols.insert(
                key,
                SymEntry {
                    versions: [(h, bit), (0, 0)],
                    n: 1,
                    involved: 0,
                },
            );
            t.tags.get(seen.tag, keep).symbol_joins(slot, 0);
            return Some(0);
        };
        let v = e.versions[..usize::from(e.n)]
            .iter()
            .position(|&(vh, _)| vh == h);
        let prior = match v {
            Some(i) => {
                let prior = e.versions[i].1;
                if prior & bit == 0 {
                    e.versions[i].1 |= bit;
                    if i == 0 {
                        t.tags.get(seen.tag, keep).symbol_joins(slot, prior);
                    }
                }
                Some(prior)
            }
            None if e.n == 1 => {
                // Deuxième version : UNE contradiction pour ce symbole ; sont impliquées les
                // sources de la première version et celle-ci.
                e.versions[1] = (h, bit);
                e.n = 2;
                t.contradictions += 1;
                self.contradictions += 1;
                let a = e.versions[0].1;
                t.recent.push_back(Contradiction {
                    tag: hex(&seen.tag),
                    chunk: seen.chunk,
                    esi: seen.esi,
                    source_a: t.slots[a.trailing_zeros() as usize].source,
                    source_b: t.slots[slot].source,
                });
                if t.recent.len() > CONTRADICTIONS_KEPT {
                    t.recent.pop_front();
                }
                Some(0)
            }
            None => None,
        };
        if e.n == 2 {
            let all = e.versions[0].1 | e.versions[1].1 | bit;
            let mut fresh = all & !e.involved;
            e.involved |= all;
            while fresh != 0 {
                let j = fresh.trailing_zeros() as usize;
                fresh &= fresh - 1;
                t.slots[j].contradictions += 1;
            }
        }
        prior
    }
}

impl IngestObserver for StateObserver<'_> {
    fn block(&mut self, outcome: &BlockOutcome) {
        let s = &mut self.t.slots[self.slot];
        s.blocks += 1;
        match outcome {
            BlockOutcome::Padding => s.blocks_padding += 1,
            BlockOutcome::Accepted { manifest, .. } => {
                s.blocks_accepted += 1;
                s.manifests += u64::from(manifest.is_some());
            }
            BlockOutcome::Refused(r) => {
                s.blocks_refused += 1;
                let c = &mut s.refused;
                match r {
                    BlockRefusal::Mire => c.mire += 1,
                    BlockRefusal::NoTag => c.no_tag += 1,
                    BlockRefusal::Code(_) => c.code += 1,
                    BlockRefusal::Length { .. } => c.length += 1,
                    BlockRefusal::Kind(_) => c.kind += 1,
                    BlockRefusal::Esi(_) => c.esi += 1,
                    BlockRefusal::Chunk(_) => c.chunk += 1,
                }
            }
        }
    }

    fn symbol(&mut self, seen: &SymbolSeen<'_>) {
        let slot = self.slot;
        let bit = 1u64 << slot;
        self.t.slots[slot].symbols += 1;
        if self.active_tag.is_some_and(|a| a != seen.tag) {
            // Autre émission que la session active : jamais nouveau, hors table.
            self.t.slots[slot].symbols_other_emission += 1;
            return;
        }
        let prior = self.table(seen);
        let s = &mut self.t.slots[slot];
        // Nouveau seulement s'il est écrit dans la session active ; sinon attribution par la
        // table d'abord, quelle que soit la raison du récepteur ; hors table, sa raison.
        match (seen.outcome, prior) {
            (IngestOutcome::Symbol(SymbolOutcome::Stored), _) => {
                s.symbols_stored += 1;
                s.symbols_new += 1;
            }
            (IngestOutcome::Symbol(SymbolOutcome::Buffered), _) => s.symbols_buffered += 1,
            (_, Some(m)) if m & bit != 0 => s.symbols_dup_self += 1,
            (_, Some(m)) if m != 0 => s.symbols_dup_other += 1,
            (
                IngestOutcome::Symbol(SymbolOutcome::Duplicate | SymbolOutcome::BufferDuplicate),
                _,
            ) => s.symbols_dup_unattributed += 1,
            (IngestOutcome::Symbol(SymbolOutcome::ForVerifiedChunk), _) => {
                s.symbols_for_verified += 1
            }
            (IngestOutcome::Symbol(SymbolOutcome::Conflict), _) => s.symbols_receiver_conflict += 1,
            _ => s.symbols_other += 1,
        }
    }
}

/// Collecteur commun de fragments : un [`Ff1Ingest`] (donc un [`Receiver`]) pour 1 à N sources.
pub struct MultiCollector {
    ingest: Ff1Ingest,
    limits: CollectorLimits,
    tables: Tables,
    states: Window<StateKey, u64>,
    states_overflow: u64,
}

impl std::fmt::Debug for MultiCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MultiCollector")
            .field("ingest", &self.ingest)
            .field("limits", &self.limits)
            .field("sources", &self.tables.slots.len())
            .finish_non_exhaustive()
    }
}

impl MultiCollector {
    /// Collecteur au-dessus de `ingest` (récepteur ouvert de préférence avec
    /// [`crate::ff1::ff1_limits`]).
    pub fn new(ingest: Ff1Ingest, limits: CollectorLimits) -> MultiCollector {
        MultiCollector {
            ingest,
            limits,
            tables: Tables {
                slots: Vec::new(),
                symbols: Window::new(limits.symbol_window),
                tags: Tags::default(),
                contradictions: 0,
                recent: VecDeque::new(),
            },
            states: Window::new(limits.state_window),
            states_overflow: 0,
        }
    }

    /// Consommateur commun (compteurs historiques, identiques à ceux d'une source unique).
    pub fn ingest(&self) -> &Ff1Ingest {
        &self.ingest
    }

    /// Consommateur commun (mutable).
    pub fn ingest_mut(&mut self) -> &mut Ff1Ingest {
        &mut self.ingest
    }

    /// Récepteur unique.
    pub fn receiver(&self) -> &Receiver {
        self.ingest.receiver()
    }

    /// Récepteur unique (confirmation, `poll`, finalisation…).
    pub fn receiver_mut(&mut self) -> &mut Receiver {
        self.ingest.receiver_mut()
    }

    /// Rend le consommateur.
    pub fn into_ingest(self) -> Ff1Ingest {
        self.ingest
    }

    /// Plafonds.
    pub fn limits(&self) -> CollectorLimits {
        self.limits
    }

    fn slot_of(&mut self, id: SourceId) -> Option<usize> {
        if let Some(i) = self.tables.slots.iter().position(|s| s.source == id) {
            return Some(i);
        }
        if self.tables.slots.len() >= MAX_SOURCES {
            return None;
        }
        self.tables.slots.push(SourceStats {
            source: id,
            active: true,
            ..SourceStats::default()
        });
        Some(self.tables.slots.len() - 1)
    }

    /// Déclare (ou redéclare) une source et sa description ; la rend active. Erreur : description
    /// hors bornes, ou plus de [`MAX_SOURCES`] sources.
    pub fn declare(&mut self, id: SourceId, info: Option<SourceInfo>) -> Result<(), String> {
        if let Some(i) = &info {
            i.validate()?;
        }
        let slot = self
            .slot_of(id)
            .ok_or_else(|| format!("au plus {MAX_SOURCES} sources par collecteur"))?;
        let s = &mut self.tables.slots[slot];
        s.declared = true;
        s.active = true;
        if info.is_some() {
            s.info = info;
        }
        Ok(())
    }

    /// Arrêt (disparition) d'une source : marquée inactive, RIEN n'est retiré (ses symboles sont
    /// déjà dans le récepteur). Rend vrai si la source était active (un arrêt compté) ; sans
    /// effet sur une source inconnue ou déjà arrêtée (ses états encore en route ne la
    /// réactivent pas : seule une déclaration le fait).
    pub fn end_source(&mut self, id: SourceId) -> bool {
        match self.tables.slots.iter_mut().find(|s| s.source == id) {
            Some(s) if s.active => {
                s.ended += 1;
                s.active = false;
                true
            }
            _ => false,
        }
    }

    /// Ingère un état décodé par la source `id` (enregistrée à son premier état si besoin), par
    /// exemple un `vq_fast::ff1::StateDecoded`. Mêmes décisions et mêmes compteurs de
    /// [`Ff1Ingest`] qu'avec une source unique.
    pub fn ingest_state<S: DecodedStateView + ?Sized>(
        &mut self,
        id: SourceId,
        st: &S,
    ) -> FusionIngest {
        let Some(slot) = self.slot_of(id) else {
            self.states_overflow += 1;
            return FusionIngest {
                state: self.ingest.ingest_state(st),
                ..FusionIngest::default()
            };
        };
        let bit = 1u64 << slot;
        let mut out = FusionIngest::default();
        {
            let s = &mut self.tables.slots[slot];
            s.states += 1;
            s.states_mire += u64::from(st.session().mire());
        }
        let active_tag = self.ingest.receiver().active_tag();
        let key = StateKey {
            tag: st.session().tag,
            counter: st.counter(),
        };
        let prior = match self.states.get_mut(&key) {
            Some(mask) if *mask & bit != 0 => {
                self.tables.slots[slot].states_repeated += 1;
                out.seen_elsewhere = *mask != bit;
                None
            }
            Some(mask) => {
                let prior = *mask;
                *mask |= bit;
                Some(prior)
            }
            None => {
                self.states.insert(key, bit);
                Some(0)
            }
        };
        if let Some(prior) = prior {
            out.first_for_source = true;
            out.seen_elsewhere = prior != 0;
            let t = self.tables.tags.get(key.tag, active_tag);
            bump(&mut t.seen, slot, 1);
            if prior == 0 {
                t.distinct += 1;
                bump(&mut t.exclusive, slot, 1);
            } else {
                if prior.count_ones() == 1 {
                    // L'état n'était vu que par une source : il devient commun.
                    let other = prior.trailing_zeros() as usize;
                    bump(&mut t.exclusive, other, -1);
                    bump(&mut t.shared, other, 1);
                    t.common += 1;
                }
                bump(&mut t.shared, slot, 1);
            }
            t.states.join(slot, prior);
        }
        let mut obs = StateObserver {
            t: &mut self.tables,
            slot,
            active_tag,
            contradictions: 0,
        };
        out.state = self.ingest.ingest_state_observed(st, &mut obs);
        out.contradictions = obs.contradictions;
        out
    }

    /// Émission décrite par les statistiques croisées.
    fn emission(&self) -> Option<[u8; 8]> {
        let rx = self.ingest.receiver();
        rx.active_tag()
            .or_else(|| rx.pending_manifest().map(|m| m.tag))
            .or_else(|| {
                self.tables
                    .tags
                    .0
                    .iter()
                    .filter(|t| t.tag != [0u8; 8])
                    .max_by_key(|t| t.distinct)
                    .map(|t| t.tag)
            })
    }

    /// Statistiques par source et croisées (copie).
    pub fn stats(&self) -> FusionStats {
        let n = self.tables.slots.len();
        let tag = self.emission();
        let empty = TagStats::default();
        let cur = tag
            .and_then(|g| self.tables.tags.0.iter().find(|t| t.tag == g))
            .unwrap_or(&empty);
        let others = || {
            self.tables
                .tags
                .0
                .iter()
                .filter(move |t| Some(t.tag) != tag)
        };
        let mut sources = self.tables.slots.clone();
        for (i, s) in sources.iter_mut().enumerate() {
            s.states_exclusive = at(&cur.exclusive, i);
            s.states_shared = at(&cur.shared, i);
            s.symbols_exclusive = at(&cur.sym_exclusive, i);
            s.symbols_shared = at(&cur.sym_shared, i);
            s.states_other_emission = others().map(|t| at(&t.seen, i)).sum();
        }
        FusionStats {
            sources,
            emission_tag: tag.map(|g| hex(&g)),
            states_distinct: cur.distinct,
            states_common: cur.common,
            states_single: cur.distinct - cur.common,
            symbols_distinct: cur.sym_distinct,
            symbols_common: cur.sym_common,
            states_other_emission: others().map(|t| t.distinct).sum(),
            overlap_states: cur.states.padded(n),
            overlap_symbols: cur.symbols.padded(n),
            contradictions: self.tables.contradictions,
            contradictions_recent: self.tables.recent.iter().cloned().collect(),
            states_overflow: self.states_overflow,
            symbol_window: self.tables.symbols.stats(),
            state_window: self.states.stats(),
        }
    }

    /// Sources suivies.
    pub fn source_count(&self) -> usize {
        self.tables.slots.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_is_bounded_and_fifo() {
        let mut w: Window<u32, u32> = Window::new(3);
        for k in 0..5 {
            w.insert(k, k);
        }
        let s = w.stats();
        assert_eq!((s.capacity, s.len, s.evicted), (3, 3, 2));
        assert!(w.get_mut(&0).is_none() && w.get_mut(&1).is_none());
        assert_eq!(w.get_mut(&4).copied(), Some(4));
    }

    #[test]
    fn matrix_join_counts_pairs_and_diagonal() {
        let mut m = Matrix::default();
        m.grow(3);
        m.join(0, 0);
        m.join(1, 0b001);
        m.join(2, 0b011);
        assert_eq!(m.0, vec![vec![1, 1, 1], vec![1, 1, 1], vec![1, 1, 1]]);
        // Une source d'indice bas qui rejoint plus tard ne réduit jamais la matrice.
        m.join(0, 0);
        assert_eq!(m.0.len(), 3);
        assert!(m.0.iter().all(|r| r.len() == 3));
        // Indice d'une autre source plus grand que celui qui rejoint : la matrice s'agrandit.
        let mut m = Matrix::default();
        m.join(0, 0b100);
        assert_eq!((m.0[0][2], m.0[2][0], m.0[0][0]), (1, 1, 1));
    }

    #[test]
    fn source_info_bounds_are_checked() {
        assert!(SourceInfo::default().validate().is_ok());
        let ok: SourceInfo = serde_json::from_str(
            r#"{"label":"grand-angle","width":960,"height":720,"orientation_deg":90,
                "crop":{"x":0,"y":0,"width":960,"height":720},"focal_length_mm":2.2,
                "intrinsics":{"fx":700.0,"fy":700.0,"cx":480.0,"cy":360.0},
                "extrinsics":{"rotation":[0.0,0.0,0.0,1.0],"translation":[0.01,0.0,0.0]},
                "distortion":[0.1,-0.02,0.0,0.0,0.0],"timestamp_base":"monotone",
                "sync":"approximative","generation":3,"pixel_format":"Y8"}"#,
        )
        .unwrap();
        assert!(ok.validate().is_ok());
        for bad in [
            r#"{"orientation_deg":45}"#,
            r#"{"width":0}"#,
            r#"{"distortion":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}"#,
        ] {
            let i: SourceInfo = serde_json::from_str(bad).unwrap();
            assert!(i.validate().is_err(), "{bad}");
        }
        let long = format!(r#"{{"label":"{}"}}"#, "x".repeat(65));
        let i: SourceInfo = serde_json::from_str(&long).unwrap();
        assert!(i.validate().is_err());
        assert!(serde_json::from_str::<SourceInfo>(r#"{"serial":"x"}"#).is_err());
    }
}
