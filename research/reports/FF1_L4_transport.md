# FF1, lot L4 : transport du profil rapide en simulation logique

Date : 2026-12-03 (nuit). Cadre : ADR 0012 (D5, lot L4, « Précisions du lot L3 ») et décisions de
l'orchestrateur du 2026-12-03 au soir (inscrites dans l'ADR, section « Décisions après le lot des
hauts rendements »). **Aucun chiffre de ce rapport n'est une mesure physique : aucune trame FF1
n'a encore été filmée par un téléphone.** Étiquettes : TEST (logiciel), SIMULATION (pertes tirées,
ou motif réel de pertes REJOUÉ : motifs mesurés en REJEU coset par le lot des hauts rendements,
répétés cycliquement, décalage de départ tiré), CALCUL, NOT RUN. Toutes les durées murales
viennent d'un PC partagé de 32 fils sur lequel tournaient en même temps jusqu'à 12 processus de
cette campagne et d'autres lots : **machine chargée**.

Métriques : **débit NET** (métrique « Débits visés » de l'ADR : symboles de données par état ×
256 × états/s ÷ (1 + ε) × 0,998, CALCUL) et **débit UTILE de fichier** = octets du fichier ÷
durée d'émission, du premier état observé à l'état qui complète le fichier (SHA-256 identique),
convertie en secondes par une cadence d'états (14,946 états/s en tenue 8 et 19,958 en tenue 6,
mesurées sur la rafale du soir). Le débit utile est ici une SIMULATION du transport (`vq-sched`,
`vq-rx` réels, pertes rejouées), PAS une mesure : il ignore tout ce que le rendu, la caméra, le
front, l'étalonnage et le LDPC feraient en vrai, au-delà du motif de pertes de blocs rejoué.

Pièces : `research/reports/data/ff1_L4/` (README, scripts `motifs.py` et `campagne.py`, motifs
convertis, CSV). Sorties brutes hors dépôt : `D:/dev/VORQALUX/work/ff1/L46/L4/out/`.

## 1. En bref

| Question | Réponse | Étiquette |
|---|---|---|
| Code 3 (2/3) décidé | `FF1_CODES` = ids 0 à 3, `FF1_EXPERIMENTAL_CODES` = 4 à 6 ; récepteur par défaut : 0 à 3 admis de bout en bout, 4 à 6 seulement sur demande, 7 à 15 jamais ; vecteurs figés inchangés | TEST |
| Transport | `FastCarousel` (D5) et `Ff1StateProducer` dans `vq-sched`, `Ff1Ingest` dans `vq-rx::ff1`, `vorqalux fast-logical` ; D5 implémentable, 3 ambiguïtés tranchées et **2 défauts trouvés par la simulation et corrigés** (§3) | TEST |
| Critères de l'ADR pour L4 | **Partiellement atteints** (corrigé après relecture adverse). « SHA-256 identique pour 1 Mio, 100 Mio et 1 Gio dans tous les cas » : 1 Mio, 36 exécutions réussies dont **28 cas effectifs** (les 8 cas « reprise » n'ont déclenché aucune reprise : fichier complet avant 15 %) ; 100 Mio, 15 / 15, la plupart au seul code 3 ; **1 Gio : 1 cas sur ≈ 9** (code 3, 1 % de pertes), les autres NOT RUN faute de disque. Reprises à 15 / 60 / 95 % exercées seulement à 100 Mio, code 3 (en simulation : l'émetteur produit ne sauvegarde pas son carrousel, §10) ; blocs ouverts ≤ 2W quand ε couvre ; ingestion 30 000 à 96 000 symboles/s sur 100 Mio, 8 300 au pire sous la charge de la campagne ; ε à ± 1 point de D5 dans **20 cas sur 36** (21 en arrondissant + 1,03 à 1,0) : non atteint (§5, §6) | TEST, SIMULATION |
| ε = 10 % tient-il ? | **Suffisant sur les trois rafales sur support rejouées** (soir tenue 8 et 6, A-r2 ; pertes ESTIMÉES en REJEU coset, une rafale par condition) : ε minimal 0 à 5 % en UN passage, **30 décalages d'une même rafale sur 30** (pas 30 tirages indépendants : pour le soir, les 30 décalages donnent le même nombre d'états à 2 près) ; au code 3 sur A-r2, la marge n'est que d'un demi-point (24 / 30 à 3,5 %, 30 / 30 à 4 %). Pertes indépendantes : 8 à 9 % exigés à 3 % ; 30 / 30 borne le taux d'échec par transfert à 9,5 % au plus (Clopper-Pearson unilatéral, 95 %). Seuil couvert en un passage au réglage T (m = 6, 30 Mio, W = 128) : voir §6.1. **Non** sur la tenue à la main (A-r1-main2 : 16 à 25 %). ε recommandé, PROVISOIRE (règle fixée avant la campagne de débit, mais jugée sur les mêmes balayages et une seule rafale au cadrage serré ; à recalculer sur les rafales FF1 de la séance B) : S 4 %, R 4 %, id 2 6 %, T 6 % | SIMULATION |
| Règle D5 (3 σ) | **Légèrement optimiste** pour des pertes indépendantes quand on exige le fichier ENTIER en un passage (jusqu'à + 2,2 points, à 100 Mio, m = 5 et 6) ; **prudente** face aux motifs rejoués (A-r2 au code 3 : 4 % suffisent pour 5,8 % prédits ; A-r1-main2 : 16 à 22 % pour 21 à 25 % prédits), **sauf R à 100 Mio sur A-r1-main2** (+ 3 points : 25 % exigés pour 22,0 % prédits ; minimum réel entre 22 et 25 %) | SIMULATION + CALCUL |
| **1 024 Kio/s UTILE de fichier** | **Atteint en SIMULATION sur le motif de pertes rejoué de la rafale du soir**, qui est quasi sans perte (1 bloc sur 16 815 au code 3) : le 1 304,4 Kio/s est en fait le débit SANS PERTE du transport ; la preuve repose sur le REJEU coset d'UNE rafale et sur une cadence de 14,946 états/s mesurée avec `lab-tx`, pas avec l'émetteur produit. Réglage T, tenue 8, **30 Mio en 23,55 s, 1 304,4 Kio/s** (fenêtre unique W = 128, SHA-256 identique 10 / 10 décalages) ; 1 240,9 à 1 268,3 Kio/s avec W = 64 ; 100 Mio : 1 203,2 (ε 10 %) à 1 243,3 Kio/s (ε 6 %). Tenue 6 : T 1 606,7 à 1 741,8 ; R 1 200,8 à 1 307,3. id 2 en tenue 8 : 1 020,3 à 1 111,7. R en tenue 8 : 899 à 979, sous 1 024 | SIMULATION sur motif REJOUÉ |
| Conditions | téléphone sur support, cadrage ≥ 1,0 (rafale du soir), une rafale, codes jamais affichés (coset), aucun temps réel ; motif A-r2 et tenue à la main : §7.3 | - |
| Un seul passage (séance B) | 30 Mio = **120 chunks** (30 × 2²⁰ octets ; les 115 chunks de la tâche correspondent à 30 × 10⁶ octets). Sans perte, il faut 352 états au code 3 (23,6 s à 14,946 états/s), 413 au code 2 (27,6 s), **469 au code 1 (31,4 s : plus qu'une rafale de 31 s)** ; W = 64 coûte 2,3 à 4,9 % de débit utile (deux fenêtres : la réserve ε de la première est dépensée) ; remède mesuré : **une seule fenêtre couvrant le fichier (W = C ≤ 128)** | SIMULATION |
| Rattrapage ρ | fixé à **0 par défaut** (coût ≈ 5 % par 5 points quand ε couvre) ; ρ = 5 % est l'assurance la plus efficace quand les pertes dépassent ε (code 3, 5 % de pertes, ε = 10 % : pire cas 2 395 → 1 417 états) | SIMULATION |

## 2. Ce qui a été construit (signatures exactes, pour les lots L5 et L6)

**Codes** (`crates/softfec/src/code.rs`) : `FF1_CODES: [(u8, usize, u32, u32); 4]` = ids 0 à 3
(id 3 = LDPC(18576, 12384), 2/3, m = 6, réglage T) ; `FF1_EXPERIMENTAL_CODES: [(u8, usize, u32,
u32); 3]` = ids 4, 5, 6 ; `Ff1CodeSet::Decided` admet 0 à 3, `WithExperimental` 0 à 6, rien
n'admet 7 à 15. Ordre des entrées de `WithExperimental` inchangé (0 à 6) : aucun vecteur figé ne
change (`git diff` des fichiers `tests/vectors/` : vide).

**Émission** (`crates/sched/src/fast.rs`, `vq-sched` dépend de `vq-fast`, sans cycle) :

```rust
// TxSession (session.rs) : symboles par groupe, indépendants de la politique P0.
pub fn symbols_into(&mut self, chunk: u32, first_esi: u32, out: &mut [[u8; 256]]) -> Result<(), TxError>;
pub fn set_encoder_cache(&mut self, capacity: usize) -> Result<(), TxError>;   // 1..=128

pub struct FastConfig { pub epsilon_ppm: u32, pub window: u32, pub catchup_permille: u32, pub max_tours: Option<u32> }
impl FastConfig { pub fn with_epsilon(epsilon: f64) -> FastConfig; pub fn epsilon(&self) -> f64; }
// Default : ε = 10 % (100 000 ppm), W = 64, ρ = 0, max_tours = None.
pub struct FastParams { pub chunk_count: u32, pub k: u32, pub m: u32, pub blocks_per_state: u32, pub config: FastConfig }
pub struct SymbolGroup { pub chunk: u32, pub first_esi: u32, pub count: u32, pub catchup: bool }
pub enum BlockSpec { ManifestAndData(Option<SymbolGroup>), Data(SymbolGroup), Padding }
impl FastCarousel {
    pub fn new(p: FastParams) -> Result<FastCarousel, SchedError>;
    pub fn next_state_into(&mut self, out: &mut Vec<BlockSpec>);   pub fn next_state(&mut self) -> Vec<BlockSpec>;
    pub fn quota_symbols(&self) -> u32;  pub fn blocks_per_chunk_pass(&self) -> u32;  pub fn windows(&self) -> u32;
    pub fn window_bounds(&self, g: u32) -> (u32, u32);  pub fn tour(&self) -> u64;  pub fn finished(&self) -> bool;
    pub fn save_state(&self) -> Vec<u8>;  pub fn restore_state(&mut self, bytes: &[u8]) -> Result<(), SchedError>;
}
pub struct ProducedState<'a> { pub counter: u32, pub specs: &'a [BlockSpec], pub payloads: &'a [Vec<u8>] }
impl ProducedState<'_> { pub fn payload_refs(&self) -> Vec<&[u8]>; }   // -> Ff1Renderer::render_state(counter, &refs)
impl Ff1StateProducer {
    pub fn new(session: TxSession, format: Ff1Format, codes: Ff1CodeSet, config: FastConfig,
               initial_counter: u32) -> Result<Ff1StateProducer, TxError>;
    pub fn next_state(&mut self) -> Result<ProducedState<'_>, TxError>;
    pub fn tag(&self) -> [u8; 8];  pub fn format(&self) -> Ff1Format;  pub fn capacity(&self) -> &Capacity;
    pub fn carousel(&self) -> &FastCarousel;  pub fn session(&self) -> &TxSession;  pub fn next_counter(&self) -> u32;
    pub fn save_state(&self) -> Vec<u8>;  pub fn restore_state(&mut self, bytes: &[u8], counter: u32) -> Result<(), TxError>;
}
```

Constantes : `DEFAULT_FAST_WINDOW = 64`, `MAX_FAST_WINDOW = 128` (fichier en une fenêtre),
`MAX_FAST_WINDOW_MULTI = 64`, `DEFAULT_EPSILON_PPM = 100_000`, `MAX_CATCHUP_PERMILLE = 500`,
`CATCHUP_ESI_BASE = 1 << 23`. Nouvelle variante d'erreur `TxError::Fast(String)`. Usage par
l'émetteur (L5) : `TxSession::open(...)` (politique quelconque, P0 conseillé : elle n'est pas
utilisée), `Ff1StateProducer::new(session, format, Ff1CodeSet::Decided, cfg, compteur_aléatoire)`,
puis pour chaque état `let st = p.next_state()?; renderer.render_state(st.counter,
&st.payload_refs())` avec `Ff1Renderer::new(geo, 0, p.tag())`. Le producteur est `Send` (fil de
pré-calcul).

**Réception** (`crates/rx/src/ff1.rs`, `vq-rx` dépend de `vq-fast`, sans cycle ; API du
`Receiver` inchangée) :

```rust
pub const FF1_PREBUFFER_BYTES: usize = 32 Mio;
pub fn ff1_limits(window: u32) -> Limits;   // tampon 32 Mio, tracked_blocks = 2W, segments en proportion
pub enum BlockRefusal { Mire, NoTag, Code(u8), Length { expected: usize, got: usize }, Kind(u8), Esi(u32), Chunk(u32) }
pub enum BlockOutcome { Padding, Refused(BlockRefusal), Accepted { manifest: Option<ManifestOutcome>, symbols: u32, new_symbols: u32 } }
pub struct StateIngest { pub blocks: u32, pub accepted: u32, pub refused: u32, pub new_symbols: u32 }
pub struct Ff1IngestStats { /* états, blocs, refus par raison, manifestes, symboles par issue (Serialize) */ }
impl Ff1Ingest {
    pub fn new(rx: Receiver, codes: Ff1CodeSet) -> Ff1Ingest;
    pub fn ingest_state(&mut self, st: &StateDecoded) -> StateIngest;                       // étiquette = st.session.tag
    pub fn ingest_block(&mut self, session: &Ff1Header, payload: &[u8]) -> BlockOutcome;   // sans optique aussi
    pub fn receiver(&self) -> &Receiver;  pub fn receiver_mut(&mut self) -> &mut Receiver;
    pub fn into_receiver(self) -> Receiver;  pub fn stats(&self) -> &Ff1IngestStats;
}
```

Le consentement reste à l'appelant (`receiver_mut().pending_manifest()` puis `confirm`). Usage
par `fast-decode` (L6) : `Receiver::open(dir, ff1_limits(64))`, `Ff1Ingest::new(rx,
Ff1CodeSet::Decided)` (`WithExperimental` sous `--experimental-codes`), puis pour chaque
`Ff1Step::states` (et `flush()`) : `ingest_state(&st)`, accord, `receiver_mut().run_until_idle()`,
et `finalize()` quand `chunk_counts().verified == chunk_count`. Les taux de blocs et d'états
demandés pour la séance B sont dans `stats()` (`state_blocks`, `state_blocks_decoded`, `states`).

**Outil** `vorqalux fast-logical` (`apps/cli/src/fastlogical.rs`), options exactes :

```text
vorqalux fast-logical [FILE] --work DIR [--size N[Kio|Mio|Gio]] [--gen-seed 1] [--keep]
  [--receiver vq-rx|count] [--count-overhead 2] [--code 1] [--experimental-codes]
  [--width 3200] [--height 2000] [--module 20] [--cell-px 2]
  [--epsilon 0.10] [--window 64] [--rho 0.0] [--max-tours N]
  [--block-loss P] [--state-loss P] [--loss-pattern CSV] [--pattern-offset 0] [--start-state 0]
  [--seed 1] [--max-states N] [--states-per-s 14.946,19.958]
  [--rx-restart-at 15,60,95] [--tx-restart-at 15,60,95] [--duplicate P] [--hostile P]
  [--initial-counter N] [--csv FICHIER] [--trace-csv FICHIER] [--label TEXTE] [--json]
```

Sorties : SHA-256 d'entrée et de sortie, états émis jusqu'au décodage complet (et à 50 %, 95 %),
queue 95 % → fin, premier manifeste reçu, débit UTILE et NET (CALCUL) à chaque cadence, surcoût
effectif (rapporté à C·K et aux octets), pertes observées, blocs ouverts au plus, mémoire estimée
de `vq-rx` et disque temporaire, pic RSS, symboles/s en réception et en production, compteurs
d'ingestion ; une ligne de CSV par exécution (`--csv`), une ligne par état (`--trace-csv`).
Codes de sortie : 0 PASS, 2 INCOMPLETE, 3 FAIL. Récepteur `count` : modèle de comptage sans
fichier (chunk décodé à K + 2 symboles distincts, hypothèse de D5), recoupé par `vq-rx` (§6) ; les
deux donnent le même nombre d'états sur le cas témoin (100 Mio, code 1, 3 % de pertes : 1 714 et
1 714).

## 3. Précisions de D5 et défauts trouvés (consignés dans l'ADR, « Précisions du lot L4 »)

- **Quota en symboles.** D5 dit « ⌈(K + 2)(1 + ε)/m⌉ blocs par chunk et par passage » ; le bloc 0
  de chaque état (type 1) ne porte que `m − 1` symboles. Le quota est compté en symboles,
  `Q = m·⌈(K + 2)(1 + ε)/m⌉`, un chunk quittant le passage à `Q` symboles reçus de l'émetteur.
  Exemple (CALCUL, test `quota_and_windows_follow_d5`) : K = 1 026, m = 3, ε = 10 % → 377 blocs
  (valeur de l'ADR), Q = 1 131.
- **Fenêtres équilibrées** : `G = ⌈C/W⌉` fenêtres de `⌊C/G⌋` ou `⌈C/G⌉` chunks (400 chunks, W = 64 :
  7 fenêtres de 57 ou 58 ; 120 chunks : 2 fenêtres de 60). Un découpage 64 + 56, ou pire 64 + 1,
  donnerait au dernier chunk des états entiers.
- **Tours** : au tour `t`, ESI `t·E + …` avec `E = Q + m` ; le tour 0 commence par les K sources ;
  après `⌊S/E⌋` tours la suite reprend à l'identique (test
  `later_tours_use_fresh_esis_and_wrap_near_the_esi_limit`). Le rattrapage utilise la moitié
  haute (`2²³ + n·m`). **Corrigé après relecture adverse** : la première version prenait `S = 2²³`
  même sans rattrapage et annonçait « ≈ 6 700 tours, des années » ; c'était faux (code 3,
  `E = 1 140` : 7 358 tours, soit ≈ 53 h pour 30 Mio et 1,8 h pour 1 Mio). Désormais `S = 2²⁴`
  quand ρ = 0 (défaut : aucun ESI de rattrapage n'existe), `2²³` sinon : 14 716 tours au code 3,
  soit ≈ 4,4 jours d'émission continue pour 30 Mio, 14,7 jours pour 100 Mio, 3,6 h pour 1 Mio
  (CALCUL à 14,946 états/s ; test `without_catchup_tours_use_the_whole_esi_space`). Au-delà, la
  répétition exacte ne nuit qu'à un récepteur présent depuis plus d'un cycle sans avoir fini.
- **Bourrage** : jamais en régime normal ; seulement après `--max-tours` (émission bornée) : bloc 0
  « manifeste seul » (type 1, chunk `0xFFFF_FFFF`, cases à 0, ignorées par le récepteur) et blocs
  de type 2.
- **Défaut 1 (trouvé par le rejeu du motif d'A-r1-main2, corrigé)** : le tourniquet d'origine
  servait le bloc 0 par le même curseur que les autres ; quand `B` est un multiple de la taille de
  fenêtre (code 2 : B = 60, deux fenêtres de 60 chunks pour 30 Mio), le bloc 0 de CHAQUE état
  tombait sur le chunk 0, dont le déficit d'un symbole par état était rattrapé en fin de passage
  par des états entiers consacrés à lui seul : un état perdu à ce moment lui coûtait 60 blocs.
  Sur le motif A-r1-main2, ε > 40 % ne suffisait pas (0 réussite sur 30 au premier balayage) ;
  après correction (tourniquet séparé pour les blocs 0), 20 %. Test de non-régression
  `type1_blocks_are_spread_when_b_is_a_multiple_of_the_window`. Le premier balayage, fait avec le
  binaire fautif, a été entièrement refait.
- **Défaut 2 (trouvé par la campagne ρ, corrigé)** : au premier tour, le rattrapage visait, modulo
  G, des fenêtres pas encore servies : leurs chunks s'ouvraient bien avant leur passage (jusqu'à
  285 à 400 blocs ouverts au lieu de ≤ 2W = 128, même quand ε couvre). Désormais, au premier tour,
  seules les fenêtres déjà passées sont visées (ou la fenêtre courante s'il n'y en a pas) : blocs
  ouverts ≤ 59 dans les mêmes cas (`queue_comptage.csv` ; l'ancienne version est gardée dans
  `queue_comptage_L4b_avant_correction.csv`, hors dépôt).
- **API** : `TxSession::next_group(m)` de l'ADR est réalisé par `TxSession::symbols_into(chunk,
  premier ESI, cases)` ; le carrousel décide de `(chunk, ESI, m)`. P0 et `joint` ne sont pas
  touchés (`next_packet`, `save_state` / `restore_state` et leurs tests inchangés).
- **Tenue** : le récepteur n'a pas besoin de la connaître (lecture du code : cadence mesurée par
  la pente compteur du bandeau / horodatage, 15 états/s nominaux seulement avant deux bandeaux lus
  à ≥ 0,1 s) ; aucun test FF1 à 20 états/s : NOT RUN.

## 4. Tests (TEST, sans optique)

- `crates/sched/src/fast.rs` (7 tests unitaires, 8 après relecture : rebouclage à `2²⁴` sans
  rattrapage) : quota D5 et fenêtres ; un tour complet sert
  chaque chunk de `Q` à `Q + m − 1` symboles, ESI tous distincts, sources toutes émises, bloc 0 de
  type 1 ; tours suivants à ESI disjoints et rebouclage défini à l'approche de 2²³ (tours) et de
  2²⁴ (rattrapage, dernier ESI ≤ 2²⁴ − 1) ; rattrapage à revisite décroissante, jamais une fenêtre
  non passée au premier tour ; sauvegarde / reprise identiques sur 300 états, états hostiles
  refusés sans effet (autres paramètres, troncatures, octets en trop, curseurs hors bornes) ;
  émission bornée (manifeste seul + bourrage) ; répartition des blocs 0 (défaut 1).
- `crates/rx/tests/ff1_transport.rs` (8 tests, 11 après relecture : voir §13 ; émetteur réel,
  `Ff1Ingest`, `vq-rx` réel ;
  écran 3200 × 2000, M = 20) : fichier vide, 1 octet, 1 Mio aux codes 0, 1, 2, 3, taille non
  multiple du chunk (SHA-256 identique, au plus `⌈C·1 027/symboles par état⌉ + 2` états sans
  perte, aucun doublon) ; pertes indépendantes 0 / 1 / 3 / 15 % ; 5 % d'états perdus ; arrivée aux
  états 1, 13, 37 ; redémarrage de l'émetteur à 15 / 60 / 95 % (**aucun symbole reçu en double** :
  aucun ESI réémis) et du récepteur (1 % de pertes) ; blocs dupliqués ; blocs hostiles (50 % de
  blocs en plus : octets aléatoires, longueur fausse, type réservé, ESI au-delà de 2²⁴ − 1, chunk
  hors fichier, en-tête forgé DANS le fichier avec symboles faux) ; rattrapage seul (cases de
  données ordinaires supprimées : décodé par les ESI ≥ 2²³) ; émission bornée à un tour avec 20 %
  de pertes (échec propre : `finalize` refuse, manifeste seul et bourrage comptés) ; refus propres
  et comptés : mire, étiquette nulle, code 4 refusé par le produit, longueur incohérente avec le
  code annoncé (charge de m = 4 annoncée en code 3), manifeste dont le SHA-256 ne commence pas par
  l'étiquette du bandeau (refusé par `vq-rx`, aucune session), chunk hors fichier, chunk
  `0xFFFF_FFFF` dans un bloc de données. Aucune panique.
- `crates/fast/tests/ff1_hostile.rs::unknown_code_id_in_a_valid_banner_is_refused` étendu : codes 0
  à 3 rendus puis reçus par le récepteur PAR DÉFAUT (session ouverte au bon code, états décodés
  sans perte) ; 4, 5, 6, 7, 9, 15 refusés (aucune session) ; 0 à 6 admis par `WithExperimental`, 7
  à 15 jamais. Tests de `vq-softfec` et `vq-fast` (table, format, bandeau) mis à jour de même.

## 5. Critères de l'ADR pour L4 (`criteres_L4.csv`, récepteur `vq-rx`, ε = 10 %, W = 64, ρ = 0)

| Critère | Résultat | Étiquette |
|---|---|---|
| SHA-256 identique, 1 Mio | 36 exécutions réussies : codes 0 à 3 × (sans perte ; 1, 3, 15 % de blocs perdus ; 5 % d'états perdus ; arrivée à l'état 777 ; 20 % de doublons + 5 % de blocs hostiles ; reprise du récepteur ; reprise de l'émetteur). **28 cas effectifs** : les 8 cas « reprise » (2 × 4 codes) n'ont déclenché AUCUNE reprise (colonnes `reprises_rx` et `reprises_tx` à 0 : les 4 chunks se vérifient au même état, avant 15 %) ; ils ne comptent pas pour le critère de reprise. 12 (T) à 24 (S) états sans perte | TEST |
| SHA-256 identique, 100 Mio | 15 / 15 : codes 0 à 3 sans perte et à 3 % ; **code 3 seulement** pour 1 %, 15 %, 5 % d'états, arrivée à l'état 777, doublons + hostiles, reprises à 15 / 60 / 95 % (3 reprises du récepteur, 3 de l'émetteur) ; les mêmes cas aux codes 0 à 2 : NOT RUN. Sans perte : 2 584 (S), 1 702 (R), 1 500 (id 2), 1 272 (T) états | TEST |
| SHA-256 identique, 1 Gio | **1 cas sur ≈ 9** (code 3, 1 % de pertes, 13 177 états ; lancé avec ≥ 10 Go libres sur D:, fichiers supprimés aussitôt) ; les autres cas « dans tous les cas » (sans perte, 3 %, 15 %, états perdus, arrivée tardive, reprises, autres codes) : **NOT RUN** faute de disque. Critère « dans tous les cas » : **partiellement atteint** | TEST |
| ε à ± 1 point de la table D5 | **Non atteint** : 20 cas sur 36 au sens strict (21 en arrondissant l'écart de + 1,03 point à 1,0 ; pertes indépendantes de 1 à 3 %, 4 codes, 30 Mio W = 64 et 128, 100 Mio) ; écarts de − 0,6 à + 2,2 points, presque tous POSITIFS (D5 optimiste) ; résolution de la grille : 0,5 point jusqu'à 4 %, 1 point jusqu'à 12 %, 2 à 3 points au-delà (§6) | SIMULATION |
| Queue 95 % → fin publiée pour ρ = 0, 5, 10 % et ρ fixé | §8 ; ρ fixé à 0 par défaut | SIMULATION |
| Blocs ouverts ≤ 2W quand p est couvert par ε | oui : 58 à 64 (W = 64, 1 Mio à 1 Gio) ; 115 pour une arrivée en cours de passage ; 120 avec W = 128 (≤ 2W = 256). Pertes non couvertes (15 %) : 395 ; 5 % de blocs hostiles forgés : 158 | TEST |
| Reprise à 15 / 60 / 95 % | récepteur et émetteur, 100 Mio, code 3 seulement : SHA-256 identique, aucun symbole en double après reprise de l'émetteur ; à 1 Mio, aucune reprise déclenchée (cas non effectifs, voir plus haut). **Reprise de l'émetteur : en simulation seulement** (`fast-logical`, test du transport) ; l'émetteur produit `vorqalux-tx` ne sauvegarde pas l'état de son carrousel (lot L5) | TEST |
| Ingestion ≥ 20 000 symboles/s sur PC | 100 Mio, `criteres_L4.csv` (3 processus en parallèle) : 30 131 (5 % de blocs hostiles) à 96 739 symboles/s, 60 766 au moins sans hostiles ; 1 Gio : 68 517. **Sous charge maximale** de la campagne (≈ 12 processus) : minimum observé 8 341 symboles/s (`debit_utile_autres_rafales.csv`, jusqu'à 6 processus `vq-rx` écrivant en même temps sur un disque plein à 99 %, plus la suite de tests) ; **mesure isolée** (un seul processus, campagnes arrêtées, 100 Mio, code 3, 1 % de pertes, 3 exécutions) : 45 836, 45 974 et 59 791 symboles/s (≈ 446 000 symboles en 7,5 à 9,7 s), pic RSS 114 Mo : critère tenu, mais il dépend de la charge de la machine | TEST, machine chargée |
| Tests P0 et `joint` inchangés | §11 : toute la suite du workspace passe ; aucun test existant modifié hors codes FF1 | TEST |

Mémoire de `vq-rx` (estimation de ses structures bornées, `MemoryReport`) : 1,1 Mio (1 Mio) à
2,5 Mio (1 Gio), 4,5 Mio avec blocs hostiles ; pic RSS du processus (récepteur + émetteur et ses encodeurs) 113 Mo sur l'essai de 30 Mio au code 3
(seule exécution où il a été relevé). Disque temporaire de `vq-rx` : ≈ 16 Mo à W = 64 (symboles des chunks ouverts),
104 Mo à 15 % de pertes non couvertes.

## 6. ε minimal (SIMULATION, `epsilon_balayage.csv`, `epsilon_minimal.csv`)

Méthode : pour chaque taille (30 et 100 Mio), fenêtre (30 Mio : W = 64 et 128), code (0 à 3) et
condition de pertes, ε croissant sur une grille (0 ; 0,5 ; 1 ; 1,5 ; 2 ; 2,5 ; 3 ; 3,5 ; 4 ; 5 ;
6 ; … ; 40 %), **30 tirages** par point (pertes indépendantes : 30 graines ; motifs rejoués :
**30 décalages circulaires d'UNE même rafale**, `--pattern-offset tirage × lignes / 30` : ce ne sont
pas des tirages indépendants, l'information effective est d'une rafale par condition), émission
bornée à **UN tour** (`--max-tours 1`) : réussite =
fichier complet avant la fin du premier tour (aucun chunk ne doit attendre un second passage) ;
ε minimal = premier point de la grille à 30 / 30 suivi d'un autre 30 / 30. Récepteur : modèle de
comptage (chunk décodé à K + 2 symboles distincts, hypothèse de D5), puis recoupement par `vq-rx`
au même ε (W = 64 ; colonnes `vqrx_*` de `epsilon_minimal.csv`). Les motifs `soir_t8`, `soir_t6`,
`r2_t8`, `main2_t8` sont au code simulé (blocs par état identiques au rejeu).

ε minimal en % (règle D5 entre parenthèses ; « > 40 » : non atteint) :

| Taille, W | Condition | S (m = 3) | R (m = 4) | id 2 (m = 5) | T (m = 6) |
|---|---|---|---|---|---|
| 30 Mio, 64 | sans perte | 0 (0,3) | 0 (0,2) | 0 (0,4) | 0 (0,6) |
| | 1 % indépendantes | 3,5 (3,2) | 3,5 (3,3) | 4 (3,8) | 3,5 (4,1) |
| | 2 % | 7 (5,0) | 6 (5,3) | 6 (5,8) | 6 (6,4) |
| | 3 % | 8 (6,4) | 8 (6,8) | 8 (7,7) | 9 (8,2) |
| | soir, tenue 8 | 0 (0,3) | 0 (0,2) | 0 (0,4) | 0 (1,2) |
| | soir, tenue 6 | 0 (0,3) | 0 (0,2) | 0 (0,4) | 0 (0,6) |
| | A-r2 (cadrage 0,843) | 0 (0,3) | 0,5 (0,6) | 0,5 (0,9) | 4 (5,8) |
| | A-r1-main2 (à la main) | 16 (21,1) | 22 (22,0) | 20 (23,3) | 18 (24,6) |
| 30 Mio, 128 | 1 % / 2 % / 3 % | 4 / 5 / 8 | 4 / 7 / 8 | 4 / 7 / 9 | 4 / 6 / 9 |
| | soir t8, t6 / A-r2 / main2 | 0, 0 / 0 / 18 | 0, 0 / 0,5 / 20 | 0, 0 / 0,5 / 20 | 0, 0 / 5 / 22 |
| 100 Mio, 64 | 1 % / 2 % / 3 % | 4 / 6 / 8 | 4 / 6 / 8 | 6 / 7 / 9 | 6 / 8 / 9 |
| | soir t8, t6 / A-r2 / main2 | 0, 0 / 0 / 18 | 0, 0 / 0,5 / 25 | 0, 0 / 0,5 / 20 | 0, 0 / 4 / 18 |

(0,01 % de pertes indépendantes : 0 à 1 %, voir le CSV.) Recoupement par `vq-rx` : **400 exécutions sur 400 réussies en un passage, SHA-256 identique**, au ε minimal du modèle de
comptage : les 36 points de 30 Mio à W = 64 (10 tirages chacun) et 8 points de 100 Mio (codes 1 et
3 × 1 %, 3 %, A-r2, A-r1-main2 ; 5 tirages chacun ; les autres points de 100 Mio ne sont pas
recoupés : NOT RUN, faute de temps machine). Blocs ouverts au plus 58 à 60 (≤ 2W) même pour
A-r1-main2 en un passage. Le recoupement ne cherche pas l'ε minimal propre à `vq-rx` (RaptorQ
décode souvent dès K symboles : il est au plus égal à celui du modèle, non mesuré).

Lecture :

- **ε = 10 % suffit sur les trois rafales sur support rejouées** (ε minimal 0 à 5 % ; pertes
  ESTIMÉES en REJEU coset, une rafale par condition) et jusqu'à 3 % de pertes indépendantes (8 à
  9 %), en UN passage, aux deux tailles. Ce n'est pas un « défaut sûr » démontré : au code 3 sur
  A-r2, la marge est d'un demi-point au-dessus de l'ε minimal (24 / 30 à 3,5 %), et 30 / 30 sur
  des pertes indépendantes borne seulement le taux d'échec à 9,5 % (Clopper-Pearson unilatéral à
  95 %). Il ne tient pas pour la tenue à la main (16 à 25 %), qui n'est pas un cas d'usage
  (décision 2).
- **ε recommandé, PROVISOIRE** (règle fixée AVANT la campagne de débit : 30 / 30 en un passage
  pour 1 % de pertes indépendantes ET les trois rafales sur support, aux deux tailles et deux
  fenêtres, arrondi à la grille ; mais choisi et jugé sur les mêmes balayages et une seule rafale
  au cadrage serré, à recalculer sur les rafales FF1 de la séance B) : **S 4 %, R 4 %, id 2 6 %,
  T 6 %**. Garder 10 % par défaut tant qu'une seule
  rafale au cadrage serré existe coûte 3,2 à 4,7 % de débit utile à 100 Mio (§7) et rien avec une
  fenêtre unique à 30 Mio.
- **Règle D5** : elle borne à 3 σ les pertes d'UN chunk ; exiger le fichier entier (120 à 400
  chunks) sur 30 tirages demande davantage : D5 est **légèrement optimiste** pour des pertes
  indépendantes (écart + 0,2 à + 2,2 points, le plus grand à 100 Mio et m = 5 ou 6 ; 21 cas sur 36
  à ± 1 point au sens strict, 21 en arrondissant). Face aux motifs rejoués, elle est le plus
  souvent **prudente** : A-r2 au code 3 (1,87 % de pertes, en grappes) demande 4 à 5 % pour 5,8 %
  prédits ; A-r1-main2 (12,2 %, états entiers jamais vus, un état sur trois à cinq dans les 40 %
  finaux de la rafale) 16 à 22 % pour 21 à 25 % prédits, **sauf R à 100 Mio** : 25 % exigés pour
  22,0 % prédits (+ 3 points ; 22 % ne donne que 28 / 30, 20 % 3 / 30 : minimum réel entre 22 et
  25 %, la grille étant de 2 à 3 points à ce niveau). Ces grappes réelles sont courtes et dispersées par la fenêtre (un état perdu retire au
  plus un bloc à chaque chunk de la fenêtre) ; une grappe de dizaines d'états consécutifs n'a pas
  été observée et n'est pas couverte par cette conclusion.

### 6.1 Seuil de pertes indépendantes couvert en un passage, par réglage (ajout après relecture)

La table ε de D5 n'avait pas de colonne m = 6 (réglage T, décidé depuis). SIMULATION, modèle de
comptage, 30 Mio (120 chunks), une seule fenêtre W = 128 (configuration de la séance B), un tour,
30 graines par point (`seuils_m6.csv`, script `seuils_m6.py`), réussites en un passage ; entre
parenthèses, l'ε de la règle D5 à 3 σ (CALCUL, K = 1 026) :

| Pertes indépendantes p | S, ε 10 % | R, ε 10 % | T, ε 10 % | S, ε 6 % | R, ε 6 % | T, ε 6 % |
|---|---|---|---|---|---|---|
| 1 % | 30 / 30 (3,2) | 30 / 30 (3,3) | 30 / 30 (4,1) | 30 / 30 | 30 / 30 | 30 / 30 |
| 2 % | 30 / 30 (5,0) | 30 / 30 (5,3) | 30 / 30 (6,4) | 30 / 30 | 29 / 30 | 30 / 30 |
| 3 % | 30 / 30 (6,4) | 30 / 30 (6,8) | 30 / 30 (8,2) | 23 / 30 | 18 / 30 | **7 / 30** |
| 4 % | 30 / 30 (8,2) | 30 / 30 (8,4) | 30 / 30 (9,9) | 0 / 30 | 0 / 30 | 0 / 30 |
| 5 % | 28 / 30 (9,6) | 29 / 30 (10,3) | **19 / 30** (11,7) | 0 / 30 | 0 / 30 | 0 / 30 |
| 6 % | 18 / 30 (11,1) | 5 / 30 (11,9) | 7 / 30 (13,5) | 0 / 30 | 0 / 30 | 0 / 30 |

Lecture : au réglage T, **ε = 10 % couvre ≈ 4 % de blocs perdus indépendants** en un passage
(3 σ : 4,1 %), pas 5 % ; **ε = 6 % (recommandé provisoire) ne couvre que ≈ 2 %** (3 σ : 1,9 %).
La phrase de D5 « 10 % couvre 5 % » ne vaut qu'au réglage S en CALCUL (et 28 / 30 seulement en
simulation du fichier entier). C'est à ce seuil, et non à 10 %, que se comparent les pertes de
blocs de la séance B au réglage T (avec une fenêtre unique et un carrousel continu, des pertes
au-delà du seuil ne font pas échouer le transfert : elles l'allongent, §7.3).

## 7. Débit UTILE de fichier (SIMULATION sur motif REJOUÉ, `debit_utile_c*.csv`)

Récepteur `vq-rx`, émission sans borne de tours, 10 tirages (décalages du motif) par point, SHA-256
identique dans 360 exécutions sur 360 (10 décalages d'une même rafale par point, pas 10 tirages
indépendants). Motif de la rafale du soir au code simulé : tenue 8 à 14,946 états/s, tenue 6 à
19,958 états/s. Médianes (min = max à ± 2 états près : T, 30 Mio, W = 128 donne 352 à 354).

### 7.1 Kio/s utiles (durée d'émission jusqu'au décodage complet)

| Réglage, cadence | NET du rapport HR (ε 10 %) | 30 Mio, W = 128 (une fenêtre) | 30 Mio, W = 64, ε rec. / 10 % | 100 Mio, W = 64, ε rec. / 10 % |
|---|---|---|---|---|
| R (id 1), 14,946 | 891,6 | 979,0 (31,38 s) | 956,5 / 931,3 | 943,6 / 899,2 |
| id 2, 14,946 | 1 013,6 | **1 111,7** (27,63 s) | **1 077,8 / 1 057,9** | **1 056,2 / 1 020,3** |
| **T (id 3), 14,946** | 1 196,7 | **1 304,4** (23,55 s) | **1 268,3 / 1 240,9** | **1 243,3 / 1 203,2** |
| R (id 1), 19,958 | 1 190,6 | **1 307,3** (23,50 s) | **1 277,3 / 1 243,6** | **1 260,0 / 1 200,8** |
| id 2, 19,958 | 1 353,6 | 1 484,5 (20,69 s) | 1 439,2 / 1 412,7 | 1 410,4 / 1 362,5 |
| T (id 3), 19,958 | 1 598,0 | 1 741,8 (17,64 s) | 1 693,7 / 1 657,1 | 1 660,2 / 1 606,7 |

(ε recommandé : R 4 %, id 2 et T 6 % ; avec W = 128, ε n'a aucun effet mesurable : même nombre
d'états à ε rec. et à 10 %.) **Verdict : 1 024 Kio/s utile de fichier est atteint en SIMULATION du
transport sur les pertes estimées en REJEU coset de la rafale du soir (quasi nulles : c'est le débit
sans perte du transport) par le réglage T en tenue 8 (1 203 à
1 304 Kio/s selon taille, fenêtre et ε), par id 2 en tenue 8 sauf à 100 Mio avec ε = 10 % (1 020,3),
et par tous les réglages ≥ R en tenue 6.** Conditions : téléphone sur support, cadrage ≥ 1,0 par
la hauteur, HDR coupé (conditions de la rafale du soir), pertes de blocs telles que rejouées en
coset (0 à 0,006 % : la rafale est presque sans perte au code 2/3), écran à 120 Hz exacts ; non
établi : tenue dans le temps, autre cadrage, trame FF1 réelle (bandeau, bourrage, brouillage), temps
réel sur le téléphone.

### 7.2 Écarts au NET calculé (CALCUL sur les états simulés)

Le débit utile DÉPASSE le NET du rapport des hauts rendements, pour trois raisons mesurées ici :

1. **La réserve ε n'est pas consommée quand les pertes sont faibles.** Un chunk est décodé dès K
   symboles (RaptorQ : 1 025 ou 1 026), pas à `Q` ; le NET la déduit entièrement. Surcoût effectif
   (symboles émis ÷ C·K − 1) : 0,3 à 1,0 % avec une fenêtre unique, 2,6 à 6,2 % à W = 64 (30 Mio),
   3,9 à 9,4 % à 100 Mio (7 fenêtres : la réserve est dépensée dans les 6 premières, pas dans la
   dernière : surcoût ≈ ε·(G − 1)/G).
2. **Le 0,998 du NET** (Merkle et arrondi de K à 1 026) vaut 0,999 à 30 Mio (K = 1 025).
3. **Amorçage, manifeste, dernier chunk, queue** : le manifeste est reçu au premier état (bloc 0) ;
   le dernier chunk (30 Mio et 100 Mio : chunks entiers ; la taille non multiple est testée en
   §4) ne coûte rien de plus ; la queue 95 % → fin vaut 0 à 9 états (≤ 0,6 s) quand ε couvre ; le
   dernier état entamé est compté en entier. Sans perte, le minimum CALCULÉ est `C·K / symboles par
   état` = 348,4 états au code 3 pour 30 Mio ; la simulation en compte 352 (+ 1 %).

### 7.3 Autres motifs réels (code 3 et R, `debit_utile_autres_rafales.csv`)

Même méthode, 10 tirages, SHA-256 identique 240 / 240. A-r2 rejoué à 14,83 états/s (sa cadence
mesurée), A-r1-main2 à 14,946. Kio/s utiles, médianes, ε = 6 % / 10 % :

| Motif | Réglage | 30 Mio, W = 128 | 30 Mio, W = 64 | 100 Mio, W = 64 |
|---|---|---|---|---|
| A-r2 (cadrage 0,843, 1,87 % de pertes au code 3) | T | **1 249,9** / 1 249,9 | **1 241,4 / 1 218,1** | **1 228,1 / 1 190,1** |
| A-r2 | R | 967,3 / 967,3 | 939,3 / 922,2 | 920,9 / 892,2 |
| A-r1-main2 (à la main, 12,2 %) | T | **1 095,8 / 1 094,5** | 807,6 / 784,2 | 662,1 / 636,6 |
| A-r1-main2 | R | 867,1 / 865,5 | 600,6 / 585,6 | 492,6 / 475,6 |

Lecture : au cadrage large d'A-r2, le réglage T dépasse encore 1 024 Kio/s utiles en simulation
(1 190 à 1 250). Avec la tenue à la main, ε ≤ 10 % ne couvre pas les pertes : à W = 64, des chunks
attendent le tour suivant (surcoût effectif 63 à 107 %, débit divisé par 1,6 à 1,9) ; **avec une
fenêtre unique (30 Mio, W = 128), il n'y a pas de tour à attendre** (le tourniquet continue de
servir tous les chunks) et T garde 1 095 Kio/s : la fenêtre unique est aussi le remède le plus
simple contre les pertes non couvertes quand le fichier tient en 128 chunks. La tenue à la main
reste hors du cas d'usage (décision 2) : ce chiffre ne l'y fait pas entrer (une seule rafale,
pertes de couverture d'origine non maîtrisée).

## 8. Fichier, fenêtre et passage unique (séance B)

- **30 Mio = 120 chunks > W = 64** : deux fenêtres équilibrées de 60 chunks (et non 64 + 56). Le
  carrousel se comporte comme prévu à la frontière : la première fenêtre reçoit son quota complet
  (ε compris) avant que la seconde commence ; les blocs ouverts restent ≤ 60.
- **Coût d'un passage unique** (une rafale = un seul passage ; rien ne rattrape un chunk manqué) :
  états nécessaires sans perte (modèle de comptage, `epsilon_balayage.csv`, ε = 0) : S 714
  (47,8 s), R 470 (31,4 s), id 2 413-414 (27,7 s), **T 352 (23,6 s)** à 14,946 états/s ; avec 1 %
  de pertes et ε = 4 % : R 482-487, T 361-366 états. **Une rafale de 31 s (463 états) suffit au
  code 3 (marge ≈ 30 %) et au code 2, PAS au code 1 en tenue 8** (31,4 s nécessaires sans perte) :
  pour la séance B au réglage R en tenue 8, prévoir ≥ 36 s ou ≈ 26 Mio ; au réglage T, 30 Mio
  tiennent.
- **La fenêtre W = 64 pénalise un transfert en un seul passage** : avec deux fenêtres, la réserve ε
  de la première est entièrement émise avant que la seconde commence (370 états contre 352 au code
  3 et ε = 10 % ; 493 contre 469 au code 1) : − 2,3 à − 4,9 % de débit utile (§7.1). Le remède le
  plus simple, mesuré : **une seule fenêtre couvrant tout le fichier quand C ≤ 128** (`--window
  128`, borne du cache d'encodeurs de l'émetteur, 128 encodeurs ≈ 100 Mo) : 352 états quel que soit
  ε, blocs ouverts 120 (≤ 2W). Au-delà de 128 chunks (100 Mio : 400), W = 64 reste nécessaire
  (cache de l'émetteur, suivi du récepteur) et ε doit rester mesuré. Le succès en un passage avec
  W = 128 n'est pas meilleur qu'avec W = 64 face aux pertes (ε minimal égal à ± 1 point, §6).
- Recommandation pour la séance B : réglage T, tenue 8, 30 Mio, **W = 128 (une fenêtre)**,
  ε = 6 à 10 % (sans effet sur la durée avec une fenêtre unique ; il fixe seulement la longueur du
  tour), rafale ≥ 31 s ; décodage hors ligne par `fast-decode` (L6).

## 9. Rattrapage ρ et queue (`queue_comptage.csv`, `queue_comptage_eps6.csv`, `queue_vqrx.csv`)

100 Mio, W = 64, 30 tirages (modèle de comptage) puis 3 tirages `vq-rx`. Débit utile à
14,946 états/s, médiane [minimum] ; queue 95 % → fin, médiane / maximum (états).

| Code, pertes, ε | ρ = 0 | ρ = 5 % | ρ = 10 % |
|---|---|---|---|
| R, 1 %, 10 % | 897,1 [895,5], queue 3 / 6 | 855,5 [854,5], 3,5 / 6 | 800,3 [799,2], 4 / 7 |
| R, 5 %, 10 % | 888,6 [**478,0**], 8,5 / **1 489** | 848,4 [793,4], 8 / 132 | 793,8 [783,7], 8,5 / 33 |
| R, A-r1-main2, 10 % | 476,4 [474,1] | 492,5 [454,3] | 719,5 [619,1] |
| T, 1 %, 10 % | 1 199,4 [1 198,5], 3 / 5 | 1 138,7 [1 136,2], 3 / 6 | 1 077,8 [1 076,3], 3 / 5 |
| T, 5 %, 10 % | 723,6 [**639,0**], **838 / 1 115** | 1 129,1 [1 080,1], 6,5 / 68 | 1 068,8 [1 051,9], 7 / 29 |
| T, A-r1-main2, 10 % | 636,8 [636,4] | 606,4 [605,4] | **948,5** [912,6] |
| T, 1 %, 6 % | 1 239,2 [1 235,2] | 1 175,5 [1 173,7] | 1 113,1 [1 110,6] |
| T, 5 %, 6 % | 662,3 [661,4] | 1 022,4 [874,6] | 1 047,9 [983,0] |
| T, soir t8, 6 % | 1 243,3 [1 242,3] | 1 180,0 | 1 117,1 [1 116,3] |

Blocs ouverts au plus : 58 à 60 quand ε couvre (tous ρ, après correction du défaut 2) ; jusqu'à
400 quand ε ne couvre pas. Recoupement `vq-rx` : 36 exécutions sur 36 réussies (SHA-256 identique ; codes 1 et 3 × 5 % de pertes et
A-r1-main2 × ρ = 0, 5, 10 %, 3 tirages). Mêmes tendances que le modèle de comptage ; à la limite
de couverture, `vq-rx` (RaptorQ réel, décodage souvent dès K symboles) est plus favorable que le
modèle (K + 2) : code 3, 5 % de pertes, ρ = 0 : 1 286, 1 287 et 2 028 états (queue 6, 7 et 747)
contre 2 119 états médians au modèle ; avec ρ = 5 % : 1 355 à 1 357 dans les deux cas.

Lecture : quand ε couvre les pertes, la queue est de quelques états et ρ ne coûte que du débit
(≈ 1 % par point de ρ). Quand les pertes dépassent ε (5 % au code 3 : D5 demande 11,7 %), sans
rattrapage un chunk manqué attend le tour suivant (queue de 838 états médians, 56 s) ; ρ = 5 %
ramène le pire cas de 2 395 à 1 417 états. **ρ fixé à 0 par défaut** (les réglages du produit ont
un ε qui couvre les pertes mesurées) ; ρ = 5 % est l'option à prendre si les pertes sont
inconnues ou peuvent dépasser ε (multi-fenêtres seulement : avec une fenêtre unique, ρ n'a pas
d'objet).

## 10. Réserves et non établi

- Rien n'est physique : aucune trame FF1 filmée ; les motifs de pertes viennent d'UN rejeu coset
  (codes jamais affichés, succès jugé contre les bits affichés), d'une rafale au cadrage serré, d'un
  téléphone, d'une heure ; répétés cycliquement, ils ne représentent ni la dérive dans le temps ni
  une longue grappe d'états perdus.
- Les blocs « reçus » sont remis tels que l'émetteur les a produits : le rendu, le front,
  l'étalonnage, le LDPC, le CRC et l'ingestion au rythme réel ne sont pas simulés (sauf par le motif
  de pertes) ; un bloc faux accepté par le CRC (jamais observé) n'est pas simulé.
- Modèle de comptage : K + 2 symboles par chunk ; `vq-rx` (RaptorQ réel) décode souvent à K, donc
  le modèle est un peu plus exigeant ; recoupement §6.
- Durées murales et débits d'ingestion : machine chargée ; le critère de 20 000 symboles/s dépend
  de la charge (8 341 au pire sous la campagne ; mesure isolée en §5).
- Écran à 120 Hz exacts (14,946 et 19,958 états/s mesurés) ; à 115,8 Hz, retirer 3,5 %.
- Tenue 6 : 160 états rejoués seulement ; à rejouer sur ≥ 500 états avant adoption (décision 3).
- Non établi : comportement face à une grappe longue d'états perdus ; tenue 6 et code 3 sur trame
  réelle ; ingestion au rythme réel sur le téléphone (L6, L8).

## 11. Validation (TEST)

Sur l'arbre final (binaire de campagne `vorqalux-L4c.exe` = arbre final ; machine chargée) :

- `cargo fmt -p vq-softfec -p vq-fast -p vq-sched -p vq-rx -p vorqalux -- --check` : propre (les
  fichiers neufs ont été formatés un par un par `rustfmt` ; les fichiers CRLF de `vq-rx` ne sont
  pas reformatés : `crates/rx/src/lib.rs`, seul fichier CRLF touché, garde ses CRLF).
- `cargo clippy --workspace --all-targets --offline -- -D warnings` : aucun avertissement.
- `cargo test --workspace --offline --no-fail-fast` : **636 réussis, 0 échec, 17 ignorés**
  (référence 621 / 0 / 17 ; + 15 : 7 tests unitaires de `vq_sched::fast`, 8 tests de
  `crates/rx/tests/ff1_transport.rs` ; tests existants étendus au code 3 décidé :
  `ff1_hostile.rs`, tests de table de `vq-softfec` et de `vq-fast`). Tests P0, `joint`, vecteurs
  figés : inchangés et réussis.
- Outil hors workspace `crates/fast/labreplay` : compilé (`--release --offline`,
  `CARGO_TARGET_DIR=.target/ff1-labreplay`, `Cargo.lock` du labo copié puis supprimé).
- Fins de ligne : `git diff --stat` et `git diff --stat --ignore-cr-at-eol` concordent ; fichiers
  neufs en LF. Confidentialité : aucune adresse, aucun nom de compte, aucun chemin d'utilisateur
  dans les fichiers ajoutés ; aucune image ; pièces < 1,5 Mo chacune.

## 12. Commandes et pièces

```text
python -I -X utf8 research/reports/data/ff1_L4/motifs.py --hr D:/dev/VORQALUX/work/ff1/HR --out research/reports/data/ff1_L4/motifs
python -I -X utf8 research/reports/data/ff1_L4/campagne.py d5 --out research/reports/data/ff1_L4
python -I -X utf8 research/reports/data/ff1_L4/campagne.py epsilon  --bin vorqalux.exe --motifs …/motifs --work W --out O --jobs 6
python -I -X utf8 research/reports/data/ff1_L4/campagne.py valider  … --validate-draws 10 --validate-draws-100 10
python -I -X utf8 research/reports/data/ff1_L4/campagne.py debit    … --codes 3 --patterns soir_t8,soir_t6 --eps-list 0.06,0.10 --draws 10
python -I -X utf8 research/reports/data/ff1_L4/campagne.py queue    … --codes 1,3 --conds p=0.01,p=0.05,main2_t8 --receiver count [--eps 0.06]
python -I -X utf8 research/reports/data/ff1_L4/campagne.py criteres … --jobs 3
vorqalux fast-logical --size 30Mio --work DIR --code 3 --window 128 --loss-pattern …/motifs/soir_t8_c3.csv
```

Binaires de campagne (release, figés hors dépôt dans `D:/dev/VORQALUX/work/ff1/L46/L4/bin/`) :
`vorqalux-L4b.exe` (balayage d'ε, critères : ρ = 0, identique au binaire final pour ρ = 0),
`vorqalux-L4c.exe` (arbre final : débits, queue, recoupement). Le premier balayage (binaire
`L4a`, avant correction du défaut 1) est écarté.

## 13. Relecture adverse : ce qui a changé (2026-12-04)

Constats des trois relecteurs revérifiés par le correcteur ; tous fondés. Chiffres et phrases
corrigés plus haut (§1, §3, §5, §6, §7, §9), pièces régénérées ou ajoutées (`seuils_m6.*`).

- **Critères** (§1, §5) : « SHA-256 identique dans tous les cas » est **partiellement atteint**
  (1 Gio : 1 cas sur ≈ 9, le reste NOT RUN ; 1 Mio : 28 cas effectifs sur 36, les 8 cas
  « reprise » n'ayant déclenché aucune reprise ; 100 Mio : la plupart des cas au seul code 3) ;
  « ε à ± 1 point de D5 » : **20 cas sur 36** au sens strict (21 en arrondissant + 1,03), non
  atteint ; la reprise de l'émetteur n'existe qu'en simulation (l'émetteur produit ne sauvegarde
  pas son carrousel).
- **Statistique** (§1, §6, §7) : les « 30 tirages » et « 10 tirages » sur motif réel sont des
  DÉCALAGES circulaires d'une même rafale ; « défaut sûr » remplacé par « suffisant sur les trois
  rafales sur support rejouées » ; « pertes réellement mesurées » par « pertes estimées en REJEU
  coset » ; borne de Clopper-Pearson publiée (30 / 30 → échec ≤ 9,5 % à 95 %) ; ε recommandé
  qualifié de PROVISOIRE ; marge d'un demi-point au code 3 sur A-r2 ; le 1 304,4 Kio/s du soir est
  le débit sans perte du transport (motif quasi sans perte, cadence mesurée avec `lab-tx`).
- **Règle D5** : prudente face aux motifs SAUF R à 100 Mio sur A-r1-main2 (+ 3 points) ; résolution
  de la grille corrigée (0,5 / 1 / 2 à 3 points).
- **Petites inexactitudes** : « 5 tirages vq-rx » → 3 (§9) ; « ± 1 état » → ± 2 (352 à 354).
- **Seuil couvert au réglage T** (§6.1, nouveau) : ε = 10 % couvre ≈ 4 % de pertes indépendantes
  en un passage (19 / 30 à 5 %), ε = 6 % ≈ 2 % ; colonne m = 6 ajoutée à la table D5 de l'ADR.
- **Rebouclage des ESI** (§3, code) : « ≈ 6 700 tours, des années » était faux (7 358 tours,
  ≈ 53 h pour 30 Mio, 1,8 h pour 1 Mio) ; sans rattrapage (défaut), les tours utilisent désormais
  tout `[0, 2²⁴)` : 14 716 tours au code 3 (≈ 4,4 jours pour 30 Mio, 3,6 h pour 1 Mio) ; rien ne
  change avant le rebouclage (aucune campagne ne l'atteint) ; test ajouté.
- **Tests de non-régression ajoutés** (TEST) : `crates/rx/tests/ff1_transport.rs`
  `multi_window_file_with_losses_and_catchup` (130 chunks, W = 64, 3 fenêtres, 3 % de pertes,
  ρ = 0 puis 5 %, blocs ouverts ≤ 2W), `seance_b_configuration_single_window_late_arrival_replayed_losses`
  (120 chunks, code 3, W = 128, arrivée à l'état 60, motif A-r2 rejoué : SHA-256 identique, 352 à
  400 états, blocs ouverts ≤ 256), `interleaved_sessions_keep_their_own_tags` (deux fichiers dont
  les états alternent ; la mutation « étiquette de la première session connue » le fait échouer :
  vérifié, fichier restauré à l'empreinte d'origine) ; `vq_sched::fast`
  `without_catchup_tours_use_the_whole_esi_space` ; tests unitaires de `fast-logical` (lecture
  d'un motif, décalage et rebouclage, modèle de comptage et conversion en Kio/s, concordance
  `vq-rx` / comptage sur le même tirage à 3 % de pertes, INCOMPLETE en émission bornée). Les
  fichiers temporaires des tests du transport vont sous `CARGO_TARGET_TMPDIR` (D:), plus sous le
  répertoire temporaire système. Non fait : test du script `motifs.py` (le relecteur a vérifié
  qu'il régénère des motifs identiques, REJEU) et test de commande des codes de sortie de
  `fast-logical` (codes communs à `fast-decode`, testés par le binaire).
- **Validation après corrections** (TEST, machine chargée) : `cargo fmt -p <crate> -- --check`
  propre sur vorqalux, vorqalux-tx, vq-sched, vq-rx, vq-fast, vq-softfec (fichiers touchés formatés
  un par un par `rustfmt`, aucun fichier CRLF réécrit) ; `cargo clippy --workspace --all-targets
  --offline -- -D warnings` propre ; `cargo test --workspace --offline --no-fail-fast` : **676
  réussis, 0 échec, 17 ignorés** (référence avant le workflow 621 / 0 / 17 ; avant la relecture
  663 / 1 / 17 ; + 12 tests ; le test temporel `long_trace_analysis_is_not_quadratic` a réussi
  dans ce passage, ce qui ne le rend pas stable) ; un test unitaire de `fastsynth.rs` (répertoire
  temporaire seul changé après le lancement de la suite) relancé seul : réussi ; `labreplay`
  compile ; essai croisé `research/tools/ff1_croise.sh` refait (5 essais, PASS) ; `git diff --stat`
  identique avec et sans `--ignore-cr-at-eol`.
