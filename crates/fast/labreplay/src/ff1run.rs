//! `ff1-labreplay ff1-run` : DIAGNOSTIC RÉFÉRENCÉ d'une rafale FF1 du produit (REJEU hors ligne,
//! pas un transfert).
//!
//! Une trame produit ne porte pas de PRBS publique : ses cellules portent des symboles de
//! fontaine codés, brouillés et permutés. Mais l'émission est DÉTERMINISTE : avec le fichier émis
//! (même contenu, même nom), les réglages de l'émetteur et le compteur initial (ligne `start` du
//! journal `vorqalux-ff1-txlog-1`), [`crate::ff1ref`] régénère chaque état affiché, donc les bits
//! de chaque cellule de données. Avec ces bits connus, la rafale devient une mesure de labo :
//!
//! 1. front et récepteur du PRODUIT sur la capture (`vq_fast::ff1::Ff1Receiver`, réglages de
//!    `vorqalux-lab fast-decode` : front par défaut, assemblage par moyenne, a-hist64x2-w8, lots de
//!    16) ; chaque état décodé rend aussi le groupe d'observations remis à son décodeur
//!    (`Ff1Receiver::keep_observations`) : l'association image → état est CELLE DU PRODUIT
//!    (compteur lu dans le bandeau, ou identité prédite par le front quand le bandeau n'est pas
//!    lu, colonne `identifiee_par_precedente`) ; l'outil ne devine rien ;
//! 2. mesure du canal (bits affichés connus) : erreur dure par observation et par état (décision
//!    `y ≥ 0,5`, comme `states.csv` du mode `run`), pilotes, carte spatiale par zones,
//!    information mutuelle plug-in Miller-Madow du labo (`vq_lab_core::metrics::MiHistogram`,
//!    2 × 64 cases sur `[−0,5 ; 1,5]`, METRIQUES.md §5) et GMI des LLR (définition du labo,
//!    `eval::Gmi`, CODES.md §2.4) ;
//! 3. REJEU EN COSET de chaque code (FF1 0 à 6 et LDPC(16128, ·) du labo) : pour le code X,
//!    `B_X = ⌊D / n_X⌋` blocs aux positions `flux[j·n_X ..]` de la permutation FF1 (convention du
//!    produit pour un état de code X sur le même écran), les `D − B_X·n_X` cellules de queue de π
//!    traitées en bourrage connu (bits affichés) ; étalonnage figé a-hist64x2-w8 sur pilotes ET
//!    ce bourrage, fenêtre causale de 8 états, état écarté sous 75 % d'accord des références,
//!    remise à zéro à chaque époque du récepteur (comme `Ff1StateDecoder`) ; décodeur entier par
//!    lots de 16 (`entier_lot16` du mode `run`), avec deux cibles selon le code (`coset_stream`) :
//!    - code AFFICHÉ (depuis le 2026-12-07) : vers le MOT ÉMIS. Le mot de code émis est connu
//!      (`c = t ⊕ s`, `s` = suite de brouillage du bloc) : LLR ramenés par la seule suite `s`
//!      (exactement l'entrée du décodeur de `BlockCodec`, `−128` lu `−127`), bloc correct =
//!      décisions égales à `c`. Même décodeur, même règle d'égalité que le produit : issue et
//!      nombre d'itérations sont ceux du décodage LDPC de `BlockCodec`, bloc pour bloc (le CRC,
//!      qui ne peut que refuser un mot convergé, est contrôlé à part : `coset_und` contre
//!      `lost_crc` ; un bloc entièrement effacé, tous LLR nuls, est rendu non décodé à 0
//!      itération, comme par `BlockCodec`, qui le refuse avant décodage). C'est ce rejeu que mesurent `coset_corrects` (`types_rejeu.csv`), les
//!      colonnes du coset de `produit_rejeu.csv` et les itérations du code affiché dans
//!      `state_codes.csv` et `blocks.csv` ;
//!    - autres codes : LLR signés par les bits affichés, MOT NUL visé (les bits affichés ne sont
//!      pas un mot de ces codes), bloc correct = syndrome nul et toutes les décisions à 0.
//!      Le décodeur entier est symétrique sous cette translation SAUF sa décision `L ≤ 0 → 1` :
//!      une égalité `L = 0` sur un bit de code à 1, lue juste par le décodage réel, est lue
//!      fausse au mot nul, qui peut alors manquer l'arrêt du décodage réel et, si celui-ci
//!      s'arrêtait à la dernière itération permise, perdre le bloc (estimation légèrement
//!      pessimiste au seuil ; enquête G du 2026-12-07 : 14 blocs de `c2:2` sur GC-E3, 1 de `c2:3`
//!      sur GA-E3, 9 de `c2:2` sur GC-E2 sans égaliseur, tous « produit seulement ») ;
//!    - colonne AU MOT NUL du code affiché : pour l'étalonnage figé, le code affiché est AUSSI
//!      décodé au mot nul (méthode des codes non affichés), à côté, hors durée de décodage ;
//!      publié par type dans `verdict.json` → `types[]` (`coset_mot_nul_corrects`,
//!      `coset_mot_nul_mots_faux`, `produit_seulement_mot_nul`, `coset_seulement_mot_nul`,
//!      `etats_ecart_mot_nul` ; `null` pour un type sans état évalué) et une ligne par type dans
//!      `summary.txt`. C'est la mesure, sur chaque prise réelle, du biais qui touche encore les
//!      codes non affichés ; elle n'entre PAS dans le code de retour ;
//!
//!    chaîne `BlockCodec` (CRC32C, brouillage) : RÉELLE pour le code affiché (graines vraies,
//!    charges comparées à celles de l'émetteur) ; en coset pour les autres codes FF1 avec
//!    `--chain-coset` (charge pseudo-aléatoire par bloc, comme `ff1::coset_chain` ; coût du
//!    décodage doublé, d'où l'option) ;
//! 4. comparaison au décodage réel : pour le code affiché, rejeu réel, rejeu coset (au mot émis)
//!    et produit doivent concorder bloc à bloc (`produit_rejeu.csv`) ; tout écart est compté et
//!    signalé, en deux sortes (`verdict.json` → `agreement`) : écart de CHAÎNE
//!    (`states_disagree_chain` : rejeu réel, étalonnage, charges ou décomptes différents du
//!    produit rejoué) et écart du SEUL rejeu en coset (`states_disagree_coset_only`) ; par type,
//!    `coset_only_blocks`, `product_only_blocks`, `states_disagree_coset_only`.
//!
//! Le 2026-12-07 : les pièces de la séance G du 2026-12-06 ont été produites par l'outil d'AVANT
//! ce correctif (commit gelé `ec2a81c` : rejeu en coset au mot nul pour tous les codes, pas de
//! colonne au mot nul, pas de code 7 ni 8) ; leur verdict ne change pas.
//!
//! Garde-fous : identité de l'émission (SHA-256 du fichier, manifeste, étiquette, chunks, blocs)
//! contrôlée contre le journal ; empreinte SHA-256 de chaque image régénérée contre le journal
//! (chemin hors écran) ou `--tx-states` ; composition de chaque état contre le journal ; un état
//! dont les DONNÉES s'écartent de la référence alors que ses PILOTES (connus par l'étiquette et
//! le compteur seuls) sont bien lus est « incohérent ». Référence incohérente (identité,
//! empreintes, au moins la moitié des états, ou une majorité d'états filmés hors de l'émission
//! journalisée, ou aucun état filmé de l'émission journalisée) : verdict `RÉFÉRENCE
//! INCOHÉRENTE`, code 3, et AUCUN tableau de rejeu n'est écrit (jamais de résultat
//! silencieusement faux). Quelques états seulement incohérents ou hors de l'émission (moins de
//! la moitié) : verdict `RÉFÉRENCE PARTIELLEMENT INCOHÉRENTE`, code 6 ; les tableaux sont écrits
//! SANS ces états (listés dans `summary.txt`, `verdict.json`, `produit_rejeu.csv` colonne
//! `statut`), qui ne nourrissent pas non plus les étalonnages des codes non affichés.
//!
//! Session à types mêlés (ADR 0012, révision FF1-H § 5, lot A5) : le code affiché n'est plus
//! unique. Le type de chaque état (cellule, code) est celui de l'état régénéré (`T[compteur mod
//! p]`, programme lu dans le journal ou donné par `--program`), recoupé avec le journal (champs
//! `cell` et `code`) et avec la géométrie sous laquelle le produit l'a décodé. Le rejeu se fait
//! PAR CELLULE : un état n'est rejoué qu'aux codes de SA cellule (π, grille et zones de sa
//! géométrie). L'étalonnage figé d'une cellule est COMMUN à ses codes, comme dans le produit
//! (révision FF1-H § 4.3) : il est nourri à chaque état par les pilotes et le bourrage du code
//! affiché de cet état, et ses LLR servent à toutes les pistes figées de la cellule ; les autres
//! étalonnages restent propres à chaque piste. Sorties : colonne `type` (`c<cellule>:<code>`)
//! ajoutée EN DERNIER à `states.csv`, `observations.csv`, `produit_rejeu.csv`, `state_obs.csv`,
//! `state_codes.csv`, `reference.csv`, `blocks.csv`, `gmi.csv` et `ff1_blocks.csv` (session mêlée
//! seulement : à un type, ces fichiers ne changent pas) ; `types_rejeu.csv` (un type par ligne :
//! états, blocs affichés, décodés par le produit, corrects au rejeu coset, GMI sur les états du
//! type) et `suite_blocs.csv`, suite des blocs état par état au format commun de `ff1-complete`
//! (`pose,etat,couche,blocs_emis,blocs_decodes`, couche = type ; `--pose N`, défaut 0), écrits
//! dans les deux cas.
//!
//! Option `--neighbor-eq` (décision D1 du registre de la séance G, 2026-12-06 : la clause (a) de
//! D-k2 se juge avec la GMI de la chaîne qui rend le verdict, `vorqalux-lab fast-decode
//! --neighbor-eq`). SANS l'option, la GMI de l'outil est calculée EN AMONT de l'égaliseur : les
//! observations gardées par le récepteur sont celles du front, l'état est leur moyenne, et les
//! LLR viennent des étalonnages de l'outil ; changer seulement la configuration du récepteur ne
//! changerait que les colonnes `produit_*`. AVEC l'option :
//! - le récepteur du produit est configuré exactement comme par `fast-decode --neighbor-eq`
//!   (`Ff1ReceiverConfig::neighbor_eq = Some(NeighborEqConfig::default())` : zones 8 × 5,
//!   fenêtre de 8 états, apprentissage à chaque état, application en `f64`) ;
//! - le rejeu applique le MÊME égaliseur (`vq_fast::ff1::NeighborEqualizer`, un par cellule,
//!   commun aux codes de la cellule comme le décodeur de cellule du produit) à l'état assemblé,
//!   AVANT tout étalonnage, avec les cellules connues du produit (pilotes et bourrage du type
//!   affiché, `Ff1Geometry::known_cells`) et les positions de sa grille ; fenêtre remise à zéro à
//!   chaque époque (décodeur neuf du produit ; remise à zéro en attente jusqu'au premier état de
//!   l'époque qui est rejoué, même si les premiers sont hors de l'émission ou d'un autre type,
//!   comme les étalonnages) ; un état que l'étalonnage figé écarte (accord des
//!   références sous 75 %) est retiré de la fenêtre de l'égaliseur, comme dans
//!   `Ff1StateDecoder`. Les LLR des étalonnages, donc la GMI par type et par code, le rejeu en
//!   coset, la chaîne `BlockCodec` et la comparaison au produit, portent sur les valeurs
//!   ÉGALISÉES, celles que voit le décodeur LDPC du produit. Les mesures de canal de l'état
//!   (`states.csv` `ber_dur`, `mi_etat_bits`, pilotes ; `state_obs.csv` ; zones) aussi ;
//!   restent sur les valeurs BRUTES : les mesures par observation (`observations.csv`,
//!   l'égaliseur ne voit que l'état assemblé) et le jugement de cohérence de la référence (garde
//!   de la référence, pas mesure du canal : les mêmes états sont évalués avec et sans l'option) ;
//! - la GMI SANS égaliseur est publiée à côté, pour information : colonne
//!   `gmi_sans_egaliseur_bits` de `types_rejeu.csv` (chaîne brute du code affiché, étalonnage
//!   figé propre, mêmes états : la valeur de `gmi_bits` d'un passage sans l'option) ;
//! - `gmi_bits` porte sur TOUTES les cellules de données observées, bourrage compris : or
//!   l'égaliseur et l'étalonnage sont ajustés au moindre carré sur ce bourrage, avec le vrai bit
//!   (biais positif, de + 8e-6 à + 6,3e-5 bit en SIMULATION, relecture du lot G0-bis) ; avec
//!   l'option, `gmi_cellules_codees_bits` (et son nombre de cellules, `cellules_codees_gmi`)
//!   porte sur les seules cellules CODÉES du code affiché (`perm[..blocs·n]`), celles que lit le
//!   décodeur LDPC : c'est la colonne qui juge la clause (a) de D-k2 (registre de la séance G,
//!   `admission_D_k2.a` ; `research/tools/ff1h_croise_bilan.py`) ;
//! - les colonnes `blocs_affiches` et `produit_pertes_pct` de `types_rejeu.csv` ne portent que
//!   sur les états ÉVALUÉS (un état affiché jamais observé, ou écarté par la référence, n'y est
//!   pas) : elles diffèrent de `types.csv` de `fast-decode` et ne servent JAMAIS aux clauses (b)
//!   et (c) de D-k2, jugées sur `types.csv` du verdict (`dec_eq/rapport`) ; `types_rejeu.csv`
//!   ne sert qu'à la GMI ;
//! - la GMI n'est recevable pour la clause (a) que si le rejeu EST la chaîne du verdict :
//!   `verdict.json` → `exit_code` 0 ou 6, `agreement.states_disagree` = 0 et, avec
//!   `--fast-decode <dec_eq/rapport>`, `fast_decode.neighbor_eq` = vrai et `identical` =
//!   `compared` > 0 (contrôlé par le bilan) ; au code 4, `types_rejeu.csv` est écrit quand même
//!   (règle du registre de la séance G, écrite avant les codes 7 et 8) ;
//! - chaque fichier dont le contenu dépend de la chaîne porte une colonne `egaliseur` (`oui`) EN
//!   DERNIER (après `type`) : `states.csv`, `produit_rejeu.csv`, `state_codes.csv`,
//!   `state_obs.csv`, `zones_etats.csv`, `zones.csv`, `blocks.csv`, `gmi.csv`, `ff1_blocks.csv`,
//!   `types_rejeu.csv` ; `verdict.json` porte `"egaliseur": "oui"` et l'objet `neighbor_eq`
//!   (réglages, zones laissées à l'identité, états retirés de la fenêtre) ; `summary.txt` le dit.
//!   `frames.csv`, `observations.csv`, `reference.csv` et `suite_blocs.csv` (format commun) ne
//!   changent pas de forme. SANS l'option, toutes les sorties sont identiques octet pour octet à
//!   celles d'avant l'option (aucune colonne ni champ `egaliseur`) : aucune version de l'outil n'a
//!   appliqué l'égaliseur sans écrire cette colonne, son absence se lit donc « non ».
//!
//! Là où l'égaliseur ne s'applique pas : l'option n'existe que pour `ff1-run` (les autres
//! sous-commandes la refusent ; `ff1-edge` renvoie à sa variante `isi-produit+produit`) ; les
//! étalonnages oracle restent refusés ; une zone dont la fenêtre compte moins de 200 cellules
//! connues garde l'identité (sans effet : petits écrans, début d'époque ; compté dans
//! `verdict.json` → `neighbor_eq.identity_zone_states`) ; un état incohérent avec la grille est
//! rendu tel quel par l'égaliseur (comme dans le produit).
//!
//! Option `--ruler-purity P` (RECHERCHE, REC-H-01) : pureté minimale des règles latérales d'une
//! rangée propre dans le front du récepteur du produit (`Ff1ReceiverConfig::front.purity`, comme
//! `fast-decode --ruler-purity`), nombre fini de 0.50 à 1.00 lu en `f32` (mêmes bornes que
//! `check_ruler_purity` du runtime de réception). Le seuil n'agit que sur ce front : il change
//! donc les rangées admises, les observations remises aux décodeurs et tout ce qui en dérive
//! (états, rejeu, GMI, comparaison au produit) ; l'outil n'a pas d'autre front dans `ff1-run`.
//! Sans l'option, ou avec la valeur par défaut du récepteur FF1 (`FF1_RULER_PURITY`, 0.70 depuis
//! la décision du 2026-12-12 ; 0.95 avant), le seuil n'est écrit nulle part ; une autre valeur
//! (0.95 compris) est écrite dans `summary.txt` et dans `verdict.json` (`ruler_purity`). Avec
//! `--fast-decode`, le seuil du rapport comparé
//! (`summary.json` → `ruler_purity`, absent au défaut) doit être le même : sinon le verdict le
//! dit, et la chaîne n'est pas attestée (codes 7 et 8 interdits, comme pour `--neighbor-eq`).
//!
//! ```text
//! ff1-labreplay ff1-run --capture <jeu vqlab-capture-1> --file <fichier émis>
//!     --txlog <journal de l'émetteur> --out <dossier>
//!     [--tx-states <states.jsonl de vorqalux --offscreen>] [--fast-decode <rapport/>]
//!     [--code N] [--hold 8|6] [--epsilon E] [--rho R] [--window W] [--module M] [--cell C]
//!     [--screen LxH] [--hz F] [--initial-counter N] [--single-pass] [--experimental-codes]
//!     [--frames a..b] [--codes tous|ff1|affiche|0,3,16128:2/3,…] [--calibs a-hist64x2-w8,…]
//!     [--chain-coset] [--zones 8x5] [--force-reference] [--program c2:3x10,c2:0x6] [--pose N]
//!     [--neighbor-eq] [--ruler-purity P]
//! Codes de retour : 0 référence cohérente, rejeu et produit concordants ; 3 RÉFÉRENCE
//! INCOHÉRENTE ; 4 écart de la CHAÎNE rejouée (rejeu réel, étalonnage, charges ou décomptes
//! différents du produit rejoué : à expliquer), ou écart du seul rejeu en coset alors que, avec
//! `--fast-decode`, le produit rejoué diffère du rapport comparé (chaîne non attestée) ; 5 aucun
//! état décodé par le produit ; 6 RÉFÉRENCE PARTIELLEMENT INCOHÉRENTE (tableaux écrits sans les
//! états en cause) ; 7 référence cohérente, rejeu réel, étalonnages, charges et décomptes
//! identiques au produit rejoué ET, avec `--fast-decode`, produit rejoué identique au rapport
//! comparé (`identical` = `compared` > 0 et, avec `--neighbor-eq`, rapport produit avec
//! `--neighbor-eq`), écart du SEUL rejeu en coset du code affiché ; 8 comme 7
//! avec une référence partiellement incohérente ; 1 erreur.
//! ```
//!
//! Depuis le 2026-12-07 (enquête G) : le rejeu en coset du code affiché vise le mot émis et
//! doit donc concorder avec la chaîne `BlockCodec` bloc pour bloc ; un code 7 ou 8 signale un
//! DÉFAUT DE L'OUTIL, pas du canal. Avant cette date, les cas 7 et 8 rendaient 4. Avec
//! `--fast-decode`, l'écart au rapport comparé est publié (`agreement.fast_decode_differ` =
//! `compared − identical`, 0 sans l'option) ; non nul, il interdit 7 et 8 (le code reste 4).
//! Interdisent aussi 7 et 8, et pour la même raison (rien n'atteste alors la chaîne) : un
//! rapport comparé sans aucun état en commun (`compared` = 0) et, avec `--neighbor-eq`, un
//! rapport comparé dont `summary.json` n'a pas `neighbor_eq` = vrai ; le verdict dit laquelle de
//! ces raisons s'applique. Sans écart en coset, le code 0 ou 6 est rendu comme avant et `identical` = `compared` reste
//! contrôlé par le bilan. `agreement.states_disagree` garde son sens d'origine (somme des deux
//! sortes d'écarts) ; `states_disagree_chain` et `states_disagree_coset_only` le décomposent.
//! L'écart du décodage au mot nul du code affiché (colonne au mot nul, point 3) n'entre dans
//! aucun de ces codes.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use rayon::prelude::*;
use vq_fast::calib::mixture;
use vq_fast::calib::pilots::{KnownCell, PilotCalibrator};
use vq_fast::ff1::decode::{decode_blocks, MIN_REFERENCE_AGREEMENT};
use vq_fast::ff1::{
    scramble_seed, BannerError, Ff1CodeSet, Ff1Receiver, Ff1ReceiverConfig, NeighborEqConfig,
    NeighborEqualizer, StateDecoded, FF1_RULER_PURITY,
};
use vq_fast::front::{FrameInput, StateObservation};
use vq_fast::{combine, AssembledState, Combine};
use vq_lab_core::metrics::MiHistogram;
use vq_softfec::prng::SplitMix;
use vq_softfec::{BlockCodec, DecodeError, LdpcCode, LLR_SCALE};

use crate::eval::{states_wilson95, Gmi};
use crate::ff1ref::{
    hex, read_journal, read_offscreen_index, Journal, RefState, Reference, TxOverrides, TxSettings,
};
use crate::{decode_int, BlockOut, Calib, Res};

/// Étalonnage figé du produit (lot L1).
pub const FROZEN_CALIB: &str = "a-hist64x2-w8";
/// Erreur dure au-delà de laquelle un état est suspect (avec des pilotes bien lus).
const INCOHERENT_BER: f64 = 0.30;
/// Écart minimal entre l'erreur des données et celle des pilotes pour juger un état incohérent.
const INCOHERENT_GAP: f64 = 0.20;
/// Cellules observées au moins pour juger un état.
const MIN_CELLS_JUDGED: u64 = 1000;
/// Arrêt anticipé : après ce nombre d'états évalués, si 90 % sont incohérents.
const EARLY_STOP_STATES: usize = 12;

struct Opts {
    capture: PathBuf,
    file: PathBuf,
    txlog: Option<PathBuf>,
    tx_states: Option<PathBuf>,
    fast_decode: Option<PathBuf>,
    out: PathBuf,
    over: TxOverrides,
    frames: (u64, u64),
    codes: String,
    calibs: Vec<String>,
    chain: bool,
    zones: (u32, u32),
    force: bool,
    /// Rang de la prise dans la séance (`suite_blocs.csv`).
    pose: u64,
    /// Égaliseur à voisinage du produit (`--neighbor-eq`, réglages de `fast-decode
    /// --neighbor-eq`) dans le récepteur ET dans le rejeu ; `None` : chaîne d'avant l'option.
    neighbor_eq: Option<NeighborEqConfig>,
    /// `--ruler-purity` (REC-H-01), seulement si la valeur diffère du défaut du récepteur FF1
    /// (`FF1_RULER_PURITY`, 0.70) : `None` sinon (seuil écrit nulle part).
    ruler_purity: Option<f32>,
}

/// Bornes de `--ruler-purity` (celles de `check_ruler_purity` du runtime de réception, que
/// l'outil ne lie pas).
const MIN_RULER_PURITY: f32 = 0.50;
const MAX_RULER_PURITY: f32 = 1.00;

/// Analyse `--ruler-purity` : nombre décimal lu directement en `f32`, fini, de 0.50 à 1.00 ;
/// `None` pour la valeur par défaut du récepteur FF1 (même représentation binaire).
fn parse_ruler_purity(s: &str) -> Res<Option<f32>> {
    let v: f32 = s
        .trim()
        .parse()
        .map_err(|_| format!("--ruler-purity « {s} » : nombre décimal de 0.50 à 1.00 attendu"))?;
    if !(v.is_finite() && (MIN_RULER_PURITY..=MAX_RULER_PURITY).contains(&v)) {
        return Err(format!(
            "--ruler-purity {v} : valeur finie de {MIN_RULER_PURITY:.2} à {MAX_RULER_PURITY:.2} attendue"
        ));
    }
    Ok((v.to_bits() != FF1_RULER_PURITY.to_bits()).then_some(v))
}

/// Valeur JSON d'un `f32` par son écriture décimale la plus courte.
fn json_f32(p: f32) -> f64 {
    p.to_string().parse().unwrap_or(f64::from(p))
}

fn parse_range(s: &str) -> Res<(u64, u64)> {
    let (a, b) = s
        .split_once("..")
        .ok_or(format!("--frames {s} : forme a..b attendue"))?;
    let p = |x: &str, d: u64| -> Res<u64> {
        if x.is_empty() {
            Ok(d)
        } else {
            x.parse().map_err(|e| format!("--frames {s} : {e}"))
        }
    };
    Ok((p(a, 0)?, p(b, u64::MAX)?))
}

fn parse_pair<T: std::str::FromStr>(s: &str, what: &str) -> Res<(T, T)> {
    let (a, b) = s
        .split_once(['x', 'X', '×'])
        .ok_or(format!("{what} {s} : forme AxB attendue"))?;
    match (a.parse(), b.parse()) {
        (Ok(a), Ok(b)) => Ok((a, b)),
        _ => Err(format!("{what} {s} : nombres attendus")),
    }
}

fn parse(a: &[String]) -> Res<Opts> {
    let mut o = Opts {
        capture: PathBuf::new(),
        file: PathBuf::new(),
        txlog: None,
        tx_states: None,
        fast_decode: None,
        out: PathBuf::new(),
        over: TxOverrides::default(),
        frames: (0, u64::MAX),
        codes: "tous".into(),
        calibs: vec![FROZEN_CALIB.into()],
        chain: false,
        zones: (8, 5),
        force: false,
        pose: 0,
        neighbor_eq: None,
        ruler_purity: None,
    };
    let mut i = 0;
    while i < a.len() {
        let flag = a[i].as_str();
        let v = || -> Res<String> {
            a.get(i + 1)
                .cloned()
                .ok_or(format!("valeur manquante après {flag}"))
        };
        let num = |x: String| -> Res<f64> { x.parse::<f64>().map_err(|e| format!("{flag} : {e}")) };
        let int = |x: String| -> Res<u64> { x.parse::<u64>().map_err(|e| format!("{flag} : {e}")) };
        let mut step = 2;
        match flag {
            "--capture" => o.capture = v()?.into(),
            "--file" => o.file = v()?.into(),
            "--txlog" => o.txlog = Some(v()?.into()),
            "--tx-states" => o.tx_states = Some(v()?.into()),
            "--fast-decode" => o.fast_decode = Some(v()?.into()),
            "--out" => o.out = v()?.into(),
            "--code" => o.over.code = Some(int(v()?)? as u8),
            "--hold" => o.over.hold = Some(int(v()?)? as u32),
            "--epsilon" => o.over.epsilon = Some(num(v()?)?),
            "--rho" => o.over.rho = Some(num(v()?)?),
            "--window" => o.over.window = Some(int(v()?)? as u32),
            "--module" => o.over.module = Some(int(v()?)? as u8),
            "--cell" => o.over.cell = Some(int(v()?)? as u8),
            "--screen" => o.over.screen = Some(parse_pair(&v()?, "--screen")?),
            "--hz" => o.over.refresh_hz = Some(num(v()?)?),
            "--initial-counter" => o.over.initial_counter = Some(int(v()?)? as u32),
            "--program" => o.over.program = Some(v()?),
            "--pose" => o.pose = int(v()?)?,
            "--single-pass" => {
                o.over.single_pass = true;
                step = 1;
            }
            "--experimental-codes" => {
                o.over.experimental_codes = true;
                step = 1;
            }
            "--frames" => o.frames = parse_range(&v()?)?,
            "--codes" => o.codes = v()?,
            "--calibs" => {
                o.calibs = v()?
                    .split(',')
                    .filter(|x| !x.is_empty())
                    .map(str::to_string)
                    .collect()
            }
            "--chain-coset" => {
                o.chain = true;
                step = 1;
            }
            "--zones" => o.zones = parse_pair(&v()?, "--zones")?,
            "--force-reference" => {
                o.force = true;
                step = 1;
            }
            "--neighbor-eq" => {
                // Réglages de `vorqalux-lab fast-decode --neighbor-eq` (`neighbor_eq_config`).
                o.neighbor_eq = Some(NeighborEqConfig::default());
                step = 1;
            }
            "--ruler-purity" => o.ruler_purity = parse_ruler_purity(&v()?)?,
            x => return Err(format!("option inconnue {x}")),
        }
        i += step;
    }
    if o.capture.as_os_str().is_empty()
        || o.file.as_os_str().is_empty()
        || o.out.as_os_str().is_empty()
    {
        return Err("--capture, --file et --out exigés (et --txlog, ou --initial-counter et les options de l'émetteur)".into());
    }
    if !(1..=64).contains(&o.zones.0) || !(1..=64).contains(&o.zones.1) {
        return Err("--zones : 1 à 64 par axe".into());
    }
    // L'étalonnage figé est toujours évalué (comparaison au produit), en premier.
    o.calibs.retain(|c| c != FROZEN_CALIB);
    o.calibs.insert(0, FROZEN_CALIB.into());
    let known = crate::calibs();
    for c in &o.calibs {
        match known.iter().find(|k| k.0 == c) {
            Some((_, Calib::Oracle(_), _)) => {
                return Err(format!(
                    "étalonnage {c} : les étalonnages oracle exigent tous les états d'avance, non pris en charge par ff1-run"
                ))
            }
            Some(_) => {}
            None => return Err(format!("étalonnage inconnu {c}")),
        }
    }
    Ok(o)
}

/// Code évalué.
struct CodeSpec {
    name: String,
    ff1_id: Option<u8>,
    n: usize,
    k: usize,
    /// Blocs par état `⌊D / n⌋`.
    blocks: usize,
    code: LdpcCode,
    codec: Option<BlockCodec>,
}

fn build_codes(sel: &str, displayed: &[u8], d: usize) -> Res<Vec<CodeSpec>> {
    let set = Ff1CodeSet::WithExperimental;
    let mut out = Vec::new();
    for &(n, a, b, _) in crate::CODES.iter() {
        let ff1_id = set
            .entries()
            .find(|e| (e.1, e.2, e.3) == (n, a, b))
            .map(|e| e.0);
        let token_ok = |t: &str| -> bool {
            match ff1_id {
                Some(id) if t == id.to_string() => true,
                _ => t == format!("{n}:{a}/{b}"),
            }
        };
        let keep = ff1_id.is_some_and(|id| displayed.contains(&id))
            || match sel {
                "tous" | "all" => true,
                "ff1" => ff1_id.is_some(),
                "affiche" => false,
                l => l.split(',').any(token_ok),
            };
        if !keep || d < n {
            continue;
        }
        let code = LdpcCode::standard(n, a, b).map_err(|e| e.to_string())?;
        let codec = ff1_id.and_then(|_| BlockCodec::new(code.clone()));
        out.push(CodeSpec {
            name: format!("LDPC({},{})", n, code.k()),
            ff1_id,
            n,
            k: code.k(),
            blocks: d / n,
            code,
            codec,
        });
    }
    for &id in displayed {
        if !out.iter().any(|c| c.ff1_id == Some(id)) {
            return Err(format!("code affiché {id} absent de la table"));
        }
    }
    Ok(out)
}

/// Issue d'un bloc de la chaîne `BlockCodec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChainOut {
    Ok,
    Wrong,
    NotConverged,
    Crc,
    Erased,
}

#[derive(Default)]
struct ChainAcc {
    real: bool,
    states: u64,
    eval: u64,
    ok: u64,
    wrong: u64,
    nc: u64,
    crc: u64,
    er: u64,
    iter: u64,
    ms: f64,
}

/// Un code sous un étalonnage, d'état en état.
struct Track {
    calib_name: String,
    calib: Calib,
    code: usize,
    cal: Option<PilotCalibrator>,
    states: u64,
    ok: u64,
    und: u64,
    iter: u64,
    clusters: Vec<(u64, u64)>,
    decode_ms: f64,
    gmi: Gmi,
    chain: Option<ChainAcc>,
}

struct Ctx<'a> {
    st: &'a AssembledState,
    truth: &'a RefState,
    perm: &'a [u32],
    tag: [u8; 8],
    counter: u32,
    displayed: u8,
    decode: bool,
    /// Session mêlée : LLR et références de l'étalonnage figé COMMUN à la cellule (calculés
    /// une fois par état) ; les pistes figées s'en servent au lieu de leur propre étalonnage.
    shared: Option<&'a (Vec<i8>, (usize, usize))>,
    /// `--neighbor-eq` : GMI aussi sur les seules cellules CODÉES du code affiché
    /// (`perm[..blocs·n]`, celles que lit le décodeur LDPC, bourrage exclu).
    coded_gmi: bool,
}

struct TrackOut {
    /// (cellules de référence, en accord) de l'étalonnage de cet état.
    refs: (usize, usize),
    res: Vec<BlockOut>,
    chain: Vec<(ChainOut, u32)>,
    gmi_state: f64,
    /// Code affiché, étalonnage figé : décodage AU MOT NUL (méthode des codes non affichés),
    /// gardé pour mesurer son biais ; sans effet sur le code de retour. `None` ailleurs.
    res_nul: Option<Vec<BlockOut>>,
    /// GMI de l'état (piste figée du code affiché seulement : cumul par type).
    gmi: Option<Gmi>,
    /// `--neighbor-eq` : GMI de l'état sur les seules cellules codées (piste figée du code
    /// affiché seulement : cumul par type).
    gmi_coded: Option<Gmi>,
}

impl Track {
    fn new_cal(&self) -> Option<PilotCalibrator> {
        match self.calib {
            Calib::Pilots(cfg) => PilotCalibrator::new(cfg),
            _ => None,
        }
    }

    fn process(&mut self, codes: &[CodeSpec], x: &Ctx<'_>) -> TrackOut {
        let cs = &codes[self.code];
        if !x.decode && cs.ff1_id != Some(x.displayed) {
            // État incohérent : pour un code non affiché, les cellules « connues » de queue
            // seraient des cellules de données du code affiché aux bits régénérés FAUX ; elles
            // ne nourrissent pas l'étalonnage (le code affiché, lui, n'y met que le bourrage du
            // générateur public, exact quel que soit l'état, comme le produit).
            return TrackOut {
                refs: (0, 0),
                res: Vec::new(),
                chain: Vec::new(),
                gmi_state: f64::NAN,
                res_nul: None,
                gmi: None,
                gmi_coded: None,
            };
        }
        let used = cs.blocks * cs.n;
        let own: Vec<i8>;
        let (llr, refs): (&[i8], (usize, usize)) = match x.shared {
            // Session mêlée : étalonnage figé commun à la cellule (celui du produit).
            Some((l, r)) if self.calib_name == FROZEN_CALIB => (l.as_slice(), *r),
            _ => {
                let known: Vec<KnownCell> = x.perm[used..]
                    .iter()
                    .map(|&c| KnownCell {
                        cell: c,
                        bit: x.truth.bit(c as usize),
                    })
                    .collect();
                let (l, r) = calibrate_track(self.calib, self.cal.as_mut(), x.st, &known);
                own = l;
                (own.as_slice(), r)
            }
        };
        let mut out = TrackOut {
            refs,
            res: Vec::new(),
            chain: Vec::new(),
            gmi_state: f64::NAN,
            res_nul: None,
            gmi: None,
            gmi_coded: None,
        };
        if !x.decode {
            return out;
        }
        // GMI (définition du labo : LLR signés par les bits affichés).
        let mut g = Gmi::default();
        for (i, (&y, &nobs)) in x.st.soft.iter().zip(&x.st.nobs).enumerate() {
            if nobs == 0 || !y.is_finite() {
                continue;
            }
            let v = f32::from(llr[i]) / LLR_SCALE;
            let s = if x.truth.bit(i) == 1 { -v } else { v };
            g.add(s);
            self.gmi.add(s);
        }
        out.gmi_state = g.result().gmi;
        if cs.ff1_id == Some(x.displayed) && self.calib_name == FROZEN_CALIB {
            out.gmi = Some(g);
            if x.coded_gmi {
                // Cellules codées seulement (`perm[..blocs·n]`) : sans le bourrage, sur lequel
                // l'égaliseur et l'étalonnage sont ajustés avec le vrai bit.
                let mut gc = Gmi::default();
                for &c in &x.perm[..used] {
                    let i = c as usize;
                    let (y, nobs) = (x.st.soft[i], x.st.nobs[i]);
                    if nobs == 0 || !y.is_finite() {
                        continue;
                    }
                    let v = f32::from(llr[i]) / LLR_SCALE;
                    gc.add(if x.truth.bit(i) == 1 { -v } else { v });
                }
                out.gmi_coded = Some(gc);
            }
        }
        // Coset. Code affiché : vers le mot de code émis (fidèle bloc à bloc au décodage réel,
        // égalités comprises). Autres codes : LLR signés par les bits affichés, mot nul visé.
        let t = Instant::now();
        let (stream, target) = coset_stream(cs, x, llr, used);
        let blocks: Vec<&[i8]> = stream.chunks(cs.n).collect();
        out.res = match &target {
            Some(c) => {
                let refs: Vec<&[u8]> = c.chunks(cs.n).collect();
                decode_int_target(&cs.code, &blocks, &refs)
            }
            None => decode_int(&cs.code, &blocks),
        };
        self.decode_ms += t.elapsed().as_secs_f64() * 1e3;
        if target.is_some() && self.calib_name == FROZEN_CALIB {
            // Mesure du biais du mot nul sur le code affiché (hors durée de décodage).
            let zs = zero_word_stream(&x.perm[..used], llr, |c| x.truth.bit(c));
            let zb: Vec<&[i8]> = zs.chunks(cs.n).collect();
            out.res_nul = Some(decode_int(&cs.code, &zb));
        }
        let ok = out.res.iter().filter(|r| r.0).count() as u64;
        self.states += 1;
        self.ok += ok;
        self.und += out.res.iter().filter(|r| r.1).count() as u64;
        self.iter += out.res.iter().map(|r| u64::from(r.2)).sum::<u64>();
        self.clusters.push((ok, cs.blocks as u64));
        // Chaîne BlockCodec.
        if let (Some(acc), Some(codec), Some(id)) = (self.chain.as_mut(), &cs.codec, cs.ff1_id) {
            let t = Instant::now();
            let p = codec.payload_len();
            let real = id == x.displayed;
            acc.real = real;
            let mut stream: Vec<i8> = x.perm[..used].iter().map(|&c| llr[c as usize]).collect();
            let seeds: Vec<u64> = (0..cs.blocks)
                .map(|j| scramble_seed(&x.tag, x.counter, j as u16))
                .collect();
            let mut sent: Vec<Vec<u8>> = Vec::new();
            if !real {
                let mut rng =
                    SplitMix::new(0xC05E_7000 ^ (u64::from(x.counter) << 8) ^ u64::from(id));
                for (j, &seed) in seeds.iter().enumerate() {
                    let pl: Vec<u8> = (0..p).map(|_| rng.next_u64() as u8).collect();
                    let Ok(e) = codec.encode(&pl, seed) else {
                        sent.push(Vec::new());
                        continue;
                    };
                    for (b, &eb) in e.iter().enumerate() {
                        let i = j * cs.n + b;
                        if x.truth.bit(x.perm[i] as usize) != eb {
                            stream[i] = stream[i].saturating_neg();
                        }
                    }
                    sent.push(pl);
                }
            }
            let (payloads, res) = decode_blocks(codec, &stream, &seeds);
            for (j, r) in res.iter().enumerate() {
                let want: &[u8] = if real {
                    x.truth.payloads.get(j).map_or(&[], Vec::as_slice)
                } else {
                    &sent[j]
                };
                let o = match r {
                    Ok(d) => {
                        acc.iter += u64::from(d.iterations);
                        if payloads[j * p..(j + 1) * p] == *want {
                            (ChainOut::Ok, d.iterations)
                        } else {
                            (ChainOut::Wrong, d.iterations)
                        }
                    }
                    Err(DecodeError::NotConverged { iterations }) => {
                        acc.iter += u64::from(*iterations);
                        (ChainOut::NotConverged, *iterations)
                    }
                    Err(DecodeError::CrcMismatch { iterations }) => {
                        acc.iter += u64::from(*iterations);
                        (ChainOut::Crc, *iterations)
                    }
                    Err(_) => (ChainOut::Erased, 0),
                };
                acc.eval += 1;
                match o.0 {
                    ChainOut::Ok => acc.ok += 1,
                    ChainOut::Wrong => acc.wrong += 1,
                    ChainOut::NotConverged => acc.nc += 1,
                    ChainOut::Crc => acc.crc += 1,
                    ChainOut::Erased => acc.er += 1,
                }
                out.chain.push(o);
            }
            acc.states += 1;
            acc.ms += t.elapsed().as_secs_f64() * 1e3;
        }
        out
    }
}

/// Flux du rejeu en coset d'un code et, pour le code AFFICHÉ, le mot de code émis visé.
///
/// Le décodeur entier est symétrique sous la translation par un mot de code SAUF sa décision
/// `L ≤ 0 → 1` (`vq_softfec::int`, « aux égalités près ») : ramené au mot nul, un a posteriori
/// nul là où le bit de code vaut 1 est lu faux alors que le décodage réel le lit juste ; le
/// décodage au mot nul peut alors manquer l'arrêt du décodage réel et ne plus converger
/// (enquête G du 2026-12-07 : 14 blocs de `c2:2` sur GC-E3, 1 de `c2:3` sur GA-E3, 9 de `c2:2`
/// sur GC-E2 sans égaliseur, tous « produit seulement »). Pour le code affiché, le mot émis est
/// connu (`c = t ⊕ s`, `s` = suite de brouillage du bloc) : on ramène les LLR par `s` seulement
/// (exactement le débrouillage de `BlockCodec`, `−128` lu `−127`) et le succès est « décisions =
/// `c` ». Pour les autres codes, les bits affichés ne sont pas un mot de ce code : mot nul, qui
/// lit FAUSSES toutes les égalités (estimation légèrement pessimiste au seuil).
fn coset_stream(cs: &CodeSpec, x: &Ctx<'_>, llr: &[i8], used: usize) -> (Vec<i8>, Option<Vec<u8>>) {
    let bit = |c: usize| x.truth.bit(c);
    if cs.ff1_id == Some(x.displayed) {
        let (stream, target) =
            emitted_word_stream(cs.n, cs.blocks, x.perm, llr, bit, &x.tag, x.counter);
        (stream, Some(target))
    } else {
        (zero_word_stream(&x.perm[..used], llr, bit), None)
    }
}

/// Rejeu au mot nul : LLR des cellules `perm` signés par les bits affichés `bit`.
fn zero_word_stream(perm: &[u32], llr: &[i8], bit: impl Fn(usize) -> u8) -> Vec<i8> {
    perm.iter()
        .map(|&c| {
            let v = llr[c as usize];
            if bit(c as usize) == 1 {
                v.saturating_neg()
            } else {
                v
            }
        })
        .collect()
}

/// Rejeu vers le mot émis (code affiché) : LLR ramenés par la seule suite de brouillage de
/// chaque bloc (`scramble_seed(tag, counter, j)`, celle de la chaîne `BlockCodec`), et mot de
/// code émis `c = t ⊕ s` de chaque bloc, bout à bout.
fn emitted_word_stream(
    n: usize,
    blocks: usize,
    perm: &[u32],
    llr: &[i8],
    bit: impl Fn(usize) -> u8,
    tag: &[u8; 8],
    counter: u32,
) -> (Vec<i8>, Vec<u8>) {
    let mut stream = Vec::with_capacity(blocks * n);
    let mut target = Vec::with_capacity(blocks * n);
    for j in 0..blocks {
        let key = vq_softfec::block::scramble_key(scramble_seed(tag, counter, j as u16));
        for b in 0..n {
            let cell = perm[j * n + b] as usize;
            let s = ((vq_softfec::prng::word(key, (b / 64) as u64) >> (b % 64)) & 1) as u8;
            let v = llr[cell];
            stream.push(if s == 1 { v.saturating_neg() } else { v });
            target.push(bit(cell) ^ s);
        }
    }
    (stream, target)
}

/// Comme `decode_int`, succès = décisions égales au mot visé `target[i]` (et non au mot nul).
/// Un bloc entièrement effacé (tous les LLR nuls) est rendu « ni décodé ni convergé, 0
/// itération », comme `BlockCodec`, qui le refuse avant décodage (`DecodeError::Erased`).
fn decode_int_target(code: &LdpcCode, blocks: &[&[i8]], target: &[&[u8]]) -> Vec<BlockOut> {
    // Même décodeur que `BlockCodec::new` (`vq_softfec::block`, `with_decoder(code,
    // IntMinSum::default())`) : à changer ensemble.
    let dec = vq_softfec::IntMinSum::default();
    let idx: Vec<usize> = (0..blocks.len()).collect();
    let parts: Vec<Vec<BlockOut>> = idx
        .par_chunks(vq_softfec::BATCH)
        .map_init(
            || vq_softfec::BatchScratch::<{ vq_softfec::BATCH }>::for_code(code),
            |s, ch| {
                let ll: Vec<&[i8]> = ch.iter().map(|&j| blocks[j]).collect();
                let out = dec.decode_batch(code, &ll, s).expect("longueurs vérifiées");
                ch.iter()
                    .enumerate()
                    .map(|(l, &j)| {
                        if blocks[j].iter().all(|&v| v == 0) {
                            return (false, false, 0);
                        }
                        let same = s.hard(l) == target[j];
                        let o = out[l];
                        (o.converged && same, o.converged && !same, o.iterations)
                    })
                    .collect()
            },
        )
        .collect();
    parts.concat()
}

/// Étalonnage d'un état par l'étalonnage `calib` (état `cal` pour les pilotes) avec les
/// références `known` (pilotes et cellules connues) ; un état sous 75 % d'accord des références
/// sort de la fenêtre, comme dans `Ff1StateDecoder`. Rend les LLR et (références, en accord).
fn calibrate_track(
    calib: Calib,
    cal: Option<&mut PilotCalibrator>,
    st: &AssembledState,
    known: &[KnownCell],
) -> (Vec<i8>, (usize, usize)) {
    match (calib, cal) {
        (Calib::Pilots(_), Some(cal)) => {
            let (l, rep) = cal.calibrate_with_known(st, known);
            if (rep.agreeing_state as f64) < MIN_REFERENCE_AGREEMENT * rep.pilots_state as f64 {
                cal.discard_last();
            }
            (l, (rep.pilots_state, rep.agreeing_state))
        }
        (Calib::Mixture(cfg), _) => (
            mixture::calibrate(st, &cfg)
                .map(|r| r.0)
                .unwrap_or_else(|| vec![0; st.soft.len()]),
            (0, 0),
        ),
        _ => (vec![0; st.soft.len()], (0, 0)),
    }
}

/// Erreurs d'une observation contre un état de référence : (cellules valides, erreurs).
fn obs_errors(o: &StateObservation, t: &RefState) -> (u64, u64) {
    let (mut n, mut e) = (0u64, 0u64);
    if o.soft.len() > 64 * t.bits.len() {
        // Autre grille que la référence : rien de comparable.
        return (0, 0);
    }
    for (i, &y) in o.soft.iter().enumerate() {
        if y.is_finite() {
            n += 1;
            e += u64::from(u8::from(y >= 0.5) != t.bit(i));
        }
    }
    (n, e)
}

fn pilot_errors(soft: &[f32], level: &[u8], nobs: Option<&[u8]>) -> (u64, u64) {
    let (mut n, mut e) = (0u64, 0u64);
    for (i, (&y, &l)) in soft.iter().zip(level).enumerate() {
        if y.is_finite() && nobs.is_none_or(|v| v.get(i).copied().unwrap_or(0) > 0) {
            n += 1;
            e += u64::from((y >= 0.5) != (l & 1 == 1));
        }
    }
    (n, e)
}

fn ratio(a: u64, b: u64) -> f64 {
    if b == 0 {
        f64::NAN
    } else {
        a as f64 / b as f64
    }
}

fn banner(h: Option<vq_fast::ff1::Ff1Header>, e: Option<BannerError>) -> String {
    match (h, e) {
        (Some(h), _) => h.counter.to_string(),
        (None, Some(e)) => format!(
            "refus:{}",
            match e {
                BannerError::Unreadable => "illisible",
                BannerError::Foreign(_) => "autre_version",
                BannerError::ReservedFlags(_) => "drapeaux",
                BannerError::MireWithTag => "mire_etiquette",
                BannerError::Format(_) => "format",
            }
        ),
        (None, None) => "-".into(),
    }
}

/// Comparaison produit / rejeu d'un état (code affiché).
#[derive(Default, Clone, Copy)]
struct Agreement {
    states: u64,
    states_disagree: u64,
    real_block_diff: u64,
    coset_block_diff: u64,
    calib_diff: u64,
    product_wrong_payload: u64,
    /// États dont la chaîne rejouée diffère du produit (rejeu réel, étalonnage, charges,
    /// décomptes) : c'est ce qui atteste, ou non, que le rejeu est la chaîne du produit.
    states_disagree_chain: u64,
    /// États dont SEUL le rejeu en coset du code affiché diffère du produit (chaîne identique).
    states_disagree_coset_only: u64,
}

/// Rejeu d'une cellule : codes évalués, pistes, π et zones de SA géométrie (un seul à un type ;
/// session mêlée : un par cellule du programme).
struct CellRun {
    cell_px: u8,
    codes: Vec<CodeSpec>,
    tracks: Vec<Track>,
    perm: Vec<u32>,
    zone_of: Vec<u16>,
    /// Session mêlée : étalonnage figé de la cellule, commun à ses codes (révision FF1-H § 4.3).
    shared: Option<PilotCalibrator>,
    /// `--neighbor-eq` : égaliseur du produit de la cellule (commun à ses codes), appliqué à
    /// l'état assemblé avant tout étalonnage.
    eq: Option<NeighborEqualizer>,
    /// `--neighbor-eq` : position `(colonne, rangée)` de chaque cellule de données (vide sinon).
    positions: Vec<(u32, u32)>,
    /// `--neighbor-eq` : étalonnage figé de la chaîne SANS égaliseur (code affiché), pour la
    /// GMI publiée à côté, pour information.
    raw_cal: Option<PilotCalibrator>,
}

impl CellRun {
    /// Piste figée du code FF1 `code`.
    fn frozen_track(&self, code: u8) -> Option<usize> {
        self.tracks
            .iter()
            .position(|t| t.calib_name == FROZEN_CALIB && self.codes[t.code].ff1_id == Some(code))
    }

    /// Étiquette de type d'une piste : `c<cellule>:<code>` (code FF1) ou `c<cellule>:<nom>`.
    fn track_type(&self, t: &Track) -> String {
        let cs = &self.codes[t.code];
        match cs.ff1_id {
            Some(id) => format!("c{}:{id}", self.cell_px),
            None => format!("c{}:{}", self.cell_px, cs.name),
        }
    }
}

/// Cumul d'un type du programme (états évalués de ce type).
#[derive(Default)]
struct TypeAcc {
    label: String,
    cell_px: u8,
    code: u8,
    states: u64,
    blocks: u64,
    product_decoded: u64,
    coset_ok: u64,
    real_ok: u64,
    gmi: Gmi,
    /// `--neighbor-eq` : GMI de la chaîne sans égaliseur (pour information).
    gmi_raw: Gmi,
    /// `--neighbor-eq` : GMI de la chaîne égalisée sur les seules cellules codées du code
    /// affiché (`perm[..blocs·n]`, bourrage exclu) : celle de la clause (a) (D1).
    gmi_coded: Gmi,
    /// Blocs décodés par le rejeu en coset et pas par le produit, et l'inverse (ce type).
    coset_only_blocks: u64,
    product_only_blocks: u64,
    /// États de ce type dont seul le rejeu en coset diffère du produit.
    states_disagree_coset_only: u64,
    /// Rejeu au mot nul du code affiché, gardé pour mesurer son biais (sans effet sur le code de
    /// retour) : états, blocs corrects, mots faux, blocs « coset seulement » et « produit
    /// seulement », états en écart.
    nul_states: u64,
    nul_ok: u64,
    nul_wrong: u64,
    nul_coset_only: u64,
    nul_product_only: u64,
    nul_states_disagree: u64,
}

/// Mesures d'un état assemblé contre sa référence.
struct StateStats {
    /// Cellules de données observées.
    obs: u64,
    /// Erreurs dures (`y ≥ 0,5`).
    err: u64,
    /// Cellules observées au moins deux fois.
    two: u64,
    /// (cellules, erreurs) par zone.
    zacc: Vec<(u64, u64)>,
    mi: MiHistogram,
    /// Pilotes observés, erreurs des pilotes.
    pn: u64,
    pe: u64,
}

fn state_stats(st: &AssembledState, truth: &RefState, zone_of: &[u16], nz: usize) -> StateStats {
    let (mut obs, mut err, mut two) = (0u64, 0u64, 0u64);
    let mut zacc = vec![(0u64, 0u64); nz];
    let mut mi = MiHistogram::new(2, 64, -0.5, 1.5);
    for (i, (&y, &n)) in st.soft.iter().zip(&st.nobs).enumerate() {
        if n == 0 || !y.is_finite() {
            continue;
        }
        let b = truth.bit(i);
        let e = u64::from(u8::from(y >= 0.5) != b);
        obs += 1;
        err += e;
        two += u64::from(n >= 2);
        let z = &mut zacc[zone_of[i] as usize];
        z.0 += 1;
        z.1 += e;
        mi.add(usize::from(b), y);
    }
    let (pn, pe) = pilot_errors(&st.pilot_soft, &st.pilot_level, Some(&st.pilot_nobs));
    StateStats {
        obs,
        err,
        two,
        zacc,
        mi,
        pn,
        pe,
    }
}

/// GMI d'un état (définition du labo : LLR `llr` signés par les bits affichés, cellules
/// observées seulement ; même calcul que [`Track::process`]).
fn state_gmi(st: &AssembledState, llr: &[i8], truth: &RefState) -> Gmi {
    let mut g = Gmi::default();
    for (i, (&y, &nobs)) in st.soft.iter().zip(&st.nobs).enumerate() {
        if nobs == 0 || !y.is_finite() {
            continue;
        }
        let v = f32::from(llr[i]) / LLR_SCALE;
        g.add(if truth.bit(i) == 1 { -v } else { v });
    }
    g
}

/// Accumulateurs et sorties de l'évaluation.
struct Diag {
    cells: Vec<CellRun>,
    /// Session à types mêlés : colonne `type` dans les CSV.
    mixed: bool,
    types: Vec<TypeAcc>,
    zones: (u32, u32),
    zone_acc: Vec<(u64, u64)>,
    tag: [u8; 8],
    force: bool,
    pose: u64,
    /// États décodés par le produit sous un autre type que celui de la référence.
    states_type_mismatch: Vec<u32>,
    /// Suite des blocs état par état (format commun de `ff1-complete`).
    seq_csv: String,
    journal: Option<Journal>,
    offscreen: Option<BTreeMap<u32, String>>,
    last_epoch: Option<u32>,
    /// Remise à zéro des étalonnages et des égaliseurs en attente (époque nouvelle dont aucun
    /// état n'a encore atteint le bloc de remise à zéro).
    reset_pending: bool,
    mi_state: MiHistogram,
    mi_obs: MiHistogram,
    // Comptes.
    states_seen: u64,
    states_foreign: u64,
    states_outside: u64,
    /// Compteurs des états filmés hors de l'émission régénérée (journal d'une autre émission,
    /// ou journal tronqué).
    outside_counters: Vec<u32>,
    states_eval: u64,
    states_incoherent: Vec<u32>,
    /// Rangs d'émission des états évalués.
    counters_eval: BTreeSet<u64>,
    sha_mismatch: u64,
    sha_checked: u64,
    counts_mismatch: u64,
    counts_checked: u64,
    padding_mismatch: u64,
    padding_checked: u64,
    cells_obs: u64,
    cells_err: u64,
    pilots_obs: u64,
    pilots_err: u64,
    /// États incohérents : (cellules, erreurs, pilotes, erreurs des pilotes).
    incoherent_cells: [u64; 4],
    /// Bits affichés à 1 et bits affichés (cellules de données des états cohérents).
    ones: (u64, u64),
    obs_total: u64,
    obs_misidentified: u64,
    /// Observations à plus de 30 % d'erreur dure contre l'état attribué sans voisin `c ± 1` plus
    /// proche : identité douteuse (état plus éloigné, image à cheval) ou canal très mauvais.
    obs_doubtful: u64,
    agree: Agreement,
    dur_tx_s: f64,
    dur_tx_missing: u64,
    // CSV.
    states_csv: String,
    obs_csv: String,
    zones_states_csv: String,
    state_obs_csv: String,
    state_codes_csv: String,
    compare_csv: String,
    /// Image → observations évaluées (`compteur:erreur`).
    frame_obs: BTreeMap<u64, Vec<String>>,
    product_by_counter: BTreeMap<u32, [usize; 5]>,
    eval_ms: f64,
    cond: u16,
    label: String,
    hz: f64,
    /// Colonne `egaliseur` des CSV (`,oui` avec `--neighbor-eq`, vide sinon : sorties d'avant
    /// l'option).
    ecol: &'static str,
    /// `--neighbor-eq` : (zones laissées à l'identité, zones), cumulées sur les états égalisés.
    eq_identity: (u64, u64),
    /// `--neighbor-eq` : états égalisés, états retirés de la fenêtre de l'égaliseur.
    eq_states: u64,
    eq_discarded: u64,
}

impl Diag {
    #[allow(clippy::too_many_lines)]
    fn state(
        &mut self,
        group: Vec<StateObservation>,
        d: &StateDecoded,
        reference: &mut Reference,
    ) -> Res<()> {
        let t0 = Instant::now();
        let r = &d.report;
        let c = r.counter;
        self.states_seen += 1;
        self.product_by_counter.insert(
            c,
            [
                r.decoded,
                r.lost_not_converged,
                r.lost_crc,
                r.lost_erased,
                r.rejected_header,
            ],
        );
        // Nouvelle époque : remise à zéro EN ATTENTE jusqu'au premier état de l'époque qui atteint
        // le bloc de remise à zéro (un premier état hors de l'émission, d'un autre type ou vide ne
        // la consomme pas : le produit, lui, repart d'un décodeur neuf pour toute l'époque).
        if self.last_epoch != Some(r.epoch) {
            self.reset_pending = true;
        }
        self.last_epoch = Some(r.epoch);
        if d.session.tag != self.tag && !self.force {
            self.states_foreign += 1;
            // Autre session : autre décodeur dans le produit (nouvelle époque au retour).
            self.last_epoch = None;
            return Ok(());
        }
        // Références : c − 1, c, c + 1 (identification par la vérité des observations).
        reference.state(c.wrapping_add(1))?;
        if reference.state(c)?.is_none() {
            self.states_outside += 1;
            self.outside_counters.push(c);
            return Ok(());
        }
        let refs: Vec<&StateObservation> = group.iter().collect();
        let Some(st) = combine(&refs, Combine::Mean) else {
            return Ok(());
        };
        let truth = reference.get(c).ok_or("référence")?.clone();
        // Type de l'état (session mêlée) : celui de la référence, qui doit être celui sous
        // lequel le produit l'a décodé.
        let kind = truth.kind;
        let tf = reference.geo_of(kind).format;
        let tlabel = reference.kind_label(kind);
        if self.mixed && (d.session.format.cell_px, d.session.format.code) != (tf.cell_px, tf.code)
        {
            self.states_type_mismatch.push(c);
            return Ok(());
        }
        let tcol = if self.mixed {
            format!(",{tlabel}")
        } else {
            String::new()
        };
        let ci = self
            .cells
            .iter()
            .position(|x| x.cell_px == tf.cell_px)
            .ok_or("cellule du type absente du rejeu")?;
        // Voisins c ± 1 de l'oracle d'identité : de la même grille seulement (session mêlée :
        // un voisin d'une autre cellule n'a pas les mêmes cellules de données).
        let grid = reference.geo_of(kind).grid;
        let same_grid = |t: &&RefState| reference.geo_of(t.kind).grid == grid;
        let prev = reference.get(c.wrapping_sub(1)).filter(same_grid).cloned();
        let next = reference.get(c.wrapping_add(1)).filter(same_grid).cloned();
        // Observations.
        let mut mi_obs = MiHistogram::new(2, 64, -0.5, 1.5);
        let mut first = u64::MAX;
        let mut last = 0u64;
        let mut fracs = Vec::new();
        let rows = st.grid.rows as usize;
        let mut union = vec![false; rows];
        for o in &group {
            first = first.min(o.frame);
            last = last.max(o.frame);
            let (n0, e0) = obs_errors(o, &truth);
            let b = |t: &Option<RefState>| {
                t.as_ref()
                    .map(|t| ratio(obs_errors(o, t).1, n0))
                    .unwrap_or(f64::NAN)
            };
            let (bp, bn) = (b(&prev), b(&next));
            let b0 = ratio(e0, n0);
            // Oracle d'identité (vérité) : voisin nettement plus proche que l'état attribué.
            let best = if bp < b0 - 0.1 && bp <= bn {
                -1
            } else if bn < b0 - 0.1 {
                1
            } else {
                0
            };
            self.obs_total += 1;
            self.obs_misidentified += u64::from(best != 0);
            // Identité douteuse : l'oracle ne regarde que `c ± 1` ; une observation très loin de
            // l'état attribué sans voisin plus proche (état plus éloigné, image à cheval, ou canal
            // très mauvais) est comptée à part.
            let doubtful = best == 0 && b0 > INCOHERENT_BER;
            self.obs_doubtful += u64::from(doubtful);
            let (pn, pe) = pilot_errors(&o.pilot_soft, &o.pilot_level, None);
            let clean = o.row_clean.iter().filter(|&&x| x).count();
            for (a, &x) in union.iter_mut().zip(&o.row_clean) {
                *a |= x;
            }
            fracs.push(clean as f64 / rows.max(1) as f64);
            for (i, &y) in o.soft.iter().enumerate() {
                if y.is_finite() {
                    mi_obs.add(usize::from(truth.bit(i)), y);
                }
            }
            writeln!(
                self.obs_csv,
                "{},{c},{},{n0},{e0},{b0:.6},{bp:.6},{bn:.6},{best},{pn},{pe},{:.6},{:.4},{}{tcol}",
                o.frame,
                r.epoch,
                ratio(pe, pn),
                clean as f64 / rows.max(1) as f64,
                u8::from(doubtful)
            )
            .ok();
            self.frame_obs
                .entry(o.frame)
                .or_default()
                .push(format!("{c}:{b0:.4}"));
        }
        // Nouvelle époque : tous les étalonnages (et égaliseurs) repartent à zéro, ceux des
        // autres cellules compris ; la remise à zéro en attente est consommée ici.
        if std::mem::take(&mut self.reset_pending) {
            for cr in &mut self.cells {
                if cr.shared.is_some() {
                    cr.shared = cr
                        .tracks
                        .iter()
                        .find(|t| t.calib_name == FROZEN_CALIB)
                        .and_then(Track::new_cal);
                }
                for t in &mut cr.tracks {
                    t.cal = t.new_cal();
                }
                if let Some(eq) = cr.eq.as_ref() {
                    cr.eq = NeighborEqualizer::new(*eq.config());
                }
                if cr.raw_cal.is_some() {
                    cr.raw_cal = cr
                        .tracks
                        .iter()
                        .find(|t| t.calib_name == FROZEN_CALIB)
                        .and_then(Track::new_cal);
                }
            }
        }
        // `--neighbor-eq` : état égalisé par l'égaliseur de la cellule (celui du décodeur de
        // cellule du produit), avec les cellules connues du produit (bourrage du type affiché) ;
        // il remplace l'état brut pour les mesures de l'état, les étalonnages et le rejeu.
        let eq_st: Option<AssembledState> = {
            let cr = &mut self.cells[ci];
            match cr.eq.as_mut() {
                Some(eq) => {
                    let known = reference.geo_of(kind).known_cells(&d.session.tag, c);
                    let (s, rep) = eq.equalize(&st, &known, &cr.positions);
                    let s = s.clone();
                    self.eq_states += 1;
                    self.eq_identity.0 += rep.identity_zones as u64;
                    self.eq_identity.1 += eq.config().zones() as u64;
                    Some(s)
                }
                None => None,
            }
        };
        let st_ch: &AssembledState = eq_st.as_ref().unwrap_or(&st);
        // État (moyenne des observations). Cohérence de la référence jugée sur l'état BRUT
        // (mêmes états évalués avec et sans `--neighbor-eq`) ; mesures publiées sur l'état de la
        // chaîne (égalisé avec l'option).
        let nz = (self.zones.0 * self.zones.1) as usize;
        let raw = state_stats(&st, &truth, &self.cells[ci].zone_of, nz);
        let incoherent = {
            let (ber, pber) = (ratio(raw.err, raw.obs), ratio(raw.pe, raw.pn));
            raw.obs >= MIN_CELLS_JUDGED
                && ber > INCOHERENT_BER
                && (raw.pn == 0 || ber > pber + INCOHERENT_GAP)
        };
        let shown = eq_st
            .as_ref()
            .map(|e| state_stats(e, &truth, &self.cells[ci].zone_of, nz));
        let s = shown.as_ref().unwrap_or(&raw);
        let (obs, err, two, pn, pe) = (s.obs, s.err, s.two, s.pn, s.pe);
        let (zacc, mi) = (&s.zacc, &s.mi);
        let ber = ratio(err, obs);
        let pber = ratio(pe, pn);
        // Bourrage du code affiché : bits relus dans l'image = bits du générateur public.
        let geo = reference.geo_of(kind);
        let pad = geo.padding_bits(&self.tag, c);
        let pad_mis = geo
            .padding_cells()
            .iter()
            .zip(&pad)
            .filter(|(&cell, &b)| truth.bit(cell as usize) != b)
            .count() as u64;
        self.padding_checked += pad.len() as u64;
        self.padding_mismatch += pad_mis;
        // Journal et empreintes.
        let js = self
            .journal
            .as_ref()
            .and_then(|j| j.states.get(&c))
            .cloned();
        let sha_j = js.as_ref().and_then(|s| s.sha256.clone());
        let sha_o = self.offscreen.as_ref().and_then(|m| m.get(&c).cloned());
        let mut sha_ok = String::from("-");
        for s in [&sha_j, &sha_o].into_iter().flatten() {
            self.sha_checked += 1;
            let ok = *s == truth.sha256;
            self.sha_mismatch += u64::from(!ok);
            sha_ok = if ok && sha_ok != "0" { "1" } else { "0" }.into();
        }
        let counts_ok = match js.as_ref().and_then(|s| s.counts) {
            Some(k) => {
                self.counts_checked += 1;
                let ok = k == truth.counts
                    && js
                        .as_ref()
                        .and_then(|s| s.kind)
                        .is_none_or(|t| t == (tf.cell_px, tf.code))
                    && js
                        .as_ref()
                        .and_then(|s| s.tour)
                        .is_none_or(|t| t == truth.tour)
                    && js
                        .as_ref()
                        .and_then(|s| s.window)
                        .is_none_or(|w| w == truth.window);
                self.counts_mismatch += u64::from(!ok);
                if ok { "1" } else { "0" }.to_string()
            }
            None => "-".into(),
        };
        let refreshes = js.as_ref().and_then(|s| s.refreshes_est);
        if incoherent {
            self.states_incoherent.push(c);
            // Diagnostic de la référence : valeurs brutes (celles du jugement).
            for (a, b) in self
                .incoherent_cells
                .iter_mut()
                .zip([raw.obs, raw.err, raw.pn, raw.pe])
            {
                *a += b;
            }
        } else {
            self.mi_state.merge(mi);
            self.ones.0 += truth
                .bits
                .iter()
                .map(|w| u64::from(w.count_ones()))
                .sum::<u64>();
            self.ones.1 += st.soft.len() as u64;
            self.mi_obs.merge(&mi_obs);
            self.states_eval += 1;
            self.counters_eval.insert(truth.seq);
            self.cells_obs += obs;
            self.cells_err += err;
            self.pilots_obs += pn;
            self.pilots_err += pe;
            for (a, b) in self.zone_acc.iter_mut().zip(zacc) {
                a.0 += b.0;
                a.1 += b.1;
            }
            match refreshes {
                Some(n) => self.dur_tx_s += n as f64 / self.hz,
                None => self.dur_tx_missing += 1,
            }
        }
        let ecol = self.ecol;
        for (z, (n, e)) in zacc.iter().enumerate() {
            let (zx, zy) = (z as u32 % self.zones.0, z as u32 / self.zones.0);
            writeln!(self.zones_states_csv, "{c},{zx},{zy},{n},{e}{ecol}").ok();
        }
        // Rejeu des codes de la cellule de l'état (en parallèle ; étalonnages toujours tenus à
        // jour, remis à zéro plus haut à chaque époque).
        let displayed = tf.code;
        let cell = &mut self.cells[ci];
        let dti = cell
            .frozen_track(displayed)
            .ok_or("piste du code affiché")?;
        // Cellules connues du code affiché (bourrage, bits relus de la référence).
        let known_displayed = || -> Vec<KnownCell> {
            let cs = &cell.codes[cell.tracks[dti].code];
            cell.perm[cs.blocks * cs.n..]
                .iter()
                .map(|&x| KnownCell {
                    cell: x,
                    bit: truth.bit(x as usize),
                })
                .collect()
        };
        let known = (cell.shared.is_some() || cell.raw_cal.is_some()).then(known_displayed);
        let shared = match (cell.shared.as_mut(), known.as_deref()) {
            (Some(cal), Some(known)) => Some(calibrate_track(
                cell.tracks[dti].calib,
                Some(cal),
                st_ch,
                known,
            )),
            _ => None,
        };
        // `--neighbor-eq` : chaîne SANS égaliseur du code affiché (étalonnage figé propre, état
        // brut), pour la GMI publiée à côté, pour information.
        let gmi_raw = match (cell.raw_cal.as_mut(), known.as_deref()) {
            (Some(cal), Some(known)) => {
                let (l, _) = calibrate_track(cell.tracks[dti].calib, Some(cal), &st, known);
                (!incoherent).then(|| state_gmi(&st, &l, &truth))
            }
            _ => None,
        };
        let ctx = Ctx {
            st: st_ch,
            truth: &truth,
            perm: &cell.perm,
            tag: self.tag,
            counter: c,
            displayed,
            decode: !incoherent,
            shared: shared.as_ref(),
            coded_gmi: cell.eq.is_some(),
        };
        let codes = &cell.codes;
        let outs: Vec<TrackOut> = cell
            .tracks
            .par_iter_mut()
            .map(|t| t.process(codes, &ctx))
            .collect();
        // `--neighbor-eq` : un état que l'étalonnage figé écarte (mauvaise identité) sort aussi
        // de la fenêtre de l'égaliseur, comme dans `Ff1StateDecoder::prepare_in`.
        if let Some(eq) = cell.eq.as_mut() {
            let (pilots, agreeing) = outs[dti].refs;
            if (agreeing as f64) < MIN_REFERENCE_AGREEMENT * pilots as f64 && eq.discard_last() {
                self.eq_discarded += 1;
            }
        }
        let cell = &self.cells[ci];
        let (cond, label) = (self.cond, self.label.clone());
        let frames: Vec<u64> = group.iter().map(|o| o.frame).collect();
        if !incoherent {
            for (t, out) in cell.tracks.iter().zip(&outs) {
                let cs = &cell.codes[t.code];
                writeln!(
                    self.state_codes_csv,
                    "{cond},{label},{c},0,{first},moyenne,{},0,ff1,entier_lot16,\"{}\",{},{},{},{},{},{},{}{tcol}{ecol}",
                    t.calib_name,
                    cs.name,
                    cs.n,
                    cs.k,
                    cs.blocks,
                    out.res.iter().filter(|r| r.0).count(),
                    out.res.iter().filter(|r| r.1).count(),
                    out.res.iter().map(|r| u64::from(r.2)).sum::<u64>(),
                    out.res.iter().map(|r| r.2).max().unwrap_or(0)
                )
                .ok();
            }
            writeln!(
                self.state_obs_csv,
                "{cond},{label},{c},0,{first},{last},{},{},{},{},{rows},{},{obs},{},{two},{pn},{},{err},{ber:.6e}{tcol}{ecol}",
                frames.iter().map(u64::to_string).collect::<Vec<_>>().join(";"),
                group.len(),
                fracs.iter().map(|x| format!("{x:.4}")).collect::<Vec<_>>().join(";"),
                fracs.iter().filter(|&&x| x >= 0.95).count(),
                union.iter().filter(|&&x| x).count(),
                st.soft.len(),
                st.pilot_soft.len(),
            )
            .ok();
        }
        // Code affiché : produit, rejeu réel et rejeu coset.
        let dt = &outs[dti];
        let blocks = cell.codes[cell.tracks[dti].code].blocks;
        let pset: BTreeSet<usize> = d.blocks.iter().map(|b| b.index).collect();
        let pwrong = d
            .blocks
            .iter()
            .filter(|b| truth.payloads.get(b.index) != Some(&b.payload))
            .count() as u64;
        let (mut real_ok, mut real_wrong, mut real_nc, mut real_crc, mut real_er) =
            (0usize, 0usize, 0usize, 0usize, 0usize);
        let mut real_diff = 0u64;
        for (j, &(o, _)) in dt.chain.iter().enumerate() {
            let decoded = matches!(o, ChainOut::Ok | ChainOut::Wrong);
            real_diff += u64::from(decoded != pset.contains(&j));
            match o {
                ChainOut::Ok => real_ok += 1,
                ChainOut::Wrong => real_wrong += 1,
                ChainOut::NotConverged => real_nc += 1,
                ChainOut::Crc => real_crc += 1,
                ChainOut::Erased => real_er += 1,
            }
        }
        let cset: BTreeSet<usize> = dt
            .res
            .iter()
            .enumerate()
            .filter(|(_, r)| r.0)
            .map(|(j, _)| j)
            .collect();
        let coset_und = dt.res.iter().filter(|r| r.1).count();
        let coset_only: Vec<String> = cset.difference(&pset).map(usize::to_string).collect();
        let prod_only: Vec<String> = pset.difference(&cset).map(usize::to_string).collect();
        let calib_same = dt.refs == (r.reference_cells, r.reference_agreeing);
        let counts_same = !dt.chain.is_empty()
            && (real_ok + real_wrong, real_nc, real_crc, real_er)
                == (
                    r.decoded + r.rejected_header,
                    r.lost_not_converged,
                    r.lost_crc,
                    r.lost_erased,
                );
        let compared = !incoherent;
        if compared {
            let a = &mut self.agree;
            a.states += 1;
            a.real_block_diff += real_diff;
            a.coset_block_diff += (coset_only.len() + prod_only.len()) as u64;
            a.calib_diff += u64::from(!calib_same);
            a.product_wrong_payload += pwrong;
            // Deux sortes d'écarts, comptées à part : la chaîne rejouée (rejeu réel, étalonnage,
            // charges, décomptes), qui atteste que le rejeu est la chaîne du produit, et le seul
            // rejeu en coset du code affiché (enquête G, 2026-12-07 : écart par les égalités
            // `L = 0`, voir `coset_stream`).
            let chain_disagree = real_diff > 0
                || !calib_same
                || pwrong > 0
                || (!dt.chain.is_empty() && !counts_same);
            let coset_disagree =
                !coset_only.is_empty() || !prod_only.is_empty() || coset_und != r.lost_crc;
            let disagree = chain_disagree || coset_disagree;
            a.states_disagree += u64::from(disagree);
            a.states_disagree_chain += u64::from(chain_disagree);
            a.states_disagree_coset_only += u64::from(coset_disagree && !chain_disagree);
            let ta = &mut self.types[kind];
            ta.states += 1;
            ta.blocks += r.blocks as u64;
            ta.product_decoded += r.decoded as u64;
            ta.coset_ok += cset.len() as u64;
            ta.real_ok += real_ok as u64;
            ta.coset_only_blocks += coset_only.len() as u64;
            ta.product_only_blocks += prod_only.len() as u64;
            ta.states_disagree_coset_only += u64::from(coset_disagree && !chain_disagree);
            if let Some(rn) = &dt.res_nul {
                let nset: BTreeSet<usize> = rn
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.0)
                    .map(|(j, _)| j)
                    .collect();
                let (zc, zp) = (
                    nset.difference(&pset).count() as u64,
                    pset.difference(&nset).count() as u64,
                );
                ta.nul_states += 1;
                ta.nul_ok += nset.len() as u64;
                ta.nul_wrong += rn.iter().filter(|r| r.1).count() as u64;
                ta.nul_coset_only += zc;
                ta.nul_product_only += zp;
                ta.nul_states_disagree += u64::from(zc + zp > 0);
            }
            if let Some(g) = &dt.gmi {
                ta.gmi.merge(g);
            }
            if let Some(g) = &gmi_raw {
                ta.gmi_raw.merge(g);
            }
            if let Some(g) = &dt.gmi_coded {
                ta.gmi_coded.merge(g);
            }
        }
        writeln!(
            self.seq_csv,
            "{},{c},{tlabel},{},{}",
            self.pose, r.blocks, r.decoded
        )
        .ok();
        writeln!(
            self.compare_csv,
            "{c},{},{},{blocks},{},{},{},{},{},{pwrong},{real_ok},{real_wrong},{real_nc},{real_crc},{real_er},{real_diff},{},{coset_und},{},{},{},{},{},{}{tcol}{ecol}",
            r.epoch,
            u8::from(compared),
            r.decoded,
            r.lost_not_converged,
            r.lost_crc,
            r.lost_erased,
            r.rejected_header,
            cset.len(),
            coset_only.join(";"),
            prod_only.join(";"),
            r.reference_cells,
            dt.refs.0,
            u8::from(calib_same),
            if compared {
                "compare"
            } else {
                "non_evalue_reference_incoherente"
            },
        )
        .ok();
        writeln!(
            self.states_csv,
            "{c},{},{},{},{},{},{},{},{},{obs},{},{two},{err},{ber:.6e},{pn},{pe},{pber:.6e},{pad_mis},{:.6},{:.6},{},{sha_ok},{counts_ok},{},{},{},{},{},{},{},{},{},{},{}{tcol}{ecol}",
            truth.seq,
            r.epoch,
            truth.tour,
            truth.window,
            u8::from(d.session.tag == self.tag),
            u8::from(!incoherent),
            frames.iter().map(u64::to_string).collect::<Vec<_>>().join(";"),
            group.len(),
            st.soft.len(),
            mi.mutual_information().1,
            dt.gmi_state,
            truth.sha256,
            refreshes.map_or("-".into(), |n| n.to_string()),
            js.as_ref().map_or("-".into(), |s| format!(
                "{}{}",
                u8::from(s.prolonged),
                if s.truncated { "+coupe" } else { "" }
            )),
            r.blocks,
            r.decoded,
            r.lost_not_converged,
            r.lost_crc,
            r.lost_erased,
            r.rejected_header,
            cset.len(),
            real_ok,
            u8::from(!compared || (real_diff == 0 && coset_only.is_empty() && prod_only.is_empty())),
        )
        .ok();
        self.eval_ms += t0.elapsed().as_secs_f64() * 1e3;
        Ok(())
    }
}

/// Lignes de `etats.csv` de `fast-decode` : compteur → (décodés, non convergents, CRC faux,
/// effacés, en-tête rejeté).
fn read_fast_decode(dir: &Path) -> Res<BTreeMap<u32, [usize; 5]>> {
    let rows = crate::read_csv(&dir.join("etats.csv"))?;
    let mut out = BTreeMap::new();
    for r in rows {
        let g = |k: &str| -> Option<usize> { r.get(k)?.parse().ok() };
        if let (Some(c), Some(a), Some(b), Some(cc), Some(dd), Some(e)) = (
            r.get("compteur").and_then(|x| x.parse::<u32>().ok()),
            g("decodes"),
            g("non_convergents"),
            g("crc_faux"),
            g("effaces"),
            g("entete_rejete"),
        ) {
            out.insert(c, [a, b, cc, dd, e]);
        }
    }
    Ok(out)
}

fn write(dir: &Path, name: &str, s: &str) -> Res<()> {
    std::fs::write(dir.join(name), s).map_err(|e| format!("{name} : {e}"))
}

/// Commande `ff1-run` ; rend le code de retour.
#[allow(clippy::too_many_lines)]
pub fn run(args: &[String]) -> Res<i32> {
    let t_all = Instant::now();
    let o = parse(args)?;
    std::fs::create_dir_all(&o.out).map_err(|e| format!("{} : {e}", o.out.display()))?;
    let mut summary = String::from(
        "# ff1-labreplay ff1-run : diagnostic référencé d'une rafale FF1 (REJEU hors ligne en coset\n\
         # référencé, même statut que les rejeux du labo : pas un transfert)\n",
    );
    let journal = o.txlog.as_deref().map(read_journal).transpose()?;
    let settings = TxSettings::resolve(journal.as_ref(), &o.over)?;
    for n in &settings.notes {
        eprintln!("{n}");
        writeln!(summary, "{n}").ok();
    }
    let max_seq = journal
        .as_ref()
        .and_then(|j| j.states.values().map(|s| s.seq).max());
    let mut reference = Reference::open(&o.file, settings.clone(), max_seq)?;
    let id = reference.identity.clone();
    let f = settings.format;
    writeln!(
        summary,
        "émission régénérée : fichier {:?}, {} octets, SHA-256 {}, manifeste {}, étiquette {}, \
         {} chunks, W = {} ; format {}×{} M = {} c = {} code {} ; tenue {} à {} Hz ; ε = {} ; ρ = {} ; \
         compteur initial {} ; {} ; {} blocs et {} symboles de données par état",
        id.file_name,
        id.file_size,
        id.file_sha256,
        id.manifest_id,
        hex(&id.tag),
        id.chunk_count,
        id.window,
        f.width,
        f.height,
        f.module,
        f.cell_px,
        f.code,
        settings.hold,
        settings.refresh_hz,
        settings.epsilon,
        settings.rho,
        settings.initial_counter,
        if settings.single_pass {
            "tour unique"
        } else {
            "carrousel continu"
        },
        id.blocks,
        id.data_symbols
    )
    .ok();
    if let Some(p) = &settings.program {
        writeln!(
            summary,
            "session à types mêlés : programme {p} (période {}, drapeaux 0x{:02x}) ; types : {}",
            p.period(),
            p.flags(),
            (0..reference.kinds())
                .map(|k| {
                    let g = reference.geo_of(k);
                    format!(
                        "{} ({} blocs, {} symboles)",
                        reference.kind_label(k),
                        g.capacity.blocks,
                        g.capacity.data_symbols
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        )
        .ok();
    }
    // Identité contre le journal.
    let mut issues: Vec<String> = Vec::new();
    if let Some(j) = &journal {
        let s = &j.start;
        writeln!(
            summary,
            "journal : nature {:?}, {} lignes state, ligne end {}, {} lignes illisibles",
            s.nature,
            j.states.len(),
            if j.has_end { "présente" } else { "absente" },
            j.lines_unreadable
        )
        .ok();
        let mut chk = |what: &str, a: String, b: String| {
            if a != b {
                issues.push(format!("{what} : régénéré {a}, journal {b}"));
            }
        };
        chk(
            "SHA-256 du fichier",
            id.file_sha256.clone(),
            s.file_sha256.clone(),
        );
        chk(
            "taille du fichier",
            id.file_size.to_string(),
            s.file_size.to_string(),
        );
        chk(
            "nom du fichier (entre dans le manifeste)",
            id.file_name.clone(),
            s.file_name.clone(),
        );
        chk("manifeste", id.manifest_id.clone(), s.manifest_id.clone());
        chk("étiquette", hex(&id.tag), s.tag.clone());
        chk(
            "chunks",
            id.chunk_count.to_string(),
            s.chunk_count.to_string(),
        );
        if let Some(b) = s.blocks {
            chk("blocs par état", id.blocks.to_string(), b.to_string());
        }
        if let Some(ws) = s.data_symbols {
            chk(
                "symboles par état",
                id.data_symbols.to_string(),
                ws.to_string(),
            );
        }
    }
    let codes_set = settings.codes;
    let verdict_path = o.out.join("verdict.json");
    let finish =
        |summary: &mut String, verdict: &str, code: i32, extra: serde_json::Value| -> Res<i32> {
            writeln!(summary, "VERDICT : {verdict} (code de retour {code})").ok();
            writeln!(
                summary,
                "durée totale {:.1} s ; fils rayon {}",
                t_all.elapsed().as_secs_f64(),
                rayon::current_num_threads()
            )
            .ok();
            write(&o.out, "summary.txt", summary)?;
            let mut v = extra;
            v["verdict"] = serde_json::json!(verdict);
            v["exit_code"] = serde_json::json!(code);
            std::fs::write(
                &verdict_path,
                serde_json::to_string_pretty(&v).unwrap_or_default(),
            )
            .map_err(|e| e.to_string())?;
            print!("{summary}");
            Ok(code)
        };
    if !issues.is_empty() {
        for i in &issues {
            writeln!(summary, "INCOHÉRENCE : {i}").ok();
        }
        if !o.force {
            writeln!(
                summary,
                "le fichier ou les réglages donnés ne sont pas ceux de l'émission journalisée : \
                 rejeu refusé (--force-reference pour mesurer quand même contre cette référence)"
            )
            .ok();
            return finish(
                &mut summary,
                "RÉFÉRENCE INCOHÉRENTE (identité de l'émission)",
                3,
                serde_json::json!({"identity_issues": issues}),
            );
        }
        writeln!(
            summary,
            "--force-reference : mesure poursuivie contre cette référence"
        )
        .ok();
    } else if journal.is_some() {
        writeln!(summary, "identité de l'émission conforme au journal (SHA-256, nom, manifeste, étiquette, chunks, blocs)").ok();
    }
    let offscreen = o
        .tx_states
        .as_deref()
        .map(read_offscreen_index)
        .transpose()?;
    // Capture.
    let frames = crate::read_frames(&o.capture)?;
    let meta: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(o.capture.join("meta.json"))
            .map_err(|e| format!("meta.json : {e}"))?,
    )
    .map_err(|e| e.to_string())?;
    let (w, h) = (
        meta["width"].as_u64().ok_or("width")? as usize,
        meta["height"].as_u64().ok_or("height")? as usize,
    );
    let mut luma = crate::LumaReader {
        f: File::open(o.capture.join("luma.raw")).map_err(|e| format!("luma.raw : {e}"))?,
        plane: w * h,
    };
    let mixed = settings.program.is_some();
    // Une série de pistes par cellule du programme (ordre de première apparition), aux codes
    // affichés de cette cellule ; à un type, une seule série (comportement d'avant A5).
    let mut cells: Vec<CellRun> = Vec::new();
    for k in 0..reference.kinds() {
        let geo = Arc::clone(reference.geo_of(k));
        let cell_px = geo.format.cell_px;
        if cells.iter().any(|c| c.cell_px == cell_px) {
            continue;
        }
        let displayed: Vec<u8> = (0..reference.kinds())
            .map(|j| reference.geo_of(j).format)
            .filter(|g| g.cell_px == cell_px)
            .map(|g| g.code)
            .collect();
        let codes = build_codes(&o.codes, &displayed, geo.capacity.data_cells)?;
        let mut tracks = Vec::new();
        for cname in &o.calibs {
            let calib = crate::calibs()
                .into_iter()
                .find(|k| k.0 == cname)
                .map(|k| k.1)
                .ok_or("étalonnage")?;
            for (ci, cs) in codes.iter().enumerate() {
                let mut t = Track {
                    calib_name: cname.clone(),
                    calib,
                    code: ci,
                    cal: None,
                    states: 0,
                    ok: 0,
                    und: 0,
                    iter: 0,
                    clusters: Vec::new(),
                    decode_ms: 0.0,
                    gmi: Gmi::default(),
                    chain: (o.chain && cname == FROZEN_CALIB && cs.codec.is_some())
                        .then(ChainAcc::default),
                };
                t.cal = t.new_cal();
                tracks.push(t);
            }
        }
        for &code in &displayed {
            let dt = tracks
                .iter()
                .position(|t| t.calib_name == FROZEN_CALIB && codes[t.code].ff1_id == Some(code))
                .ok_or("piste du code affiché")?;
            if tracks[dt].chain.is_none() {
                // La comparaison au produit exige la chaîne réelle du code affiché.
                tracks[dt].chain = Some(ChainAcc::default());
            }
        }
        let g = geo.grid;
        let zone_of: Vec<u16> = g
            .data_cell_positions()
            .iter()
            .map(|&(cx, cy)| {
                let zx = (cx * o.zones.0 / g.cols.max(1)).min(o.zones.0 - 1);
                let zy = (cy * o.zones.1 / g.rows.max(1)).min(o.zones.1 - 1);
                (zy * o.zones.0 + zx) as u16
            })
            .collect();
        let frozen_cal = || {
            tracks
                .iter()
                .find(|t| t.calib_name == FROZEN_CALIB)
                .and_then(Track::new_cal)
        };
        let shared = if mixed { frozen_cal() } else { None };
        let (eq, positions, raw_cal) = match o.neighbor_eq {
            Some(cfg) => (
                Some(
                    NeighborEqualizer::new(cfg)
                        .ok_or("égaliseur à voisinage : réglages invalides")?,
                ),
                g.data_cell_positions(),
                frozen_cal(),
            ),
            None => (None, Vec::new(), None),
        };
        cells.push(CellRun {
            cell_px,
            codes,
            tracks,
            perm: geo.perm().to_vec(),
            zone_of,
            shared,
            eq,
            positions,
            raw_cal,
        });
    }
    let types: Vec<TypeAcc> = (0..reference.kinds())
        .map(|k| {
            let g = reference.geo_of(k).format;
            TypeAcc {
                label: reference.kind_label(k),
                cell_px: g.cell_px,
                code: g.code,
                ..TypeAcc::default()
            }
        })
        .collect();
    let label = if mixed {
        format!("ff1h-p{}-t{}", reference.kinds(), settings.hold)
    } else {
        format!("ff1-c{}-t{}", f.code, settings.hold)
    };
    let tcol_h = if mixed { ",type" } else { "" };
    // Colonne `egaliseur` : avec `--neighbor-eq` seulement (sorties d'avant l'option sinon).
    let (ecol_h, ecol) = if o.neighbor_eq.is_some() {
        (",egaliseur", ",oui")
    } else {
        ("", "")
    };
    let mut diag = Diag {
        cells,
        mixed,
        types,
        zones: o.zones,
        zone_acc: vec![(0, 0); (o.zones.0 * o.zones.1) as usize],
        tag: id.tag,
        force: o.force,
        pose: o.pose,
        states_type_mismatch: Vec::new(),
        seq_csv: String::from("pose,etat,couche,blocs_emis,blocs_decodes\n"),
        journal: journal.clone(),
        offscreen,
        last_epoch: None,
        reset_pending: false,
        mi_state: MiHistogram::new(2, 64, -0.5, 1.5),
        mi_obs: MiHistogram::new(2, 64, -0.5, 1.5),
        states_seen: 0,
        states_foreign: 0,
        states_outside: 0,
        outside_counters: Vec::new(),
        states_eval: 0,
        states_incoherent: Vec::new(),
        counters_eval: BTreeSet::new(),
        sha_mismatch: 0,
        sha_checked: 0,
        counts_mismatch: 0,
        counts_checked: 0,
        padding_mismatch: 0,
        padding_checked: 0,
        cells_obs: 0,
        cells_err: 0,
        pilots_obs: 0,
        pilots_err: 0,
        incoherent_cells: [0; 4],
        ones: (0, 0),
        obs_total: 0,
        obs_misidentified: 0,
        obs_doubtful: 0,
        agree: Agreement::default(),
        dur_tx_s: 0.0,
        dur_tx_missing: 0,
        states_csv: format!(
            "compteur,rang,epoque,tour,fenetre,session_conforme,coherent,images,observations,\
             cellules_observees,cellules,cellules_2obs_plus,erreurs,ber_dur,pilotes_observes,\
             pilotes_erreurs,ber_pilotes,bourrage_ecarts,mi_etat_bits,gmi_affiche_bits,\
             sha256_regenere,sha256_conforme,composition_conforme,journal_rafraichissements,\
             journal_prolonge,produit_blocs,produit_decodes,produit_non_convergents,produit_crc_faux,\
             produit_effaces,produit_entete_rejete,coset_affiche_corrects,reel_affiche_corrects,\
             produit_rejeu_concordants{tcol_h}{ecol_h}\n",
        ),
        obs_csv: format!(
            "image,compteur,epoque,cellules_valides,erreurs,ber_attribue,ber_precedent,ber_suivant,\
             oracle_decalage,pilotes_valides,pilotes_erreurs,ber_pilotes,rangees_propres,\
             identite_douteuse{tcol_h}\n",
        ),
        zones_states_csv: format!("compteur,zx,zy,cellules_observees,erreurs{ecol_h}\n"),
        state_obs_csv: format!(
            "cond,label,state,visit,first_frame,last_frame,frames,observations,obs_clean_row_fraction,\
             obs_complete95,rows,clean_rows_union,cells_observed,cells_displayed,cells_2plus_obs,\
             pilots_observed,pilots_displayed,bit_errors,ber_hard{tcol_h}{ecol_h}\n",
        ),
        state_codes_csv: format!(
            "cond,label,state,visit,first_frame,combine,calib,sweep,perm,decoder,code,n,k,blocks,\
             blocks_ok,undetected,iter_sum,iter_max{tcol_h}{ecol_h}\n",
        ),
        compare_csv: format!(
            "compteur,epoque,compare,blocs,produit_decodes,produit_non_convergents,produit_crc_faux,\
             produit_effaces,produit_entete_rejete,produit_charges_fausses,reel_corrects,\
             reel_charges_fausses,reel_non_convergents,reel_crc_faux,reel_effaces,reel_ecarts_blocs,\
             coset_corrects,coset_mots_faux,coset_seulement,produit_seulement,produit_references,\
             rejeu_references,etalonnage_identique,statut{tcol_h}{ecol_h}\n",
        ),
        frame_obs: BTreeMap::new(),
        product_by_counter: BTreeMap::new(),
        eval_ms: 0.0,
        cond: u16::from(f.code),
        label: label.clone(),
        hz: settings.refresh_hz,
        ecol,
        eq_identity: (0, 0),
        eq_states: 0,
        eq_discarded: 0,
    };
    writeln!(
        summary,
        "codes rejoués : {} ; étalonnages : {} ; chaîne BlockCodec {} ; zones {}×{}",
        diag.cells
            .iter()
            .map(|cr| {
                let l = cr
                    .codes
                    .iter()
                    .map(|c| match c.ff1_id {
                        Some(i) => format!("{}={}", i, c.name),
                        None => c.name.clone(),
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                if mixed {
                    format!("cellule {} px : {l}", cr.cell_px)
                } else {
                    l
                }
            })
            .collect::<Vec<_>>()
            .join(" ; "),
        o.calibs.join(","),
        if o.chain {
            "réelle (code affiché) et coset (autres codes FF1)"
        } else {
            "réelle, code affiché seulement (--chain-coset pour les autres)"
        },
        o.zones.0,
        o.zones.1
    )
    .ok();
    if let Some(n) = o.neighbor_eq {
        writeln!(
            summary,
            "égaliseur à voisinage : ACTIVÉ (--neighbor-eq ; récepteur du produit configuré comme \
             par vorqalux-lab fast-decode --neighbor-eq, zones {} × {}, fenêtre {} ; le même égaliseur, \
             un par cellule, précède tous les étalonnages du rejeu : GMI, rejeu en coset, chaîne \
             BlockCodec et mesures de l'état portent sur les valeurs égalisées, celles que voit le \
             décodeur LDPC ; observations et cohérence de la référence sur les valeurs brutes ; \
             GMI sans égaliseur publiée à côté, pour information, gmi_sans_egaliseur_bits de \
             types_rejeu.csv)",
            n.rx, n.ry, n.window
        )
        .ok();
    }

    if let Some(p) = o.ruler_purity {
        writeln!(
            summary,
            "pureté des règles latérales : {p} (--ruler-purity, RECHERCHE ; défaut {}) ; front du \
             récepteur du produit, donc observations, états, rejeu et comparaison",
            FF1_RULER_PURITY
        )
        .ok();
    }

    // Récepteur du produit.
    let mut front = Ff1ReceiverConfig::default().front;
    if let Some(p) = o.ruler_purity {
        front.purity = p;
    }
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig {
        front,
        codes: codes_set,
        neighbor_eq: o.neighbor_eq,
        ..Ff1ReceiverConfig::default()
    });
    rx.keep_observations(true);
    let mut fcsv = String::from(
        "rang,index,ts_ns,dropped_before,verrouillee,marqueurs,echelle,rms_px,bandeau_haut,\
         bandeau_bas,etiquette_session,nouvelle_epoque,epoque,identifiee_par_precedente,\
         rangees_propres,etats_attribues,etats_clos,front_ms,observations_ber\n",
    );
    let mut frows: Vec<(u64, String)> = Vec::new();
    let (mut n_frames, mut n_locked, mut n_banner, mut n_locked_nob, mut n_nob_obs) =
        (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut front_ms = 0.0;
    let mut buf = Vec::new();
    let mut stopped_early = false;
    for (rank, rec) in frames.iter().enumerate() {
        let rank = rank as u64;
        if rank < o.frames.0 || rank >= o.frames.1 {
            continue;
        }
        luma.read(rec, &mut buf)?;
        let input = FrameInput {
            index: rec.index,
            ts: rec.ts,
            dropped_before: rec.dropped.unwrap_or(0),
            luma: &buf,
            width: w,
            height: h,
        };
        let t = Instant::now();
        let step = rx.push_frame(&input);
        let fms = t.elapsed().as_secs_f64() * 1e3;
        front_ms += fms;
        n_frames += 1;
        let fr = &step.frame;
        let has_banner = fr.headers.iter().any(Option::is_some);
        n_locked += u64::from(fr.locked);
        n_banner += u64::from(has_banner);
        n_locked_nob += u64::from(fr.locked && !has_banner);
        n_nob_obs += u64::from(!has_banner && !step.observed.is_empty());
        frows.push((
            rec.index,
            format!(
                "{rank},{},{},{},{},{},{:.5},{:.3},{},{},{},{},{},{},{:.4},{},{},{:.1}",
                rec.index,
                rec.ts.map_or(String::new(), |x| x.to_string()),
                rec.dropped.unwrap_or(0),
                u8::from(fr.locked),
                fr.markers,
                fr.scale,
                fr.rms_px,
                banner(fr.headers[0], fr.banner_errors[0]),
                banner(fr.headers[1], fr.banner_errors[1]),
                step.session.map_or(String::new(), |s| hex(&s.tag)),
                u8::from(step.report.new_epoch),
                step.report.epoch,
                u8::from(fr.identified_by_previous),
                fr.clean_row_fraction,
                step.observed
                    .iter()
                    .map(|(c, n)| format!("{c}:{n}"))
                    .collect::<Vec<_>>()
                    .join(";"),
                step.states.len(),
                fms
            ),
        ));
        let groups = rx.take_observations();
        if groups.len() != step.states.len() {
            return Err("observations gardées et états décodés désalignés".into());
        }
        for (gr, d) in groups.into_iter().zip(&step.states) {
            diag.state(gr, d, &mut reference)?;
        }
        let judged = diag.states_eval as usize + diag.states_incoherent.len();
        if !o.force
            && judged >= EARLY_STOP_STATES
            && diag.states_incoherent.len() * 10 >= judged * 9
        {
            stopped_early = true;
            break;
        }
        if n_frames % 100 == 0 {
            eprintln!(
                "images {n_frames} ; états évalués {} ; incohérents {} ; {:.0} s",
                diag.states_eval,
                diag.states_incoherent.len(),
                t_all.elapsed().as_secs_f64()
            );
        }
    }
    if !stopped_early {
        let flushed = rx.flush();
        let groups = rx.take_observations();
        if groups.len() != flushed.len() {
            return Err("observations gardées et états décodés désalignés (fin)".into());
        }
        for (gr, d) in groups.into_iter().zip(&flushed) {
            diag.state(gr, d, &mut reference)?;
        }
    }
    let regen_s = reference.regen_ms / 1e3;
    for (idx, row) in &frows {
        let obs = diag
            .frame_obs
            .get(idx)
            .map(|v| v.join(";"))
            .unwrap_or_default();
        writeln!(fcsv, "{row},{obs}").ok();
    }
    write(&o.out, "frames.csv", &fcsv)?;
    write(&o.out, "observations.csv", &diag.obs_csv)?;
    write(&o.out, "states.csv", &diag.states_csv)?;
    write(&o.out, "zones_etats.csv", &diag.zones_states_csv)?;
    write(&o.out, "produit_rejeu.csv", &diag.compare_csv)?;
    // Référence régénérée.
    let mut rcsv = format!(
        "rang,compteur,tour,fenetre,blocs_manifeste,blocs_donnees,blocs_rattrapage,blocs_bourrage,\
         symboles,sha256,journal_etat,journal_sha256_conforme,journal_composition_conforme,\
         hors_ecran_sha256_conforme,controle_flux{tcol_h}\n",
    );
    for rs in reference.generated() {
        let js = journal.as_ref().and_then(|j| j.states.get(&rs.counter));
        let sj = js
            .and_then(|s| s.sha256.as_ref())
            .map_or("-".into(), |s| u8::from(*s == rs.sha256).to_string());
        let cj = js
            .and_then(|s| s.counts)
            .map_or("-".into(), |k| u8::from(k == rs.counts).to_string());
        let so = diag
            .offscreen
            .as_ref()
            .and_then(|m| m.get(&rs.counter))
            .map_or("-".into(), |s| u8::from(*s == rs.sha256).to_string());
        writeln!(
            rcsv,
            "{},{},{},{},{},{},{},{},{},{},{},{sj},{cj},{so},{}{}",
            rs.seq,
            rs.counter,
            rs.tour,
            rs.window,
            rs.counts[0],
            rs.counts[1],
            rs.counts[2],
            rs.counts[3],
            rs.counts[4],
            rs.sha256,
            u8::from(js.is_some()),
            rs.stream_check
                .map_or("-".into(), |b| u8::from(b).to_string()),
            if mixed {
                format!(",{}", reference.kind_label(rs.kind))
            } else {
                String::new()
            }
        )
        .ok();
    }
    write(&o.out, "reference.csv", &rcsv)?;
    let stream_checks: Vec<bool> = reference
        .generated()
        .filter_map(|r| r.stream_check)
        .collect();
    // Bilan.
    writeln!(
        summary,
        "capture : {} images lues (plage {}), verrouillées {}, avec au moins un bandeau lu {} \
         ({:.2} %), verrouillées sans bandeau {}, images sans bandeau mais avec observation \
         (identité prédite par le front) {}",
        n_frames,
        match o.frames {
            (0, u64::MAX) => "toutes".to_string(),
            (a, u64::MAX) => format!("rangs {a}.."),
            (a, b) => format!("rangs {a}..{b}"),
        },
        n_locked,
        n_banner,
        100.0 * ratio(n_banner, n_frames),
        n_locked_nob,
        n_nob_obs
    )
    .ok();
    writeln!(
        summary,
        "états décodés par le produit : {} ; d'une autre session (non évalués) {} ; hors de \
         l'émission régénérée {} ; évalués {} ; incohérents (données ≠ référence, pilotes lus) {}{}",
        diag.states_seen,
        diag.states_foreign,
        diag.states_outside,
        diag.states_eval,
        diag.states_incoherent.len(),
        if stopped_early {
            " ; ARRÊT ANTICIPÉ (presque tous les états incohérents)"
        } else {
            ""
        }
    )
    .ok();
    if mixed {
        writeln!(
            summary,
            "états décodés par le produit sous un autre type que celui de la référence (non \
             évalués) : {}",
            diag.states_type_mismatch.len()
        )
        .ok();
    }
    if !diag.states_incoherent.is_empty() {
        let l: Vec<String> = diag
            .states_incoherent
            .iter()
            .take(20)
            .map(u32::to_string)
            .collect();
        writeln!(
            summary,
            "compteurs incohérents (20 premiers) : {}",
            l.join(", ")
        )
        .ok();
    }
    // Plages des compteurs : filmés hors de l'émission régénérée, et émission journalisée.
    let journal_range = {
        let c0 = settings.initial_counter;
        match journal
            .as_ref()
            .and_then(|j| j.states.values().map(|s| s.seq).max())
        {
            Some(last) => format!(
                "{c0} à {} (rangs 0 à {last}, compteur initial de la ligne start)",
                c0.wrapping_add(last as u32)
            ),
            None => format!("à partir de {c0} (compteur initial ; pas de ligne state)"),
        }
    };
    let outside_range = match (
        diag.outside_counters.iter().min(),
        diag.outside_counters.iter().max(),
    ) {
        (Some(a), Some(b)) => format!("{a} à {b}"),
        _ => "-".into(),
    };
    if !diag.outside_counters.is_empty() {
        writeln!(
            summary,
            "compteurs filmés HORS de l'émission régénérée : {} états, compteurs {outside_range} ; \
             émission journalisée : {journal_range} (journal d'une autre émission du même fichier, \
             ou journal tronqué ?)",
            diag.outside_counters.len()
        )
        .ok();
    }
    writeln!(
        summary,
        "référence : {} états régénérés en {:.1} s ; contrôle flux ↔ image {} / {} ; pixels de \
         cellule ni noirs ni blancs {} ; bourrage relu = générateur : {} écarts sur {} bits ; \
         empreintes SHA-256 comparées {} (écarts {}) ; compositions comparées au journal {} \
         (écarts {})",
        reference.generated().count(),
        regen_s,
        stream_checks.iter().filter(|&&b| b).count(),
        stream_checks.len(),
        reference.odd_pixels,
        diag.padding_mismatch,
        diag.padding_checked,
        diag.sha_checked,
        diag.sha_mismatch,
        diag.counts_checked,
        diag.counts_mismatch
    )
    .ok();
    let (mi_s, mi_o) = (
        diag.mi_state.mutual_information().1,
        diag.mi_obs.mutual_information().1,
    );
    writeln!(
        summary,
        "canal (états cohérents) : erreur dure {:.4e} ({} / {} cellules, moyenne des observations), \
         pilotes {:.4e} ({} / {}) ; information mutuelle Miller-Madow (labo, 2 × 64 cases sur \
         [−0,5 ; 1,5]) {:.4} bit/cellule sur la moyenne, {:.4} sur les observations isolées ; \
         observations {} dont {} plus proches d'un état voisin (oracle d'identité par la vérité) \
         et {} d'identité douteuse (> 30 % d'erreur dure sans voisin c ± 1 plus proche : état \
         plus éloigné, image à cheval ou canal très mauvais)",
        ratio(diag.cells_err, diag.cells_obs),
        diag.cells_err,
        diag.cells_obs,
        ratio(diag.pilots_err, diag.pilots_obs),
        diag.pilots_err,
        diag.pilots_obs,
        mi_s,
        mi_o,
        diag.obs_total,
        diag.obs_misidentified,
        diag.obs_doubtful
    )
    .ok();
    let ic = diag.incoherent_cells;
    writeln!(
        summary,
        "bits affichés (cellules de données, états cohérents) : {:.5} de 1 sur {} (brouillage \
         et bourrage pseudo-aléatoires : équilibre attendu à 0,5)",
        ratio(diag.ones.0, diag.ones.1),
        diag.ones.1
    )
    .ok();
    if !diag.states_incoherent.is_empty() {
        writeln!(
            summary,
            "états incohérents : erreur dure contre la référence {:.4e} ({} / {} cellules), \
             pilotes {:.4e} ({} / {}) - ≈ 0,5 sur les données avec des pilotes lus : les bits \
             régénérés ne sont pas ceux affichés",
            ratio(ic[1], ic[0]),
            ic[1],
            ic[0],
            ratio(ic[3], ic[2]),
            ic[3],
            ic[2]
        )
        .ok();
    }
    // Carte des zones.
    let mut zcsv = format!("zx,zy,cellules_observees,erreurs,ber{ecol_h}\n");
    let mut zmap = String::from("carte de l'erreur dure par zone (‰, ligne = zone verticale) :\n");
    for zy in 0..o.zones.1 {
        let mut line = String::from("  ");
        for zx in 0..o.zones.0 {
            let (n, e) = diag.zone_acc[(zy * o.zones.0 + zx) as usize];
            writeln!(zcsv, "{zx},{zy},{n},{e},{:.6e}{ecol}", ratio(e, n)).ok();
            write!(line, "{:>8.3}", 1000.0 * ratio(e, n)).ok();
        }
        zmap.push_str(&line);
        zmap.push('\n');
    }
    write(&o.out, "zones.csv", &zcsv)?;
    summary.push_str(&zmap);
    // Produit contre rejeu.
    let a = diag.agree;
    writeln!(
        summary,
        "produit contre rejeu (code affiché {}, états comparés {}) : états en désaccord {} ; \
         blocs différents rejeu réel / produit {} ; rejeu coset / produit {} ; étalonnages \
         différents {} ; charges décodées par le produit différentes de celles de l'émetteur {} \
         (états : chaîne différente {}, seul le rejeu en coset différent {})",
        if mixed {
            "de chaque état".to_string()
        } else {
            f.code.to_string()
        },
        a.states,
        a.states_disagree,
        a.real_block_diff,
        a.coset_block_diff,
        a.calib_diff,
        a.product_wrong_payload,
        a.states_disagree_chain,
        a.states_disagree_coset_only
    )
    .ok();
    // Par type (session mêlée : un type par ligne ; à un type, une ligne).
    // `--neighbor-eq` : GMI sans égaliseur à côté (pour information), puis la colonne
    // `egaliseur`.
    let eq_on = o.neighbor_eq.is_some();
    let mut tcsv = format!(
        "type,cellule,code,etats_evalues,blocs_affiches,produit_decodes,produit_pertes_pct,\
         reel_corrects,coset_corrects,gmi_bits,cellules_gmi{}{ecol_h}\n",
        if eq_on {
            ",gmi_sans_egaliseur_bits,gmi_cellules_codees_bits,cellules_codees_gmi"
        } else {
            ""
        }
    );
    for t in &diag.types {
        let g = t.gmi.result();
        let raw = if eq_on {
            format!(
                ",{:.6},{:.6},{}",
                t.gmi_raw.result().gmi,
                t.gmi_coded.result().gmi,
                t.gmi_coded.n
            )
        } else {
            String::new()
        };
        writeln!(
            tcsv,
            "{},{},{},{},{},{},{:.4},{},{},{:.6},{}{raw}{ecol}",
            t.label,
            t.cell_px,
            t.code,
            t.states,
            t.blocks,
            t.product_decoded,
            100.0 * (1.0 - ratio(t.product_decoded, t.blocks)),
            t.real_ok,
            t.coset_ok,
            g.gmi,
            t.gmi.n
        )
        .ok();
        if mixed {
            writeln!(
                summary,
                "  type {:<6} états évalués {:>6} blocs {:>8} décodés par le produit {:>8} \
                 ({:.3} % perdus) ; rejeu réel {} ; coset {} ; GMI {:.4}{}",
                t.label,
                t.states,
                t.blocks,
                t.product_decoded,
                100.0 * (1.0 - ratio(t.product_decoded, t.blocks)),
                t.real_ok,
                t.coset_ok,
                g.gmi,
                if eq_on {
                    format!(
                        " (égaliseur ; sans égaliseur {:.4})",
                        t.gmi_raw.result().gmi
                    )
                } else {
                    String::new()
                }
            )
            .ok();
        }
    }
    if eq_on {
        writeln!(
            summary,
            "égaliseur : {} états égalisés ; zones laissées à l'identité {} sur {} (zone × état, \
             {:.2} %) ; états retirés de la fenêtre (accord des références sous 75 %) {}{}",
            diag.eq_states,
            diag.eq_identity.0,
            diag.eq_identity.1,
            100.0 * ratio(diag.eq_identity.0, diag.eq_identity.1),
            diag.eq_discarded,
            if mixed {
                String::new()
            } else {
                diag.types.first().map_or(String::new(), |t| {
                    format!(
                        " ; GMI du code affiché {:.4} avec égaliseur, {:.4} sans",
                        t.gmi.result().gmi,
                        t.gmi_raw.result().gmi
                    )
                })
            }
        )
        .ok();
    }
    // Rejeu au mot nul du code affiché : mesure du biais (sans effet sur le code de retour).
    for t in diag.types.iter().filter(|t| t.nul_states > 0) {
        writeln!(
            summary,
            "  rejeu au mot nul du code affiché (mesure du biais, sans effet sur le code de \
             retour) : type {} : corrects {} ; mots faux {} ; produit seulement {} ; coset \
             seulement {} ; états en écart {}",
            t.label,
            t.nul_ok,
            t.nul_wrong,
            t.nul_product_only,
            t.nul_coset_only,
            t.nul_states_disagree
        )
        .ok();
    }
    write(&o.out, "types_rejeu.csv", &tcsv)?;
    write(&o.out, "suite_blocs.csv", &diag.seq_csv)?;
    // fast-decode (facultatif).
    let mut fd_note = serde_json::Value::Null;
    // États en commun avec le rapport `--fast-decode` dont les décomptes diffèrent (0 sans
    // l'option), publié dans `agreement.fast_decode_differ`.
    let mut fd_gap = 0u64;
    // Avec `--fast-decode`, la chaîne n'est PAS attestée par le rapport comparé (codes 7 et 8
    // interdits) si aucun état n'est en commun, si un état en commun diffère, ou si, avec
    // `--neighbor-eq`, le rapport comparé n'a pas `neighbor_eq` = vrai ; raisons pour le verdict.
    let mut fd_unattested = false;
    let mut fd_reasons: Vec<String> = Vec::new();
    if let Some(dir) = &o.fast_decode {
        let fd = read_fast_decode(dir)?;
        let (mut cmp, mut same) = (0u64, 0u64);
        let mut diffs = Vec::new();
        for (c, v) in &diag.product_by_counter {
            if let Some(x) = fd.get(c) {
                cmp += 1;
                if x == v {
                    same += 1;
                } else if diffs.len() < 10 {
                    diffs.push(format!("{c}: fast-decode {x:?} / ici {v:?}"));
                }
            }
        }
        writeln!(
            summary,
            "fast-decode ({}) : {} états de etats.csv, {} en commun, {} identiques (décodés, non \
             convergents, CRC faux, effacés, en-tête rejeté){}",
            dir.display(),
            fd.len(),
            cmp,
            same,
            if diffs.is_empty() {
                String::new()
            } else {
                format!(" ; écarts : {}", diffs.join(" | "))
            }
        )
        .ok();
        fd_note =
            serde_json::json!({"compared": cmp, "identical": same, "fast_decode_states": fd.len()});
        fd_gap = cmp - same;
        let mut theirs_eq = None;
        if eq_on {
            // Configuration du rapport comparé (champ `neighbor_eq` de summary.json).
            let theirs = std::fs::read_to_string(dir.join("summary.json"))
                .ok()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                .and_then(|v| v["neighbor_eq"].as_bool());
            fd_note["neighbor_eq"] = serde_json::json!(theirs);
            // Rapport comparé (le bilan de la séance G exige celui du verdict, `dec_eq/rapport`).
            fd_note["rapport"] = serde_json::json!(dir.display().to_string().replace('\\', "/"));
            if theirs != Some(true) {
                writeln!(
                    summary,
                    "ATTENTION : le rapport fast-decode comparé n'a pas été produit avec \
                     --neighbor-eq (summary.json → neighbor_eq : {}) ; la comparaison porte sur \
                     deux configurations différentes",
                    theirs.map_or("absent".into(), |b| b.to_string())
                )
                .ok();
            }
            theirs_eq = theirs;
        }
        // Seuil de pureté du rapport comparé (`summary.json` → `ruler_purity`, absent au
        // défaut). Champ et contrôle écrits seulement si l'un des deux seuils n'est pas le
        // défaut (sorties d'avant l'option sinon).
        let theirs_purity = std::fs::read_to_string(dir.join("summary.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| v["ruler_purity"].as_f64())
            .map(|x| x as f32);
        let purity_differs = theirs_purity.map(f32::to_bits) != o.ruler_purity.map(f32::to_bits);
        if o.ruler_purity.is_some() || theirs_purity.is_some() {
            fd_note["ruler_purity"] = serde_json::json!(theirs_purity.map(json_f32));
        }
        if purity_differs {
            writeln!(
                summary,
                "ATTENTION : le rapport fast-decode comparé n'a pas le même seuil de pureté \
                 (summary.json → ruler_purity : {} ; ici : {}) ; la comparaison porte sur deux \
                 configurations différentes",
                theirs_purity.map_or("absent (défaut)".into(), |p| p.to_string()),
                o.ruler_purity
                    .map_or("défaut".into(), |p: f32| p.to_string())
            )
            .ok();
            fd_reasons.push(
                "le rapport fast-decode comparé n'a pas le même seuil de pureté (--ruler-purity)"
                    .into(),
            );
        }
        fd_unattested =
            cmp == 0 || cmp != same || (eq_on && theirs_eq != Some(true)) || purity_differs;
        if cmp == 0 {
            fd_reasons.push("aucun état en commun avec le rapport fast-decode".to_string());
        }
        if cmp != same {
            fd_reasons.push(format!(
                "le produit rejoué diffère du rapport fast-decode sur {fd_gap} état{}",
                if fd_gap > 1 { "s" } else { "" }
            ));
        }
        if eq_on && theirs_eq != Some(true) {
            fd_reasons.push(
                "le rapport fast-decode comparé n'a pas été produit avec --neighbor-eq".into(),
            );
        }
    }
    // Verdict.
    let judged = diag.states_eval + diag.states_incoherent.len() as u64;
    let extra = serde_json::json!({
        "displayed_code": f.code,
        "program": settings.program.as_ref().map(ToString::to_string),
        "types": diag.types.iter().map(|t| serde_json::json!({
            "type": t.label, "states": t.states, "blocks": t.blocks,
            "product_decoded": t.product_decoded, "coset_ok": t.coset_ok,
            "gmi_bits": t.gmi.result().gmi,
            "coset_only_blocks": t.coset_only_blocks,
            "product_only_blocks": t.product_only_blocks,
            "states_disagree_coset_only": t.states_disagree_coset_only,
            "coset_mot_nul_corrects": (t.nul_states > 0).then_some(t.nul_ok),
            "coset_mot_nul_mots_faux": (t.nul_states > 0).then_some(t.nul_wrong),
            "produit_seulement_mot_nul": (t.nul_states > 0).then_some(t.nul_product_only),
            "coset_seulement_mot_nul": (t.nul_states > 0).then_some(t.nul_coset_only),
            "etats_ecart_mot_nul": (t.nul_states > 0).then_some(t.nul_states_disagree),
        })).collect::<Vec<_>>(),
        "states_type_mismatch": diag.states_type_mismatch.len(),
        "label": label,
        "frames": n_frames,
        "frames_locked": n_locked,
        "frames_banner": n_banner,
        "states_product": diag.states_seen,
        "states_foreign": diag.states_foreign,
        "states_outside": diag.states_outside,
        "states_evaluated": diag.states_eval,
        "states_incoherent": diag.states_incoherent.len(),
        "ber_hard": ratio(diag.cells_err, diag.cells_obs),
        "ber_pilots": ratio(diag.pilots_err, diag.pilots_obs),
        "ber_incoherent_states": ratio(ic[1], ic[0]),
        "displayed_ones_fraction": ratio(diag.ones.0, diag.ones.1),
        "ber_pilots_incoherent_states": ratio(ic[3], ic[2]),
        "mi_state_bits": mi_s,
        "mi_obs_bits": mi_o,
        "sha_checked": diag.sha_checked,
        "sha_mismatch": diag.sha_mismatch,
        "counts_mismatch": diag.counts_mismatch,
        "agreement": {"states": a.states, "states_disagree": a.states_disagree,
            "states_disagree_chain": a.states_disagree_chain,
            "states_disagree_coset_only": a.states_disagree_coset_only,
            "fast_decode_differ": fd_gap,
            "real_block_diff": a.real_block_diff, "coset_block_diff": a.coset_block_diff,
            "calib_diff": a.calib_diff, "product_wrong_payload": a.product_wrong_payload},
        "fast_decode": fd_note,
        "early_stop": stopped_early,
        "incoherent_counters": diag.states_incoherent.iter().take(100).collect::<Vec<_>>(),
        "outside_counters_range": outside_range,
        "journal_counters_range": journal_range,
        "frames_without_banner_with_obs": n_nob_obs,
        "obs_total": diag.obs_total,
        "obs_closer_to_neighbour": diag.obs_misidentified,
        "obs_doubtful_identity": diag.obs_doubtful,
    });
    // `--neighbor-eq` : champs absents sans l'option (verdict.json d'avant l'option).
    let mut extra = extra;
    if let Some(n) = o.neighbor_eq {
        extra["egaliseur"] = serde_json::json!("oui");
        extra["neighbor_eq"] = serde_json::json!({
            "config": "vorqalux-lab fast-decode --neighbor-eq (NeighborEqConfig::default)",
            "zones": format!("{}x{}", n.rx, n.ry),
            "window": n.window,
            "learn_every": n.learn_every,
            "apply_f32": n.apply_f32,
            "states_equalized": diag.eq_states,
            "identity_zone_states": diag.eq_identity.0,
            "zone_states": diag.eq_identity.1,
            "states_discarded_from_window": diag.eq_discarded,
        });
        if let Some(arr) = extra["types"].as_array_mut() {
            for (v, t) in arr.iter_mut().zip(&diag.types) {
                v["gmi_sans_egaliseur_bits"] = serde_json::json!(t.gmi_raw.result().gmi);
                v["gmi_cellules_codees_bits"] = serde_json::json!(t.gmi_coded.result().gmi);
            }
        }
    }
    // `--ruler-purity` autre que le défaut : champ absent sinon (verdict.json d'avant l'option).
    // Écrit par l'écriture décimale la plus courte du `f32` (0.7, et non 0.699999988…).
    if let Some(p) = o.ruler_purity {
        extra["ruler_purity"] = serde_json::json!(json_f32(p));
    }
    let mut reasons: Vec<&str> = Vec::new();
    let outside = diag.states_outside;
    if outside > 0 && outside > judged {
        writeln!(
            summary,
            "la plupart des états filmés de cette étiquette ont des compteurs HORS de l'émission \
             journalisée ({outside} hors, {judged} jugés) : journal d'une autre émission du même \
             fichier (autre rafale ?) ; comparer les plages de compteurs ci-dessus"
        )
        .ok();
        reasons.push("compteurs filmés hors de l'émission journalisée");
    }
    if judged == 0 && outside == 0 && diag.states_foreign > 0 {
        writeln!(
            summary,
            "aucun état filmé ne porte l'étiquette de l'émission journalisée ({} états d'une autre \
             session) : capture d'une autre émission (autre fichier, autre rafale ?)",
            diag.states_foreign
        )
        .ok();
        reasons.push("étiquette");
    }
    if judged > 0 && diag.states_incoherent.len() as u64 * 2 >= judged {
        writeln!(
            summary,
            "les données filmées ne correspondent pas aux bits régénérés alors que les pilotes \
             sont lus : mauvais fichier, mauvais réglage ou mauvais compteur initial"
        )
        .ok();
        reasons.push("données");
    }
    if diag.sha_mismatch > 0 || diag.counts_mismatch > 0 {
        writeln!(
            summary,
            "empreintes SHA-256 ou composition des états régénérés différentes de celles de \
             l'émetteur : la référence n'est pas l'émission filmée"
        )
        .ok();
        reasons.push("empreintes");
    }
    if stream_checks.iter().any(|b| !b) || reference.odd_pixels > 0 || diag.padding_mismatch > 0 {
        writeln!(
            summary,
            "relecture des bits régénérés en défaut (flux ↔ image, pixels, bourrage) : défaut de l'outil"
        )
        .ok();
        reasons.push("relecture");
    }
    if !reasons.is_empty() {
        writeln!(summary, "aucun tableau de rejeu écrit").ok();
        let v = format!("RÉFÉRENCE INCOHÉRENTE ({})", reasons.join(", "));
        return finish(&mut summary, &v, 3, extra);
    }
    if judged == 0 {
        return finish(&mut summary, "AUCUN ÉTAT DE L'ÉMISSION ÉVALUÉ", 5, extra);
    }
    // Tableaux de rejeu (format du mode run).
    let states_n = diag.states_eval;
    let dur_format = states_n as f64 / settings.states_per_s();
    let dur_tx = if diag.dur_tx_missing == 0 {
        diag.dur_tx_s
    } else {
        f64::NAN
    };
    let mut bcsv = format!(
        "cond,label,combine,calib,sweep,perm,code,n,k,decoder,states,blocks_displayed,\
         blocks_evaluated,blocks_ok,undetected,iter_mean,bler,utile_kio_s,utile_lo_states_kio_s,\
         utile_hi_states_kio_s,m_eff,duration_format_s,duration_tx_s,utile_tx_kio_s,\
         utile_lo_states_tx_kio_s,decode_ms,lab_blocks_ok_gauss_etat{tcol_h}{ecol_h}\n",
    );
    let mut gcsv = format!(
        "cond,label,combine,calib,code,states,cells_observed,gmi_bits,s_opt,gmi_opt_bits{tcol_h}{ecol_h}\n",
    );
    let mut ff1csv = format!(
        "cond,label,code_id,code,states,blocks_evaluated,blocks_ok,wrong_payload,not_converged,\
         crc_mismatch,erased,mean_iterations,total_ms,decode_ms,chain{tcol_h}{ecol_h}\n",
    );
    // Référence partiellement incohérente : quelques états incohérents ou hors de l'émission
    // (moins de la moitié) ; les tableaux sont écrits SANS eux, et cela se lit partout.
    let n_inc = diag.states_incoherent.len() as u64 + diag.states_type_mismatch.len() as u64;
    let partial = n_inc > 0 || outside > 0;
    let excluded = if partial {
        format!(
            " ; EXCLUS, non évalués (référence) : {n_inc} états incohérents, {outside} états hors \
             de l'émission journalisée - pertes calculées SANS eux"
        )
    } else {
        String::new()
    };
    writeln!(
        summary,
        "rejeu en coset (états cohérents {}, durée au format {:.3} s, au journal {:.3} s{excluded}) :",
        states_n, dur_format, dur_tx
    )
    .ok();
    for (cr, t) in diag
        .cells
        .iter()
        .flat_map(|cr| cr.tracks.iter().map(move |t| (cr, t)))
    {
        let cs = &cr.codes[t.code];
        let tcol = if mixed {
            format!(",{}", cr.track_type(t))
        } else {
            String::new()
        };
        let disp = t.states * cs.blocks as u64;
        let frac = ratio(t.ok, disp);
        let (lo, hi, m_eff) = states_wilson95(&t.clusters);
        let kb = cs.k as f64;
        let kio = |fr: f64, d: f64| fr * disp as f64 * kb / 8.0 / d / 1024.0;
        writeln!(
            bcsv,
            "{},{},moyenne,{},0,ff1,\"{}\",{},{},entier_lot16,{},{disp},{disp},{},{},{:.3},{:.6},{:.2},{:.2},{:.2},{:.2},{:.6},{:.6},{:.2},{:.2},{:.1},{tcol}{ecol}",
            diag.cond,
            label,
            t.calib_name,
            cs.name,
            cs.n,
            cs.k,
            t.states,
            t.ok,
            t.und,
            ratio(t.iter, disp),
            1.0 - frac,
            kio(frac, dur_format),
            kio(lo, dur_format),
            kio(hi, dur_format),
            m_eff,
            dur_format,
            dur_tx,
            kio(frac, dur_tx),
            kio(lo, dur_tx),
            t.decode_ms
        )
        .ok();
        let gr = t.gmi.result();
        writeln!(
            gcsv,
            "{},{},moyenne,{},\"{}\",{},{},{:.6},{:.4},{:.6}{tcol}{ecol}",
            diag.cond,
            label,
            t.calib_name,
            cs.name,
            t.states,
            t.gmi.n,
            gr.gmi,
            gr.s_opt,
            gr.gmi_opt
        )
        .ok();
        writeln!(
            summary,
            "  {}{:<14} {:<18}{} blocs {:>7} corrects {:>7} perdus {:>9.5} % mots faux {} GMI {:.4}",
            if mixed {
                format!("c{:<2} ", cr.cell_px)
            } else {
                String::new()
            },
            t.calib_name,
            cs.name,
            cs.ff1_id.map_or("     ".into(), |i| format!(" id {i}")),
            disp,
            t.ok,
            100.0 * (1.0 - frac),
            t.und,
            gr.gmi
        )
        .ok();
        if let Some(acc) = &t.chain {
            writeln!(
                ff1csv,
                "{},{},{},\"{}\",{},{},{},{},{},{},{},{:.2},{:.1},{:.1},{}{tcol}{ecol}",
                diag.cond,
                label,
                cs.ff1_id.unwrap_or(0),
                cs.name,
                acc.states,
                acc.eval,
                acc.ok,
                acc.wrong,
                acc.nc,
                acc.crc,
                acc.er,
                ratio(acc.iter, acc.eval - acc.er),
                acc.ms,
                acc.ms,
                if acc.real { "reelle" } else { "coset" }
            )
            .ok();
        }
    }
    write(&o.out, "blocks.csv", &bcsv)?;
    write(&o.out, "gmi.csv", &gcsv)?;
    write(&o.out, "ff1_blocks.csv", &ff1csv)?;
    write(&o.out, "state_codes.csv", &diag.state_codes_csv)?;
    write(&o.out, "state_obs.csv", &diag.state_obs_csv)?;
    // `analyse/conditions.csv` pour `net_rates.py --lab <out>` : états affichés = étendue des
    // compteurs évalués (compteurs consécutifs à l'émission), durée au journal (sinon nominale).
    if let (Some(&s0), Some(&s1)) = (
        diag.counters_eval.iter().min(),
        diag.counters_eval.iter().max(),
    ) {
        let span = s1 - s0 + 1;
        let mut dur = 0.0;
        let mut missing = false;
        for seq in s0..=s1 {
            let c = settings.initial_counter.wrapping_add(seq as u32);
            match journal
                .as_ref()
                .and_then(|j| j.states.get(&c))
                .and_then(|s| s.refreshes_est)
            {
                Some(n) => dur += n as f64 / settings.refresh_hz,
                None => missing = true,
            }
        }
        if missing {
            dur = span as f64 / settings.states_per_s();
        }
        std::fs::create_dir_all(o.out.join("analyse")).map_err(|e| e.to_string())?;
        write(
            &o.out,
            "analyse/conditions.csv",
            &format!(
                "label,states_displayed,duration_s,states_seen\n{label},{span},{dur:.6},{}\n",
                diag.counters_eval.len()
            ),
        )?;
        writeln!(
            summary,
            "net_rates.py : états affichés (étendue des compteurs évalués) {span}, durée {dur:.3} s ({})",
            if missing { "nominale" } else { "journal" }
        )
        .ok();
    }
    writeln!(
        summary,
        "coûts : front du produit {:.1} s ({:.0} ms par image) ; régénération {:.1} s ; évaluation {:.1} s",
        front_ms / 1e3,
        front_ms / n_frames.max(1) as f64,
        regen_s,
        diag.eval_ms / 1e3 - regen_s
    )
    .ok();
    let partial_v = format!(
        "RÉFÉRENCE PARTIELLEMENT INCOHÉRENTE ({n_inc} états incohérents et {outside} hors de \
         l'émission journalisée sur {} ; tableaux SANS eux)",
        judged + outside
    );
    if partial {
        writeln!(
            summary,
            "référence PARTIELLEMENT incohérente : des états filmés ne correspondent pas à la \
             référence (compteurs listés ci-dessus) ; défaut de régénération partiel, journal \
             tronqué ou capture mêlant deux émissions : à expliquer avant d'utiliser les tableaux"
        )
        .ok();
    }
    if a.states_disagree_chain > 0 || (a.states_disagree_coset_only > 0 && fd_unattested) {
        // Écart de la chaîne rejouée, ou écart du seul coset alors que, avec `--fast-decode`, le
        // rapport comparé n'atteste pas la chaîne (`fd_unattested`) : code 4.
        let what = if a.states_disagree_chain > 0 {
            "ÉCARTS ENTRE LE REJEU ET LE PRODUIT (voir produit_rejeu.csv)".to_string()
        } else {
            format!(
                "ÉCARTS ENTRE LE REJEU ET LE PRODUIT (seul le rejeu en coset diffère du produit \
                 rejoué, mais {} : chaîne non attestée ; voir produit_rejeu.csv)",
                fd_reasons.join(" ; ")
            )
        };
        let v = if partial {
            format!("{partial_v}, {what}")
        } else {
            format!("RÉFÉRENCE COHÉRENTE, {what}")
        };
        return finish(&mut summary, &v, 4, extra);
    }
    if a.states_disagree_coset_only > 0 {
        // Rejeu réel, étalonnages, charges et décomptes identiques au produit rejoué (et, avec
        // `--fast-decode`, produit rejoué identique au rapport) ; seul le rejeu en coset du code
        // affiché diffère.
        let what = format!(
            "ÉCART DU SEUL REJEU EN COSET (rejeu réel identique au produit rejoué{} ; voir \
             produit_rejeu.csv et verdict.json → types)",
            if o.fast_decode.is_some() {
                ", produit rejoué identique au rapport fast-decode"
            } else {
                ""
            }
        );
        return if partial {
            finish(&mut summary, &format!("{partial_v}, {what}"), 8, extra)
        } else {
            finish(
                &mut summary,
                &format!("RÉFÉRENCE COHÉRENTE, {what}"),
                7,
                extra,
            )
        };
    }
    if partial {
        return finish(&mut summary, &partial_v, 6, extra);
    }
    finish(&mut summary, "RÉFÉRENCE COHÉRENTE", 0, extra)
}

#[cfg(test)]
mod ruler_purity_tests {
    //! `--ruler-purity` (REC-H-01) : bornes, défaut sans effet sur les options, valeur écrite.
    use super::*;

    fn args(extra: &[&str]) -> Vec<String> {
        ["--capture", "c", "--file", "f", "--out", "o"]
            .iter()
            .chain(extra)
            .map(|s| s.to_string())
            .collect()
    }

    #[test]
    fn default_and_bounds() {
        assert!(parse(&args(&[])).unwrap().ruler_purity.is_none());
        for d in ["0.70", " 0.70", "0.700", "0.7"] {
            let o = parse(&args(&["--ruler-purity", d])).unwrap();
            assert!(o.ruler_purity.is_none(), "{d}");
        }
        for (arg, v) in [
            ("0.95", 0.95f32),
            ("0.5", 0.50),
            ("1", 1.00),
            ("0.950", 0.95),
        ] {
            let o = parse(&args(&["--ruler-purity", arg])).unwrap();
            assert_eq!(o.ruler_purity.map(f32::to_bits), Some(v.to_bits()), "{arg}");
        }
        for bad in ["0.49", "1.01", "NaN", "inf", "-0.7", "x", ""] {
            assert!(parse(&args(&["--ruler-purity", bad])).is_err(), "{bad}");
        }
        assert!(parse(&args(&["--ruler-purity"])).is_err());
        assert_eq!(json_f32(0.70).to_string(), "0.7");
        assert_eq!(json_f32(0.95).to_string(), "0.95");
        assert_eq!(FF1_RULER_PURITY.to_bits(), 0.70f32.to_bits());
        assert_eq!(
            vq_fast::front::FrontOptions::default().purity.to_bits(),
            0.95f32.to_bits()
        );
    }
}

#[cfg(test)]
mod coset_tests {
    //! Rejeu en coset du code affiché vers le mot émis (proposition (b) de l'enquête G du
    //! 2026-12-07) : bloc pour bloc, même issue et même nombre d'itérations que la chaîne
    //! `BlockCodec` du produit (`decode_blocks`), bloc entièrement effacé compris (les égalités
    //! `L = 0` sont couvertes par `coset_egalites.rs` de `vq-softfec`) ; et le rejeu au mot nul
    //! ne réussit jamais là où la chaîne échoue. Canal ENTIER (aucun flottant).
    use super::*;

    /// LLR entiers des bits émis : `±m` plus la somme de 4 entiers uniformes de `[−k, k]`.
    fn channel(t: &[u8], m: i32, k: i32, rng: &mut SplitMix) -> Vec<i8> {
        let w = (2 * k + 1) as u64;
        t.iter()
            .map(|&b| {
                let mut v = if b == 0 { m } else { -m };
                for _ in 0..4 {
                    v += (rng.next_u64() % w) as i32 - k;
                }
                v.clamp(-127, 127) as i8
            })
            .collect()
    }

    #[test]
    fn emitted_word_replay_matches_block_codec_block_by_block() {
        let code = LdpcCode::standard(2016, 1, 2).expect("code");
        let codec = BlockCodec::new(code.clone()).expect("codec");
        let (n, p) = (codec.coded_bits(), codec.payload_len());
        let tag = *b"enqueteG";
        let (mut checked, mut real_ok_total, mut nul_lost) = (0u64, 0u64, 0u64);
        let mut erased = 0u64;
        for state in 0..8u32 {
            let counter = 337_257_000 + state;
            let blocks = 64usize;
            let mut rng = SplitMix::new(0xC05E_7E57 ^ u64::from(counter));
            let seeds: Vec<u64> = (0..blocks)
                .map(|j| scramble_seed(&tag, counter, j as u16))
                .collect();
            // Cellules permutées (comme `perm`) : le bit affiché de la cellule perm[i] est t[i].
            let total = blocks * n;
            let mut perm: Vec<u32> = (0..total as u32).collect();
            for i in (1..total).rev() {
                perm.swap(i, (rng.next_u64() % (i as u64 + 1)) as usize);
            }
            let mut shown = vec![0u8; total];
            let mut payloads = Vec::new();
            for (j, &seed) in seeds.iter().enumerate() {
                let pl: Vec<u8> = (0..p).map(|_| rng.next_u64() as u8).collect();
                let t = codec.encode(&pl, seed).expect("encodage");
                for (b, &tb) in t.iter().enumerate() {
                    shown[perm[j * n + b] as usize] = tb;
                }
                payloads.push(pl);
            }
            let by_cell = shown;
            let t_seq: Vec<u8> = perm.iter().map(|&c| by_cell[c as usize]).collect();
            let mut llr_seq = channel(&t_seq, 6, 4, &mut rng);
            if state == 0 {
                // Un bloc entièrement effacé : `BlockCodec` le refuse avant décodage.
                llr_seq[3 * n..4 * n].fill(0);
            }
            let mut llr = vec![0i8; total];
            for (i, &c) in perm.iter().enumerate() {
                llr[c as usize] = llr_seq[i];
            }
            let bit = |c: usize| by_cell[c];
            // Produit : chaîne BlockCodec sur les LLR dans l'ordre de `perm`.
            let (outp, res) = decode_blocks(&codec, &llr_seq, &seeds);
            // Rejeu vers le mot émis : fonctions du rejeu.
            let (stream, target) = emitted_word_stream(n, blocks, &perm, &llr, bit, &tag, counter);
            let bl: Vec<&[i8]> = stream.chunks(n).collect();
            let tg: Vec<&[u8]> = target.chunks(n).collect();
            let replay = decode_int_target(&code, &bl, &tg);
            // Rejeu au mot nul (méthode des codes non affichés).
            let zs = zero_word_stream(&perm, &llr, bit);
            let zb: Vec<&[i8]> = zs.chunks(n).collect();
            let nul = decode_int(&code, &zb);
            for j in 0..blocks {
                let (real_ok, real_conv, real_it) = match &res[j] {
                    Ok(d) => (
                        outp[j * p..(j + 1) * p] == payloads[j][..],
                        true,
                        d.iterations,
                    ),
                    Err(DecodeError::NotConverged { iterations }) => (false, false, *iterations),
                    Err(DecodeError::CrcMismatch { iterations }) => (false, true, *iterations),
                    Err(DecodeError::Erased) => {
                        erased += 1;
                        (false, false, 0)
                    }
                    Err(e) => panic!("bloc {j} : {e:?}"),
                };
                let (ok, wrong, it) = replay[j];
                assert_eq!(ok, real_ok, "état {state} bloc {j} : issue");
                assert_eq!(
                    ok || wrong,
                    real_conv,
                    "état {state} bloc {j} : convergence"
                );
                assert_eq!(it, real_it, "état {state} bloc {j} : itérations");
                assert!(
                    !nul[j].0 || real_ok,
                    "état {state} bloc {j} : mot nul seul réussi"
                );
                checked += 1;
                real_ok_total += u64::from(real_ok);
                nul_lost += u64::from(real_ok && !nul[j].0);
            }
        }
        eprintln!(
            "blocs {checked} ; chaîne réussie {real_ok_total} ; perdus au seul mot nul {nul_lost} ; \
             effacés {erased}"
        );
        assert_eq!(erased, 1, "bloc effacé non vu par la chaîne");
        // Le canal doit être au seuil : ni tout réussi, ni tout perdu.
        assert!(
            real_ok_total > 0 && real_ok_total < checked,
            "canal hors du seuil"
        );
    }
}
