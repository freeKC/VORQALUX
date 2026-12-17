# Entonnoir de débits du pipeline (contrat normatif)

Version du contrat : `funnel_version = 1`. Code de référence : `crates/rx/src/funnel.rs`
(`Funnel`, `PhyCounters`, `FunnelGeometry`, `FunnelRates`) ; tests :
`crates/rx/tests/funnel.rs`. Objet `emission` : `emission_version = 1`
(`apps/desktop/src/emission.rs`) ; sortie de l'analyse : `analysis_version = 1`
(`apps/cli/src/trace_analysis.rs`). Mis en accord le 2026-12-02 avec le code de ces lots
(commit `235c5ff` et raccords de `research/reports/M4_instrumentation_analyse.md` §8) : les §5,
§6 et §7.4 à §7.6 décrivent ce que les programmes écrivent réellement.

Ce document définit, une fois pour toutes, comment le pipeline produit est mesuré de
l'affichage jusqu'aux octets uniques reconstruits et prouvés par Merkle : les champs, leurs
sources, les invariants, les formules des débits, ce que chaque débit ne dit pas, et les
conventions que suivent le récepteur (trace JSONL), l'émetteur (bilan de l'application `vorqalux`, ex-`vorqalux-tx`) et
l'analyse (`vorqalux-lab analyze-trace`). Il est écrit au niveau transport/trace : P0 n'en est que
le premier utilisateur, les tailles propres à un profil passent par `FunnelGeometry`.

Rappels : transmission **unidirectionnelle** écran → caméra ; aucun canal de retour, aucun
réseau. Les journaux de l'émetteur et du récepteur sont des instruments locaux, rapprochés
**après coup** sur le PC d'analyse. Une simulation (logique ou optique `vq-sim`) n'est jamais une
mesure physique ; la nature de chaque chiffre accompagne le chiffre.

## 1. Règles générales

- Un relevé `Funnel` est **cumulé** depuis l'ouverture du récepteur (`Receiver::open`) : tous les
  champs sont des compteurs `u64` monotones, sauf quatre **niveaux** de la session active
  (`chunks_verified`, `bytes_verified`, `bytes_verified_optical`, `bytes_verified_resumed`), remis
  à zéro à un changement de session et diminués par une révocation.
- Une grandeur non mesurée vaut `null`, jamais 0. `vq-rx` ne remplit que ce qu'il compte
  lui-même ; l'appelant complète les champs marqués « appelant ».
- Aucun champ n'est déduit d'un autre par estimation ; aucun événement n'est compté dans deux
  champs d'une même partition (les sous-ensembles sont signalés : « ⊂ »).
- Lecture tolérante : `#[serde(default)]`, champ absent = valeur par défaut, champ inconnu
  ignoré. Évolution du contrat par **ajout** seulement ; `funnel_version` augmente.
- Construction sans allocation (entiers et `Option<u64>`), à chaque ligne de trace.

## 2. Champs de `Funnel`

Colonne « par » : `rx` = rempli par `Funnel::from_counters` / `from_progress` à partir du
compteur source ; `appelant` = `null` tant que l'appelant (FFI Android, CLI) ne l'a pas rempli.

### 2.1 Étage 0 : capture et PHY (`appelant`, via `Funnel::set_phy(&PhyCounters)`)

| Champ JSON | Définition | Source conseillée (FFI, `Telemetry`) |
|---|---|---|
| `phy_frames_seen` | images remises à la couche capture, quelle que soit leur issue | `frames_paused + frames_busy + frames_invalid + demod_panics + frames_processed` |
| `phy_frames_demodulated` | images démodulées jusqu'au rapport | `frames_processed` |
| `phy_frames_locked` | images démodulées avec écran accroché | `frames_locked` |
| `phy_lane_tiles_active` | couples (tuile, voie) à voie active (pilotes) | `Σ lanes[].tiles_active` |
| `phy_rs_attempts` | couples (tuile, voie) où RS + CRC a été tenté | `Σ lanes[].attempted` |
| `phy_packets_valid` | paquets RS + CRC valides rendus par le démodulateur, **recaptures comprises** | `Σ lanes[].crc_ok` |
| `phy_rs_failures` | tentatives sans paquet valide (RS ou CRC, indistinguables) | `Σ lanes[].rs_crc_failures()` |
| `phy_low_snr` | couples (tuile, voie) actifs, sous le seuil de SNR, sans paquet valide | `Σ tiles[].low_snr[]` (images verrouillées seulement, comme `tiles`) |
| `phy_rs_corrected_bytes` | octets corrigés par RS sur les paquets valides | `Σ lanes[].rs_corrected_bytes` |
| `phy_packets_dropped` | paquets valides jamais remis au récepteur | `packets_backlog_dropped` (+ troncature à `MAX_PACKETS_PER_FRAME` si elle devient possible) |

### 2.2 Étage 1 : paquets remis au récepteur

| Champ JSON | Par | Définition (compteur source) |
|---|---|---|
| `packets_accepted` | rx | paquets V1 aux champs valides remis à `ingest_v1`, pause comprise (`packets_accepted`) |
| `packets_invalid` | rx | paquets ou symboles aux champs invalides (`packets_invalid`) |
| `packets_ignored_paused` | rx | paquets reçus pendant la pause, ignorés (`packets_ignored_paused`) ⊂ acceptés en V1 |
| `packets_idle` | rx | paquets de bourrage, V1 et bulk (`packets_idle`) |
| `packets_manifest` | appelant | paquets V1 de type manifeste, issue ≠ `Invalid`/`Paused` (d'après `PacketV1::ptype`) ; **non disponible dans vq-rx** |
| `packets_data` | appelant | idem, type données ; **non disponible dans vq-rx** |
| `bulk_symbols_received` | rx | symboles complets du chemin bulk (`bulk_symbols_received`) |
| `bulk_manifests_received` | rx | manifestes complets du chemin bulk (`bulk_manifests_received`) |

Attention : `LaneRx::manifest_packets` de la FFI ne compte que le paquet qui **complète** un
manifeste ; il ne remplit pas `packets_manifest`.

### 2.3 Étage 2 : fragments V1 (données **et** manifeste)

| Champ JSON | Par | Définition (compteur source) |
|---|---|---|
| `fragments_new` | rx | fragment absent de l'entrée d'assemblage **courante** du symbole (`fragments_new`) |
| `fragments_duplicate` | rx | copie identique d'un fragment présent dans l'entrée (`fragments_duplicate`) |
| `fragment_conflicts` | rx | copie différente d'un fragment présent (`fragment_conflicts`) |
| `fragment_versions_refused` | rx | ⊂ `fragment_conflicts` : version de trop refusée (`fragment_versions_refused`) |
| `fragments_for_verified_chunks` | rx | fragment d'un chunk déjà VERIFIED, écarté avant assemblage (`fragments_for_verified_chunks`) |
| `fragments_evicted` | rx | fragments perdus à l'éviction LRU d'un symbole incomplet (`fragments_evicted`) |
| `fragments_persisted` | rx | fragments de sources incomplètes écrits sur disque (`fragments_persisted`) |
| `fragments_restored` | rx | fragments persistés relus pour amorcer un assemblage (`fragments_restored`) |

Doublon : le récepteur **ne peut pas distinguer** une recapture du même état affiché (même
image tenue, images successives) d'une réémission du même fragment par l'émetteur (cycle
suivant, manifeste répété tous les 16 slots) : les deux sont des `fragments_duplicate`.

### 2.4 Étage 3 : symboles complets

| Champ JSON | Par | Définition (compteur source) |
|---|---|---|
| `symbols_completed` | appelant | symboles de données complétés par l'assemblage V1 : issues `IngestOutcome::Symbol(o)` de `ingest_v1` avec `o ≠ InvalidBlock` ; **non disponible dans vq-rx** |
| `symbols_new` | rx | nouveau (bloc, ESI) écrit dans le magasin (`symbols_unique`) |
| `symbols_duplicate` | rx | copie identique d'un symbole déjà stocké (`symbols_duplicate`) |
| `symbol_conflicts` | rx | version différente d'un symbole stocké (`symbol_conflicts`) |
| `symbols_for_verified_chunks` | rx | symbole complet pour un chunk déjà VERIFIED : **inutile** (`symbols_for_verified_chunks`) |
| `symbols_after_complete` | rx | symbole d'une session terminée : inutile (`symbols_after_complete`) |
| `symbols_refused_block_full` | rx | refus : bloc au plafond de symboles (`symbols_refused_block_full`) |
| `symbols_refused_low_storage` | rx | refus : stockage insuffisant (`symbols_refused_low_storage`) |
| `symbols_refused_versions` | rx | ⊂ `symbol_conflicts` : version de trop (`symbols_refused_versions`) |
| `symbols_dropped_collision` | rx | jeté : collision de tag, paquets et symboles confondus (`symbols_dropped_collision`) |
| `symbols_invalid_block` | rx | bloc hors de 0..C, paquets et symboles confondus (`symbols_invalid_block`) |
| `symbols_completed_from_persisted` | rx | symboles complétés grâce à des fragments persistés (`symbols_completed_from_persisted`) |
| `symbols_restored` | - | symboles relus du disque : **non disponible** (`null`) ; voir `store_records_recovered` |
| `store_records_recovered` | rx | enregistrements relus des segments à la reprise, **symboles et fragments mêlés** (`segment_records_recovered`) |
| `prebuffer_buffered` | rx | symboles gardés avant manifeste confirmé (`prebuffer_buffered`) |
| `prebuffer_duplicates` | rx | doublons dans ce tampon (`prebuffer_duplicates`) |
| `prebuffer_drained` | rx | symboles du tampon remis à la session à la confirmation (`prebuffer_drained`) |
| `prebuffer_expired` | rx | symboles du tampon expirés (`prebuffer_expired`) |
| `prebuffer_overflow` | rx | symboles du tampon jetés par débordement (`prebuffer_overflow`) |

### 2.5 Manifestes et sessions

| Champ JSON | Par | Compteur source |
|---|---|---|
| `manifests_valid`, `manifests_repeated`, `manifests_rejected` | rx | mêmes noms |
| `sessions_created`, `sessions_resumed` | rx | mêmes noms |

### 2.6 Étage 4 : décodage et preuve

| Champ JSON | Par | Définition (compteur source) |
|---|---|---|
| `decode_attempts` | rx | reconstructions tentées (`decode_attempts`) |
| `decode_successes` | rx | reconstructions prouvées **et** commitées (`decode_successes`) |
| `decode_fec_failures` | rx | échecs RaptorQ (`decode_fec_failures`) |
| `merkle_failures` | rx | reconstructions refusées par la preuve Merkle (`merkle_failures`) |
| `quarantines` | rx | blocs mis en quarantaine (`quarantines`) |
| `chunks_committed` | rx | chunks prouvés et commités par ce récepteur, donc optiques (`chunks_committed`) |
| `commit_entries_replayed` | rx | entrées de `commits.log` rejouées à la reprise : chunks repris du disque (`commit_entries_replayed`) |
| `chunks_revoked` | rx | chunks révoqués (revérification) (`chunks_revoked`) |
| `chunks_verified` | rx | **niveau** : chunks VERIFIED de la session active (`Progress::chunks.verified`) |

### 2.7 Étage 5 : octets vérifiés (niveaux de la session active)

| Champ JSON | Par | Définition |
|---|---|---|
| `bytes_verified` | rx | somme exacte des longueurs des chunks VERIFIED (`Progress::verified_bytes`) |
| `bytes_verified_optical` | rx / appelant | part prouvée par ce récepteur depuis l'optique ; rx : `= bytes_verified` si `commit_entries_replayed = 0`, sinon `null` ; l'appelant la fixe par `set_verified_at_attach(at_attach)` |
| `bytes_verified_resumed` | rx / appelant | part reprise du disque : rx `0` si rien n'a été rejoué, sinon `null` ; appelant : `min(at_attach, bytes_verified)` |

`at_attach` = octets vérifiés de la session active au moment où l'appelant l'a rattachée
(FFI : `Attach::verified_at_attach`, déjà publié en `cache_verified_bytes`).

## 3. Invariants

Vérifiés par `crates/rx/tests/funnel.rs` sur de vraies sessions `vq-rx` (simulation logique).
« V1 seul » : aucun appel au chemin bulk.

| | Invariant | Conditions |
|---|---|---|
| I1 | `packets_accepted = packets_ignored_paused + packets_idle + packets_manifest + packets_data` | V1 seul |
| I2 | `packets_manifest + packets_data = fragments_new + fragments_duplicate + fragment_conflicts + fragments_for_verified_chunks` (`Funnel::fragments_routed`) | V1 seul ; sinon ajouter les paquets de données jetés pour collision de tag ou bloc invalide, comptés dans `symbols_dropped_collision` / `symbols_invalid_block` avec des événements de symboles |
| I3 | `symbols_new + symbols_duplicate + symbol_conflicts + symbols_for_verified_chunks + symbols_after_complete + symbols_refused_block_full + symbols_refused_low_storage ≤ symbols_completed + prebuffer_drained` | V1 seul ; égalité sans tampon avant manifeste, sans session suspendue ni erreur d'E/S |
| I4 | `symbols_new ≤ symbols_completed + prebuffer_drained` | V1 seul |
| I5 | `decode_attempts ≥ decode_successes + decode_fec_failures + merkle_failures`, égalité sans erreur d'E/S au commit ; `decode_successes = chunks_committed` | toujours |
| I6 | `phy_packets_valid − phy_packets_dropped ≥ packets_accepted + packets_invalid` | FFI : égalité une fois la file d'ingestion vidée (les paquets en vol entre thread caméra et thread de réception sont comptés côté PHY seulement) |
| I7 | `phy_packets_valid = phy_rs_attempts − phy_rs_failures` | définition FFI (`rs_crc_failures`) |
| I8 | `commit_entries_replayed = 0 ⇒ bytes_verified_optical = bytes_verified ∧ bytes_verified_resumed = 0` ; sinon les deux sont `null` côté rx | toujours |
| I9 | fin de transfert : `bytes_verified = file_size` (champ `size` de la ligne), `chunks_verified = chunk_count` | session complète |
| I10 | tous les champs hors niveaux sont monotones d'un relevé au suivant | même récepteur |

## 4. Débits et rendements

`Funnel::rates_since(&self, earlier, seconds, geom) -> FunnelRates`. Notation : `Δx` =
`x(self) − x(earlier)`. Un débit vaut `null` si `seconds` n'est pas fini et > 0, si une entrée
est `null` dans l'un des deux relevés, ou si un compteur a reculé (relevés de deux récepteurs).
Un rendement vaut `null` si son dénominateur est nul ou indisponible.

`FunnelGeometry` (P0 : `FunnelGeometry::v1_p0()`, tiré de `vq_wire::PacketV1` et
`ManifestV1::SYMBOL_SIZE`) :

| Champ | Sens | P0 |
|---|---|---|
| `codeword_bytes` | mot de code affiché (message + parité RS) | 96 (`PacketV1::WIRE_LEN`) |
| `packet_bytes` | paquet sorti de RS + CRC (en-tête, charge, CRC32C) | 60 (`PacketV1::MESSAGE_LEN`) |
| `fragment_payload_bytes` | charge utile d'un fragment | 32 (`PacketV1::PAYLOAD_LEN`) |
| `fragments_per_symbol` | fragments par symbole | 8 (`PacketV1::FRAGMENTS`) |
| `symbol_bytes` | symbole RaptorQ | 256 (`ManifestV1::SYMBOL_SIZE`) |

| Nom (exact) | Formule | Unité |
|---|---|---|
| `brut_affiche_octet_s` (émetteur, §6.2) | `Δ Σ_voies packets × codeword_bytes / durée d'affichage` | octet/s |
| `brut_recu_correct_octet_s` | `Δphy_packets_valid × codeword_bytes / s` | octet/s |
| `corrige_octet_s` | `Δphy_packets_valid × packet_bytes / s` | octet/s |
| `nouveaux_octet_s` | `Δfragments_new × fragment_payload_bytes / s` | octet/s |
| `doublons_octet_s` | `Δfragments_duplicate × fragment_payload_bytes / s` | octet/s |
| `inutiles_octet_s` | `Δfragments_for_verified_chunks × fragment_payload_bytes / s` | octet/s |
| `symboles_nouveaux_par_s` | `Δsymbols_new / s` | symbole/s |
| `symboles_doublons_par_s` | `Δ(symbols_duplicate + prebuffer_duplicates) / s` | symbole/s |
| `symboles_inutiles_par_s` | `Δ(symbols_for_verified_chunks + symbols_after_complete) / s` | symbole/s |
| `utile_final_octet_s` | `Δoctets prouvés par Merkle depuis l'optique / s` (règle ci-dessous) | octet/s |

`utile_final_octet_s`, octets optiques de l'intervalle :
1. `sessions_resumed` a changé : `null` (une reprise ajoute des octets venus du disque) ;
2. sinon `sessions_created` a changé : la session active est née dans l'intervalle, tous ses
   octets y ont été prouvés : `bytes_verified(self)` si `commit_entries_replayed` est inchangé,
   sinon `null` ;
3. sinon, si `bytes_verified_optical` est connu des deux côtés : sa différence ;
4. sinon, si `commit_entries_replayed` et `chunks_revoked` sont inchangés : `Δbytes_verified` ;
5. sinon `null`.

Rendements (sortie / entrée de chaque étage) :

| Nom | Sortie / entrée |
|---|---|
| `rendement_verrouillage` | `Δphy_frames_locked / Δphy_frames_demodulated` |
| `rendement_rs` | `Δphy_packets_valid / Δphy_rs_attempts` |
| `rendement_remise` | `Δ(packets_accepted + packets_invalid) / Δphy_packets_valid` (chemin V1) |
| `rendement_nouveaute` | `Δfragments_new / Δ(fragments_new + fragments_duplicate + fragment_conflicts + fragments_for_verified_chunks)` |
| `rendement_symboles` | `Δsymbols_new / Δsymbols_completed` |
| `rendement_decodage` | `Δdecode_successes / Δdecode_attempts` |
| `rendement_utile` | `octets optiques de l'intervalle / (Δfragments_new × fragment_payload_bytes)` |
| `rendement_global` | `octets optiques de l'intervalle / (Δphy_packets_valid × codeword_bytes)` |

Correspondance avec le labo (`research/lab/docs/METRIQUES.md`, mêmes noms quand le sens coïncide) :
`brut_affiche` et `brut_recu_correct` sont exprimés ici en octet/s (labo : bit/s, × 8) ;
`brut_recu_correct_octet_s` compte les mots de code **entiers** des paquets que RS + CRC a
acceptés (le récepteur produit ne connaît pas la vérité terrain, il ne peut pas compter les bits
justes avant code comme le labo) ; `corrige_octet_s` compte le message de 60 octets CRC compris,
le labo compte `k − 4` (sans CRC) : multiplier par 56/60 pour comparer ; `utile_final_octet_s`
est ici au niveau **fichier** (octets prouvés par Merkle), au niveau bloc RS dans le labo.

## 5. Ce que les débits ne disent pas

- **Recapture ≠ perte, recapture ≠ gain** : `brut_recu_correct_octet_s` et `corrige_octet_s`
  comptent chaque capture d'un même état affiché ; à cadence caméra supérieure à la cadence des
  états, ils peuvent dépasser `brut_affiche_octet_s`. Un paquet non reçu n'apparaît nulle part
  côté récepteur : la perte par paquet émis exige le rapprochement avec le journal de l'émetteur
  et l'identité des paquets reçus, que l'objet `funnel` ne porte pas ; elle passe par la ligne
  de trace `packets` (§6.1.2) et le calcul du §6.4.
- **Doublon ≠ réémission identifiable** : `fragments_duplicate` mêle recaptures, cycles suivants
  du carrousel et manifeste répété (1 slot sur 16) ; le récepteur ne peut pas les séparer.
  `packets_manifest` (appelant) borne la part du manifeste.
- `fragments_new` est « nouveau pour l'entrée d'assemblage courante » : après l'éviction LRU
  d'un symbole **déjà complet**, une recapture repasse en `fragments_new` et le symbole
  réassemblé en `symbols_duplicate` (test
  `recapture_after_assembly_eviction_is_new_fragments_but_duplicate_symbol`) ; après
  restauration de fragments persistés, une recapture est un doublon. `nouveaux_octet_s` borne
  donc par excès les fragments réellement inédits, et inclut les 8 fragments du manifeste.
- En V1, un symbole complet n'est livré qu'une fois par entrée d'assemblage : sans éviction,
  `symbols_duplicate` reste à 0, les doublons sont mesurés à l'étage fragments. De même, les
  données pour un chunk déjà vérifié sont écartées **au fragment** (`inutiles_octet_s`) ;
  `symboles_inutiles_par_s` ne voit que les symboles complets (bulk, tampon avant manifeste).
- `symboles_nouveaux_par_s` compte des symboles stockés, pas des symboles utiles : un bloc peut
  en stocker plus que K, et le décodage n'en consomme que K (environ).
- `utile_final_octet_s` progresse **par chunk entier** (256 Kio en P0) : sur des intervalles
  courts il est en marches ; seul un intervalle long ou le global a un sens de débit soutenu. Il
  exclut les octets repris du disque.
- Aucun débit n'inclut le temps d'acquisition ni la queue de fin de transfert, sauf s'il est
  calculé sur la fenêtre complète (§6.3 `global`).

## 6. Conventions pour les lots suivants

### 6.1 Récepteur (trace JSONL : FFI `crates/ffi/src/session/trace.rs`, CLI `apps/cli/src/trace.rs`)

- Champ ajouté `funnel` : objet `Funnel` sérialisé (§2), présent dans les lignes `progress`
  **sans voie** (`lane = null`, y compris la ligne `progress` finale d'arrêt de trace) et dans
  les lignes `complete` et `fail` ; `null` dans toutes les autres lignes (`start`, `lock`,
  `tiles`, `pause`, `resume`, lignes `progress` par voie).
- Construction : `Funnel::from_progress(&progress)`, puis `set_phy(&PhyCounters)` (§2.1, lu sous
  le même verrou que la télémétrie de la ligne), `packets_manifest`, `packets_data`,
  `symbols_completed` comptés au thread de réception (issue de `ingest_v1` et `ptype`, compteurs
  `u64` cumulés, sans allocation), `set_verified_at_attach(attach.verified_at_attach)` quand
  une session est rattachée. La CLI (simulation) remplit ce qu'elle sait et laisse `null` le
  reste.
- Aucun champ existant de `TraceRecord` n'est retiré ni renommé.

#### 6.1.1 Lignes `complete` et `fail`

Une ligne `complete` (et au plus une ligne `fail`) **par session** : le rattachement d'une autre
session sur le même handle (`RxCore::on_new_session`) les réarme. Deux fichiers reçus l'un après
l'autre sur un même handle donnent donc deux lignes `complete`, chacune avec l'entonnoir de sa
fin de session (`funnel.bytes_verified` = taille du fichier). Les traces de la CLI n'ont qu'une
session et une seule ligne finale.

#### 6.1.2 Ligne `packets` (extension : identité des paquets reçus)

Récepteur Android (`crates/vorqalux-rx/src/runtime/funnel.rs` depuis MIG-7a, auparavant
`crates/ffi/src/session/funnel.rs`, `PacketWindow`, configuration
`trace_packets`, active par défaut pendant une trace) : une ligne par seconde, écrite juste
après la ligne `tiles` de la même seconde, plus une à l'arrêt de la trace pour la fenêtre
entamée. `vorqalux-lab sim --trace … --progress N` écrit la même ligne à chaque relevé et à la fin
(même `PacketWindow` depuis MIG-7c ; auparavant une copie, `apps/cli/src/packets.rs`, même
sémantique). Identification et instant repris de la ligne
`progress` ; compteurs de progression et `funnel` à `null`. Champ `packets` :

| Champ | Définition |
|---|---|
| `window_start_ns`, `window_end_ns` | fenêtre `[début, fin)` des instants **d'ingestion**, sur l'horloge de la trace : `monotonic_ns` (Android), `sim_time_ns` (`vorqalux-lab sim`, dont la ligne porte aussi `sim_time_ns`) ; la fin d'une fenêtre est le début de la suivante |
| `ids_per_lane` | plafond d'identités suivies par voie et par fenêtre (4 096) |
| `lanes[]` | voies B, H, V, D, champs ci-dessous |

| Champ par voie | Définition |
|---|---|
| `lane` | `B`, `H`, `V`, `D` |
| `data` | paquets de données remis au récepteur pendant la fenêtre, hors issues `Invalid` et `Paused` |
| `data_distinct` | identités (bloc, ESI, fragment) distinctes parmi les paquets gardés |
| `data_first_seen` | parmi elles, identités absentes de la fenêtre **précédente** de la même voie |
| `data_recaptures` | `data − data_distinct − data_untracked` |
| `data_untracked` | paquets non classés, plafond d'identités atteint |
| `manifest`, `idle` | paquets de manifeste et de bourrage |
| `refused_or_paused` | issues `Invalid` ou `Paused` |

`Σ data_first_seen` sur une suite de fenêtres compte une fois chaque émission reçue d'un paquet,
même vue à cheval sur deux fenêtres, **tant qu'un même paquet n'est pas réémis sur la même voie
à moins de deux fenêtres** ; `data_distinct` et `data_recaptures` dépendent du découpage.
Invariants : `data = data_distinct + data_recaptures + data_untracked`,
`data_first_seen ≤ data_distinct ≤ data` ; Android : `Σ data` sur une trace =
`packets_data(fin de trace) − packets_data(début de trace)`. En effet, `packets_data`
(`CallerCounters`, §2.2) compte tout paquet ingéré depuis le démarrage du récepteur, alors que la
fenêtre `packets` naît à `start_trace`, est remise à zéro à `stop_trace` et n'existe que si
`trace_packets` est actif (`crates/ffi/src/session/rxcore.rs`). L'égalité `Σ data = packets_data`
ne vaut que pour une trace démarrée avant toute ingestion (cas de `vorqalux-lab sim`, seul vérifié par
test).

#### 6.1.3 Instantané JSON du récepteur Android (`funnel`, `funnel_rates`)

L'instantané (`nativeSnapshotJson`, `crates/ffi/src/session/snapshot.rs`) porte le même objet `funnel` et `funnel_rates` :
`window_ms` (5 000), `geometry`, `instant` (`rates_since` entre le relevé courant et le plus
ancien de moins de 5 s, `null` avant 0,5 s d'historique), `average`, `average_basis`,
`average_since_ms`, `average_until_ms`.

- `average` : `rates_since` entre un relevé de **base** et un relevé de **fin**, sur le temps de
  réception **actif** (pauses exclues). Base : relevé pris au **rattachement de la session
  active** (confirmation, reprise explicite, reprise automatique), ou au premier accrochage s'il
  est postérieur ; sans session rattachée, premier accrochage. `average_basis` vaut
  `temps_actif_depuis_rattachement_session` ou `temps_actif_depuis_premier_accrochage` ;
  `average_since_ms` date la base (ms de session). Une nouvelle session (autre manifeste) rebase
  le moyen : deux fichiers reçus sur un même handle ont chacun leur moyen.
- Fin : relevé figé au tour du thread de réception (période 50 ms) où tous les chunks de la
  session active sont prouvés ; `average_until_ms` le date ; `null` tant que la session n'est
  pas complète (la fin est alors l'instantané courant). Une révocation qui rend la session
  incomplète efface la fin. Le champ antérieur `throughput.verified_bytes_per_s_avg`, lui, court
  encore après la complétion.
- Comme `average` ne traverse jamais un rattachement, la règle 1 de `utile_final_octet_s` (§4)
  n'y rend pas `null` après une reprise automatique.

### 6.2 Émetteur (`vorqalux`, binaire nommé `vorqalux-tx` avant IND-I2-13)

Code de référence : `apps/desktop/src/emission.rs` (objet `emission`) et
`apps/desktop/src/txlog.rs` (journal). Le bilan JSON (`send --report`, `selftest --report`,
`simulate --report`) porte l'objet `emission` au premier niveau ; le journal par présentation
(`--txlog FICHIER.jsonl`, opt-in) porte une ligne `start`, une ligne `present` par présentation
réelle et une ligne `end` (qui répète l'objet `emission` final). Écriture hors du thread de
rendu : enregistrement de taille fixe déposé dans une file bornée (4 096 places) sans attente ;
file pleine ⇒ `journal_dropped += 1`, jamais de blocage ni d'allocation par image dans le thread
de rendu. Taille bornée par `--txlog-max-mb N` (Mo = 10⁶ octets, défaut 1 024, entier ≥ 1) :
au-delà, les lignes `present` ne sont plus écrites mais comptées dans `journal_truncated` ; les
lignes `start` et `end` sont toujours écrites.

Simulation sans écran (`vorqalux simulate`) : horloge de présentation simulée, **aucune heure
UTC** (`utc_start`, `utc_end` et `utc_ref` valent `null`), `source = "simulation"`.

Objet `emission` (compteurs cumulés depuis la première présentation de la diffusion) :

| Champ | Définition |
|---|---|
| `emission_version` | 1 |
| `run_id`, `profile`, `schedule`, `manifest_id` | identification (manifest_id en hexadécimal) |
| `geometry` | `FunnelGeometry` du profil émis |
| `tiles_per_state` | paquets par état d'une voie (P0 : 18) |
| `utc_start`, `utc_end` | horloge murale de la première / dernière présentation, déduite d'une ancre unique (QPC puis horloge murale lus l'un après l'autre avant la boucle de rendu) ; `null` en simulation |
| `first_present_ns`, `last_present_ns` | horloge monotone (QPC) de la première / dernière présentation |
| `duration_s` | `(last_present_ns − first_present_ns) / 1e9`, pauses comprises (N − 1 intervalles pour N présentations) |
| `paused_s` | somme des intervalles qui se terminent sur une présentation en pause |
| `presentations` | présentations effectuées |
| `presentations_paused` | présentations pendant la pause |
| `missed_refreshes` | rafraîchissements manqués estimés : `Σ (round(intervalle / période) − 1)` sur les intervalles > 1,5 période |
| `late_presentations` | intervalles > 1,5 période |
| `pipeline_underflows` | présentations sans présentation logique prête (état prolongé) |
| `journal_dropped` | lignes du journal par présentation perdues (file pleine) |
| `lanes[]` | une entrée par voie B, H, V, D (tableau ci-dessous) |
| `totals` | sommes des champs numériques de `lanes[]` |

Ajouts de `vorqalux` (débits côté émetteur uniquement, calculés sur `active_s`) :

| Champ | Définition |
|---|---|
| `active_s` | `duration_s − paused_s`, `null` si ≤ 0 |
| `brut_affiche_octet_s` | `totals.codeword_bytes / active_s` |
| `charge_utile_emise_octet_s` | `totals.payload_bytes / active_s` |
| `donnees_emises_octet_s` | `totals.packets_data × fragment_payload_bytes / active_s` |
| `source_emise_octet_s` | `totals.fragments_source × fragment_payload_bytes / active_s` : **émissions** |
| `symbols_source_distinct` | symboles sources **distincts** (bloc, ESI < K) dont le dernier fragment a été émis au moins une fois, toutes voies |
| `source_distincte_emise_octet_s` | `symbols_source_distinct × symbol_bytes / active_s` |
| `logical_presentations` | présentations logiques neuves effectivement présentées |
| `nominal_hz`, `clock`, `missed_refreshes_method` | contexte |
| `nature` | `ecran` ou `simulation, sans écran` (valeur historique) |
| `source` | `materiel` (écran réel) ou `simulation` (sans écran), mêmes mots que la trace du récepteur |
| `journal_truncated` | lignes `present` non écrites, taille maximale du journal atteinte |

Tous les débits valent `null` (jamais 0) si `active_s` est nul.

Par voie (`lanes[]`) et `totals` :

| Champ | Définition |
|---|---|
| `lane`, `active` | nom de la voie, voie émise |
| `states_displayed` | nouveaux états de la voie présentés (`BroadcastCounters::lane_updates`) |
| `states_prolonged` | présentations sautées par le diffuseur (`prolonged`) ; 0 avec la file de pré-calcul, qui n'en saute aucune |
| `states_prolonged_underflow` | ajout : présentations où la voie active a tenu son état faute d'image prête (`pipeline_underflows` pour chaque voie active) |
| `packets` | paquets affichés `= states_displayed × tiles_per_state` |
| `packets_manifest`, `packets_data`, `packets_idle` | partition de `packets` par type |
| `fragments_source`, `fragments_repair` | partition de `packets_data` : ESI < K ou ≥ K |
| `symbols_source`, `symbols_repair` | symboles dont le dernier fragment (`frag = fragments_per_symbol − 1`) a été affiché |
| `codeword_bytes` | `packets × geometry.codeword_bytes` |
| `packet_bytes` | `packets × geometry.packet_bytes` |
| `payload_bytes` | `(packets_manifest + packets_data) × geometry.fragment_payload_bytes` (bourrage exclu) |

**`symbols_source`, `fragments_source` et `source_emise_octet_s` comptent des ÉMISSIONS** : un
symbole réémis par un nouveau cycle du carrousel, ou émis sur plusieurs voies, y est compté à
chaque fois. Le nombre de symboles sources distincts est `symbols_source_distinct`.

Ligne `start` du journal : `event`, `run_id`, `emission_version`, `nature`, `source`,
`profile`, `schedule`, `manifest_id`, `utc_ref` (horloge murale de l'ancre, `null` en
simulation), `t_ns_ref` (compteur monotone de l'ancre), `clock`, `qpc_frequency_hz`,
`nominal_hz`, `period_ns`, `hold_b`, `hold_detail`, `lanes` (ex. `"BHVD"`), `tiles_per_state`,
`geometry`, `chunk_count`, `k`, `r`, `file_size`, `display`, `missed_refreshes_method`,
`journal_max_bytes`.

Ligne `present` du journal :

| Champ | Définition |
|---|---|
| `event`, `run_id` | `"present"`, identifiant de la diffusion |
| `presentation` | **rang** de la présentation réelle (0 = première), unique et croissant |
| `logical` | compteur `n` de la présentation logique affichée (`TickFrame::presentation`) ; n'avance pas pendant une prolongation ou une pause |
| `t_ns` | horloge monotone (QPC) de l'acquisition du tampon d'échange |
| `interval_ns` | depuis l'acquisition précédente ; **absent** de la première ligne (ni `null`, ni 0) |
| `missed_refreshes` | rafraîchissements manqués estimés avant cette présentation |
| `paused`, `underflow` | présentation en pause ; aucune présentation logique prête (état prolongé) |
| `updated` | voies montrant un état neuf, ex. `"HVD"` ; vide en pause et en prolongation |
| `state_index` | indice (0..) de l'état affiché par chaque voie, ordre B, H, V, D, `null` si inactive |
| `states[]` | une entrée par voie mise à jour (tableau ci-dessous) |
| `work_ns` | acquisition → retour de `present` (ns) ; `null` hors écran |

| Champ de `states[]` | Définition |
|---|---|
| `lane` | voie |
| `slot_first` | position, dans le flux de la voie, du premier paquet de l'état |
| `packets` | paquets de l'état |
| `manifest`, `data`, `idle` | partition de `packets` par type |
| `source`, `repair` | partition de `data` : ESI < K ou ≥ K |
| `symbols_source`, `symbols_repair` | symboles dont le dernier fragment est dans l'état (émissions) |
| `first_data`, `last_data` | `[bloc, ESI, fragment]` du premier / dernier paquet de données, `null` sans paquet de données |

L'identité de chacun des 18 paquets se recalcule hors ligne par `vq-sched` à partir de
(voie, `slot_first`) et des paramètres de session ; le journal ne la duplique pas.

Débit `brut_affiche_octet_s` (octet/s) :
- sur un intervalle `[t0, t1)` du journal : `Σ packets des états de toutes les voies présentés
  pour la première fois dans l'intervalle × codeword_bytes / (t1 − t0)` ;
- global : `totals.codeword_bytes / (duration_s − paused_s)`.
Il compte la parité RS, le manifeste et le bourrage ; ce n'est pas un débit utile.

Émetteur simulé de `vorqalux-lab sim` (`--tx-report`, `--tx-log`, `apps/cli/src/emission.rs`) :
lignes `present` de la même forme (mêmes clés, `interval_ns` absent de la première ligne,
`work_ns` à `null`) ; ligne `start` réduite (`event`, `run_id`, `emission_version`, `nature`,
`source`, `profile`, `schedule`, `manifest_id`, `utc_ref` à `null`, `t_ns_ref` à 0, `clock`,
`nominal_hz`, `period_ns`, `tiles_per_state`, `geometry`, `k`) ; objet `emission` du tableau
principal, plus `journal_truncated` (0) et l'extension `rx_clock_offset_s` (instant de la
présentation 0 sur l'horloge `sim_time_ns` du récepteur du même processus), **sans** les autres
ajouts de `vorqalux` (`active_s`, débits, `symbols_source_distinct`,
`states_prolonged_underflow`…).

### 6.3 Analyse (`vorqalux-lab analyze-trace`)

Code de référence : `apps/cli/src/trace_analysis.rs` (et `trace_analysis/packet_loss.rs`) ;
usage et sortie détaillés : `apps/cli/README.md`, `research/reports/M4_instrumentation_analyse.md`.

Entrées : une ou plusieurs traces JSONL du récepteur ; facultatif, bilan JSON de l'émetteur
(objet `emission`, ou bilan historique 0.1.0) et journal par présentation `--txlog`. Le
journal est lu tel que `vorqalux` l'écrit (§6.2 : `interval_ns` absent de la première
ligne, champs par état) ; un journal sans champ `data` par état (format antérieur) reste lisible
mais ne permet pas la perte par paquet émis.

Horloge d'une trace : `sim_time_ns` si tous ses relevés le portent (`vorqalux-lab sim`, horodatage
des images de `decode-frames`), sinon `monotonic_ns`. Sorties (JSON, `analysis_version = 1`,
champs ajoutés seulement) :
- `series[]` : pour chaque couple de relevés consécutifs (lignes `progress` sans voie,
  `complete`, `fail`), `FunnelRates` avec `seconds` = écart sur l'horloge de la trace,
  `t_debut_s`, `t_s` (axe commun) et `base` (`funnel`, ou `historique` pour une trace sans
  objet `funnel`) ;
- `global` : `FunnelRates` de la somme des segments ; `rx_window` : `first_s`, `last_s`,
  `seconds` sur l'axe commun ;
- `emission` : bilan de l'émetteur (`format`, `source`, durées, `brut_affiche_octet_s` global,
  `par_seconde[]` tiré du journal, statistiques de lecture du journal `journal`, dont
  `presentations_manquantes` : numéros de présentation absents entre le plus petit et le plus
  grand lus, c'est-à-dire lignes perdues ou illisibles au milieu du journal) ;
- `rapprochement` : rapports récepteur / émetteur (`brut_recu_correct_sur_affiche`,
  `utile_sur_affiche`) calculés **sur le recouvrement** des deux fenêtres. Il n'y a pas
  d'horloge commune. `method` : `declare` (`--offset-s`, instant de la présentation 0 de
  l'émetteur sur l'axe du récepteur, incertitude `--offset-uncertainty-s`), `simulation`
  (`rx_clock_offset_s` de `vorqalux-lab sim`, recalage exact ; incertitude 0 sauf
  `--offset-uncertainty-s`), `utc` (UTC des deux côtés ; incertitude déclarée, 1 s par défaut)
  ou `aucun` (`utc_start` à `null`, ce qui est le cas de toute simulation de `vorqalux`) ;
  `method`, `offset_s` et `uncertainty_s` sont toujours écrits. Sans bilan ni journal,
  `emission` et `rapprochement` valent `null` ;
- `perte_par_paquet_emis` : §6.4 ; `null` si aucune trace ne porte de ligne `packets` ;
- la nature des données (`source` de la trace : `materiel`, `simulation`) est recopiée ; un
  résultat issu d'une trace de simulation n'est jamais présenté comme une mesure.

`utile_final` de l'analyse : règle du §4 (celle de `vq-rx`), complétée d'un cas propre à
l'analyse. Quand la règle rend `null` sur l'intervalle d'une reprise et qu'**aucune** session
n'existait au relevé antérieur (`sessions_created + sessions_resumed = 0`) alors qu'**une
seule** existe au relevé postérieur, les octets optiques de l'intervalle valent
`bytes_verified_optical` du relevé postérieur (exact : la session n'existait pas avant
l'intervalle ; cas du récepteur Android dont la trace démarre avant le manifeste). Une reprise
par-dessus une session déjà ouverte reste `null`. Global et fenêtres : octets optiques en
somme des intervalles consécutifs (un niveau de session ne se soustrait pas à travers une
reprise).

### 6.4 Perte par paquet émis (`perte_par_paquet_emis`)

Par voie, sur les fenêtres `packets` (§6.1.2) **retenues** :

```text
taux de réception = Σ data_first_seen / paquets de données affichés sur la même fenêtre recalée
perte par paquet émis = 1 − taux de réception
```

- Paquets affichés : `Σ data` des états neufs du journal (§6.2, `states[].data`) dont l'instant
  `t_ns` tombe dans la fenêtre recalée. Un état affiché à `t` (horloge de l'émetteur, origine =
  première ligne `present` lue) est vu pour la première fois à `t + décalage + délai`, délai ∈
  [0, d] (première capture pendant l'affichage), `d` = durée d'un état de la voie (médiane des
  écarts entre ses états neufs) ; l'incertitude déclarée `u` (recalage, latence d'ingestion,
  temps de pose et de lecture) s'y ajoute : décalages `s ∈ [−(u + d), +u]`.
- Valeur centrale : `s = −d/2`, fenêtre par fenêtre. Bornes : à l'intérieur d'une suite de
  fenêtres contiguës, un état vu à cheval sur deux fenêtres ne change pas la somme ; par suite
  `[A, B)`, les paquets affichés sont au moins ceux de `[A − décalage + u, B − décalage − u − d)`
  et au plus ceux de `[A − décalage − u − d, B − décalage + u)`. Côté reçus, la borne haute
  ajoute `data_untracked` et les paquets d'états réémis sur la même voie à moins de deux
  fenêtres (même `first_data`), que `data_first_seen` ne compte pas.
- Fenêtres écartées (`exclues`, premier motif) : après la fin du transfert ; recouvrant une
  pause du récepteur ; non encadrées par deux relevés ; moins de 90 % des images démodulées
  verrouillées (sans entonnoir PHY : aucun paquet valide) ; recalées hors de la durée couverte
  par le journal ; recouvrant une présentation en pause de l'émetteur.
- Les taux sont écrits **bruts** : un taux ou une borne hors de [0, 1] est signalé
  (`hors_domaine`, note, avertissement), jamais tronqué en silence ; une grandeur incalculable
  vaut `null`, jamais 0.
- Journal incomplet (lignes `present` perdues au milieu : `journal_dropped > 0` dans la ligne
  `end`, numéros de présentation absents, ou déficit sans troncature) : les paquets affichés sont
  sous-comptés dans des fenêtres inconnues. La borne basse des affichés reste valable. La borne
  haute est élargie du déficit de la voie (`packets_data` de la ligne `end` − Σ `data` des lignes
  `present` lues) ; sans ligne `end`, `taux_perte_max = null`. La valeur centrale est corrigée au
  prorata du déficit (lignes perdues supposées réparties uniformément), mais pas les `emis` par
  fenêtre. Le verdict de corrélation est « non concluant ». Chaque voie porte une note. Des
  lignes non écrites en fin de journal seulement (`journal_truncated`) ne changent rien : les
  fenêtres au-delà sont écartées (`hors_journal`).
- Repli sans journal, avec un bilan `emission` recalé : `methode = bilan_stationnaire`. Paquets
  affichés = `packets_data` de la voie / durée de l'émission (`duration_s`, pauses comprises) ×
  durée des fenêtres retenues : émission supposée stationnaire, pauses de l'émetteur supposées
  réparties uniformément (leur position est inconnue sans journal). Pas de bornes ni de
  corrélation. Avec `paused_s > 0`, la note de la voie donne l'étendue de la perte selon la
  position des pauses, de « toutes dans les fenêtres retenues » à « aucune ». Sans recalage, ou
  avec un journal sans champ `data` : `methode = aucune`, taux `null`, comptes du récepteur
  seuls.
- Corrélation des pertes (indicateur simple, pas un test exact) :
  - Pertes centrales `L = affichés − vus` par bloc de M fenêtres contiguës (M = 1 à 64, bords de
    suite exclus). Indice de dispersion `D = Σ (L − p̂·n)² / Σ n·p̂·(1 − p̂)`, ≈ 1 si les pertes
    sont indépendantes de probabilité p̂ par paquet.
  - L'attribution centrale d'un état à un bloc peut se tromper d'un état entier à chaque borne.
    Quand la caméra n'est pas en phase avec l'écran (29,97 i/s), ces erreurs dérivent lentement
    et ne s'estiment pas sur les données. Elles ne font qu'ajouter de la variance (en espérance),
    au plus `attribution_max = Σ (X_g + X_d)² / 4 / Σ n·p̂·(1 − p̂)`. Ici `X` = paquets affichés
    dans l'intervalle des décalages `[−(u + d), +u]` autour de chaque borne du bloc (variance
    d'une erreur bornée, inégalité de Popoviciu).
  - Seuils : quantiles de χ²_k/k à ±3 écarts-types, k = blocs (Wilson–Hilferty). Le seuil haut
    est ≤ 2 à partir de 28 blocs.
  - Échelles : `echelle_surdispersion` = celle où `attribution_max + max(seuil_haut, 2)` est le
    plus bas ; `echelle_retenue` = la plus grande dont le seuil haut est ≤ 2 (sinon celle qui a
    le plus de blocs). Seules sont éligibles les échelles qui ont ≥ 10 blocs et ≥ 1 perte
    attendue par bloc. Ces choix dépendent de la géométrie, jamais de l'indice observé.
  - Verdict, dans cet ordre :
    1. « pertes groupées » si `D − attribution_max` dépasse `max(seuil_haut, 2)` à
       `echelle_surdispersion` ;
    2. « sous-dispersion » (pertes plus régulières qu'indépendantes, périodiques ?) si `D` est
       sous le seuil bas à `echelle_retenue` ;
    3. « compatible avec des pertes indépendantes » si `D` y est entre les seuils et que le
       seuil haut est ≤ 2. La sous-dispersion n'est exclue (et dite exclue) que si
       `D − attribution_max` reste au-dessus du seuil bas ;
    4. sinon « indéterminé » (surdispersion modérée, < 2) ou « non concluant ».
  - Une perte dont la borne basse est ≤ 0 n'est pas établie.
  - La part des blocs sans perte et la plus longue suite de blocs avec pertes ne sont plus
    écrites : le signe de `L` d'un bloc n'est pas mesurable à un état près (± 16 paquets à
    chaque borne, pour quelques pertes attendues par fenêtre).
  - Conséquence pratique : avec `u` de quelques dizaines de millisecondes et une caméra non
    synchronisée, quelques minutes de capture rendent le plus souvent « non concluant » ou
    « compatible » ; seules des pertes fortement groupées (rafales d'environ une seconde)
    franchissent le majorant.
- Limites : fenêtres datées à l'**ingestion** (Android) ; aucun lien entre identités et voies
  d'émission au-delà de la voie de réception ; réémissions détectées par `first_data` seulement ;
  les pertes groupées à l'intérieur d'un état (18 paquets d'une même image) apparaissent comme
  une surdispersion.

## 7. Exemples

### 7.1 `funnel`

Valeurs : relevé final du test `funnel_invariants_hold_on_a_lossy_v1_session`
(**simulation logique** : 2 chunks, pertes 8 % et recaptures 20 % par paquet, 1 % de paquets
abandonnés avant le récepteur, aucune image). Le test ne simule que `phy_packets_valid` et
`phy_packets_dropped` : les autres champs PHY sont montrés `null` ici.

```json
{
  "funnel_version": 1,
  "phy_frames_seen": null,
  "phy_frames_demodulated": null,
  "phy_frames_locked": null,
  "phy_lane_tiles_active": null,
  "phy_rs_attempts": null,
  "phy_packets_valid": 48644,
  "phy_rs_failures": null,
  "phy_low_snr": null,
  "phy_rs_corrected_bytes": null,
  "phy_packets_dropped": 490,
  "packets_accepted": 48153,
  "packets_invalid": 1,
  "packets_ignored_paused": 8,
  "packets_idle": 444,
  "packets_manifest": 2839,
  "packets_data": 44862,
  "bulk_symbols_received": 0,
  "bulk_manifests_received": 0,
  "fragments_new": 19842,
  "fragments_duplicate": 20785,
  "fragment_conflicts": 0,
  "fragment_versions_refused": 0,
  "fragments_for_verified_chunks": 7074,
  "fragments_evicted": 0,
  "fragments_persisted": 0,
  "fragments_restored": 0,
  "symbols_completed": 2050,
  "symbols_new": 2050,
  "symbols_duplicate": 0,
  "symbol_conflicts": 0,
  "symbols_for_verified_chunks": 0,
  "symbols_after_complete": 0,
  "symbols_refused_block_full": 0,
  "symbols_refused_low_storage": 0,
  "symbols_refused_versions": 0,
  "symbols_dropped_collision": 0,
  "symbols_invalid_block": 0,
  "symbols_completed_from_persisted": 0,
  "symbols_restored": null,
  "store_records_recovered": 0,
  "prebuffer_buffered": 0,
  "prebuffer_duplicates": 0,
  "prebuffer_drained": 0,
  "prebuffer_expired": 0,
  "prebuffer_overflow": 0,
  "manifests_valid": 1,
  "manifests_repeated": 0,
  "manifests_rejected": 0,
  "sessions_created": 1,
  "sessions_resumed": 0,
  "decode_attempts": 2,
  "decode_successes": 2,
  "decode_fec_failures": 0,
  "merkle_failures": 0,
  "quarantines": 0,
  "chunks_committed": 2,
  "commit_entries_replayed": 0,
  "chunks_revoked": 0,
  "chunks_verified": 2,
  "bytes_verified": 265144,
  "bytes_verified_optical": 265144,
  "bytes_verified_resumed": 0
}
```

Contrôles : I1 `48153 = 8 + 444 + 2839 + 44862` ; I2 `2839 + 44862 = 19842 + 20785 + 0 + 7074` ;
I6 `48644 − 490 = 48153 + 1`.

### 7.2 `FunnelRates`

Même test, entre le relevé initial (tout à 0) et le relevé final, avec une durée **arbitraire**
de 10 s (une simulation logique n'a pas de temps physique : ces débits illustrent les formules,
ils ne mesurent rien). Les rendements PHY sont `null` car le test ne simule pas les images.

```json
{
  "seconds": 10.0,
  "brut_recu_correct_octet_s": 466982.4,
  "corrige_octet_s": 291864.0,
  "nouveaux_octet_s": 63494.4,
  "doublons_octet_s": 66512.0,
  "inutiles_octet_s": 22636.8,
  "symboles_nouveaux_par_s": 205.0,
  "symboles_doublons_par_s": 0.0,
  "symboles_inutiles_par_s": 0.0,
  "utile_final_octet_s": 26514.4,
  "rendement_verrouillage": null,
  "rendement_rs": null,
  "rendement_remise": 0.9899268152290108,
  "rendement_nouveaute": 0.41596612230351565,
  "rendement_symboles": 1.0,
  "rendement_decodage": 1.0,
  "rendement_utile": 0.41758643281927227,
  "rendement_global": 0.05677815694981224
}
```

### 7.3 Ligne `progress` du récepteur (extrait)

Seuls les champs d'identification et le nouveau champ sont montrés ; les autres champs de
`TraceRecord` sont inchangés. `funnel` est l'objet du §7.1.

```json
{"run_id":"rx-4242-18f3a","monotonic_ns":61000000000,"profile":"P0","source":"materiel","event":"progress","lane":null,"frame_id":1829,"verified_bytes":265144,"size":265144,"funnel":{"funnel_version":1,"phy_packets_valid":48644,"…":"objet complet du §7.1"}}
```

(La clé `"…"` marque l'abréviation de ce document ; une vraie ligne porte l'objet complet.)

### 7.4 Objet `emission` de l'émetteur

Valeurs **réelles d'une simulation sans écran** : objet `emission` du bilan de la fixture
`apps/cli/tests/fixtures/txlog_simulate/bilan.json` (`vorqalux-tx simulate echantillon.txt
--seconds 4 --hz 120 --underflow-every 97 --missed-every 113`, commande complète dans le README
de la fixture) ; voies H, V, D abrégées à H ; `missed_refreshes_method` abrégé. Ce n'est pas
une mesure.

```json
{
  "emission_version": 1,
  "run_id": "tx-21392-1a23893f283",
  "profile": "P0",
  "schedule": "joint:64",
  "manifest_id": "1ad22c2f4fe4b2fd8f7e6a9d903fa977b112548d39c9835cc63c6cb23fa338f1",
  "geometry": {"codeword_bytes": 96, "packet_bytes": 60, "fragment_payload_bytes": 32, "fragments_per_symbol": 8, "symbol_bytes": 256},
  "tiles_per_state": 18,
  "utc_start": null,
  "utc_end": null,
  "first_present_ns": 107122866952900,
  "last_present_ns": 107126891952900,
  "duration_s": 4.025,
  "paused_s": 0.0,
  "presentations": 480,
  "presentations_paused": 0,
  "missed_refreshes": 4,
  "late_presentations": 4,
  "pipeline_underflows": 5,
  "journal_dropped": 0,
  "lanes": [
    {"lane": "B", "active": true, "states_displayed": 40, "states_prolonged": 0, "states_prolonged_underflow": 5, "packets": 720, "packets_manifest": 45, "packets_data": 675, "packets_idle": 0, "fragments_source": 675, "fragments_repair": 0, "symbols_source": 84, "symbols_repair": 0, "codeword_bytes": 69120, "packet_bytes": 43200, "payload_bytes": 23040},
    {"lane": "H", "active": true, "states_displayed": 80, "states_prolonged": 0, "states_prolonged_underflow": 5, "packets": 1440, "packets_manifest": 90, "packets_data": 1350, "packets_idle": 0, "fragments_source": 1350, "fragments_repair": 0, "symbols_source": 168, "symbols_repair": 0, "codeword_bytes": 138240, "packet_bytes": 86400, "payload_bytes": 46080},
    "… V (identique à H), D (fragments_source 872, fragments_repair 478, symbols_source 109, symbols_repair 59) …"
  ],
  "totals": {"states_displayed": 280, "states_prolonged": 0, "states_prolonged_underflow": 20, "packets": 5040, "packets_manifest": 315, "packets_data": 4725, "packets_idle": 0, "fragments_source": 4247, "fragments_repair": 478, "symbols_source": 529, "symbols_repair": 59, "codeword_bytes": 483840, "packet_bytes": 302400, "payload_bytes": 161280},
  "active_s": 4.025,
  "brut_affiche_octet_s": 120208.6956521739,
  "charge_utile_emise_octet_s": 40069.565217391304,
  "donnees_emises_octet_s": 37565.217391304344,
  "source_emise_octet_s": 33764.968944099375,
  "symbols_source_distinct": 529,
  "source_distincte_emise_octet_s": 33645.71428571428,
  "logical_presentations": 475,
  "nominal_hz": 120.0,
  "clock": "QueryPerformanceCounter (ns)",
  "missed_refreshes_method": "estimation : …",
  "nature": "simulation, sans écran",
  "source": "simulation",
  "journal_truncated": 0
}
```

Contrôles : `brut_affiche_octet_s = 483 840 / 4,025 = 120 208,70` ; 40 états × 18 = 720 paquets
pour B ; `symbols_source_distinct = Σ symbols_source = 529` (aucun symbole réémis en 4 s).

### 7.5 Lignes `present` du journal de l'émetteur

Lignes réelles du journal de la même fixture (`journal.jsonl`, lignes 2, 8, 50 et 115 ; états de
H, V, D abrégés à H sur la première ligne) :

```json
{"event":"present","run_id":"tx-21392-1a23893f283","presentation":0,"logical":0,"t_ns":107122866952900,"missed_refreshes":0,"paused":false,"underflow":false,"updated":"BHVD","state_index":[0,0,0,0],"states":[{"lane":"B","slot_first":0,"packets":18,"manifest":2,"data":16,"idle":0,"source":16,"repair":0,"symbols_source":2,"symbols_repair":0,"first_data":[0,0,0],"last_data":[0,1,7]},{"lane":"H","slot_first":0,"packets":18,"manifest":2,"data":16,"idle":0,"source":16,"repair":0,"symbols_source":2,"symbols_repair":0,"first_data":[0,183,0],"last_data":[0,184,7]}],"work_ns":null}
{"event":"present","run_id":"tx-21392-1a23893f283","presentation":6,"logical":6,"t_ns":107122916952900,"interval_ns":8333333,"missed_refreshes":0,"paused":false,"underflow":false,"updated":"HVD","state_index":[0,1,1,1],"states":[{"lane":"H","slot_first":18,"packets":18,"manifest":1,"data":17,"idle":0,"source":17,"repair":0,"symbols_source":2,"symbols_repair":0,"first_data":[0,185,0],"last_data":[0,187,0]},{"lane":"V","slot_first":18,"packets":18,"manifest":1,"data":17,"idle":0,"source":17,"repair":0,"symbols_source":2,"symbols_repair":0,"first_data":[0,551,0],"last_data":[0,553,0]},{"lane":"D","slot_first":18,"packets":18,"manifest":1,"data":17,"idle":0,"source":17,"repair":0,"symbols_source":2,"symbols_repair":0,"first_data":[0,917,0],"last_data":[0,919,0]}],"work_ns":null}
{"event":"present","run_id":"tx-21392-1a23893f283","presentation":48,"logical":47,"t_ns":107123266952900,"interval_ns":8333333,"missed_refreshes":0,"paused":false,"underflow":true,"updated":"","state_index":[3,7,7,7],"states":[],"work_ns":null}
{"event":"present","run_id":"tx-21392-1a23893f283","presentation":113,"logical":112,"t_ns":107123816952900,"interval_ns":16666667,"missed_refreshes":1,"paused":false,"underflow":false,"updated":"","state_index":[9,18,18,18],"states":[],"work_ns":null}
```

La première ligne n'a pas `interval_ns` ; après une prolongation (`underflow`), `logical` prend
du retard sur `presentation`.

### 7.6 Sortie de `vorqalux-lab analyze-trace` (extrait)

Valeurs réelles **[SIMULATION]** : `vorqalux-lab sim` (canal `ideal`, 30 % d'images caméra perdues,
`--loss 0.3`, 270 000 octets), analysé avec son bilan et son journal ; commandes exactes dans
`research/reports/M4_instrumentation_analyse.md` §8 (corrélation régénérée au §9 après la relecture
adverse). `series[]` et `global` (des `FunnelRates`, §7.2), une partie des champs et des voies
sont abrégés par la clé `"…"`.

```json
{
  "analysis_version": 1,
  "source": "simulation",
  "rx_window": {"first_s": 0.0, "last_s": 28.733333333, "seconds": 28.733333333},
  "rapprochement": {"method": "simulation", "offset_s": -0.03333333333333333, "uncertainty_s": 0.0, "overlap_s": 28.733333333, "brut_recu_correct_sur_affiche": 1.2256323103183435, "utile_sur_affiche": 0.07810156952986998, "…": "…"},
  "perte_par_paquet_emis": {
    "methode": "journal", "alignement_methode": "simulation", "alignement_decalage_s": -0.03333333333333333, "alignement_incertitude_s": 0.0,
    "seuil_verrouillage": 0.9, "fenetres_lues": 29, "fenetres_retenues": 28, "secondes_retenues": 27.700000000000003,
    "exclues": {"termine": 0, "pause_recepteur": 0, "verrouillage_inconnu": 0, "non_verrouille": 0, "hors_journal": 1, "pause_emetteur": 0},
    "voies": [{"voie": "B", "fenetres": 28, "secondes": 27.700000000000003, "donnees_recues": 9897, "distincts": 4678, "premiere_vue": 4475, "recaptures": 5219, "non_classes": 0, "captures_par_paquet_distinct": 2.2116201117318437, "duree_etat_s": 0.09999999999999987, "decalage_min_s": -0.09999999999999987, "decalage_max_s": 0.0, "emis": 4675, "emis_min": 4658, "emis_max": 4692, "reemis_rapproches": 0, "taux_reception": 0.9572192513368984, "taux_perte": 0.04278074866310155, "taux_perte_min": 0.0392872477458136, "taux_perte_max": 0.046248934356351246, "hors_domaine": false, "note": null,
      "correlation": {"p_independant": 0.04278074866310155, "echelles": [{"fenetres_par_bloc": 1, "…": "…"}, {"fenetres_par_bloc": 2, "blocs": 13, "pertes_attendues_par_bloc": 14.436857260386656, "indice_dispersion": 33.73582451580537, "attribution_max": 19.700797246626358, "indice_min": 14.035027269179011, "seuil_haut": 2.6003936086163013, "seuil_bas": 0.2060833617879092}, "…"], "echelle_surdispersion": 2, "echelle_retenue": 1, "indice_dispersion": 38.11392264218944, "attribution_max": 40.61367292807728, "seuil_haut": 2.042596965951791, "seuil_bas": 0.3641517305185803, "verdict": "pertes groupées : surdispersion (indice 33.74, dont au plus 19.70 dû à l'attribution des états aux bornes des blocs, soit au moins 14.04 > 2.60 à l'échelle de 2 fenêtre(s), 13 blocs) ; un modèle à pertes indépendantes n'est pas plausible"}},
      "… H, V, D …"],
    "intervalles": [{"segment": 0, "t_debut_s": 5.0, "t_fin_s": 6.033333333, "retenue": true, "exclusion": null, "voies": [{"voie": "B", "donnees": 323, "distincts": 153, "premiere_vue": 153, "recaptures": 170, "non_classes": 0, "emis": 186, "pertes": 33}, "…"]}, "…"],
    "intervalles_non_listes": 0,
    "avertissements": []
  },
  "…": "…"
}
```

## 8. Vérification

- `cargo test -p vq-rx` (dont `tests/funnel.rs` : invariants I1 à I10 sur une session à pertes et
  recaptures, reprise, éviction d'assemblage, débits chiffrés à la main, durée nulle ou non finie,
  JSON aller-retour et lecture tolérante) : simulation logique ;
- `cargo fmt -p vq-rx -- --check`, `cargo clippy -p vq-rx --all-targets -- -D warnings`.
- `cargo test -p vorqalux-lab` : `tests/analyze_trace.rs` (traces de `sim` et `logical`, essai 2
  matériel, entrées corrompues), `tests/txlog_fixture.rs` (journal réel de
  `vorqalux simulate` lu et restitué à l'identique ligne à ligne ; même forme pour
  `vorqalux-lab sim`), `tests/packet_loss.rs` (chaîne entièrement simulée à perte injectée connue :
  encadrement de la perte vraie par voie, pertes indépendantes et groupées, caméra à 29,97 i/s
  avec latence variable et fenêtres irrégulières sans faux « groupées », perte périodique
  signalée en sous-dispersion, lignes `present` perdues, repli stationnaire avec pause, entrées
  hostiles, temps quasi linéaire).
- Essai matériel (téléphone, écran) : NOT RUN.
