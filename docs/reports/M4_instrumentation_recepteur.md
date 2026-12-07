# M4, instrumentation du récepteur Android : entonnoir de débits et paquets par seconde

Lot « récepteur » du workflow d'instrumentation. Contrat normatif : `docs/TRACE_FUNNEL.md`
(`funnel_version = 1`, code de référence `crates/rx/src/funnel.rs`), non modifié par ce lot.

Nature des chiffres : **[UNITAIRE]** test unitaire ; **[SIMULATION OPTIQUE]** images rendues par
l'émetteur P0 réel (`vq-sched` + `Modulator`) passées par le canal `vq-sim` « téléphone typique »
puis démodulées par le cœur natif sur PC ; **[SIMULATION IDÉALE]** mêmes images sans canal ;
**[MESURE PC]** chronométrage sur le PC de développement (i9-13980HX, 32 fils, machine partagée
avec d'autres compilations). Une simulation n'est pas une mesure physique. **Essai téléphone et
écran : NOT RUN** (téléphone non branché ; aucune fenêtre plein écran ouverte).

## 1. Résumé

- Le cœur natif (`crates/ffi`) produit désormais le relevé `vq_rx::Funnel` complet, de l'image
  remise par la caméra aux octets prouvés par Merkle : étage PHY tiré des compteurs **existants**
  de la télémétrie, trois compteurs « appelant » tenus au thread de réception
  (`packets_manifest`, `packets_data`, `symbols_completed`), partage optique/repris fixé par le
  rattachement de session.
- Trace JSONL : champ `funnel` sur les lignes `progress` sans voie (ligne finale d'arrêt
  comprise), `complete` et `fail`, `null` ailleurs (§6.1 du contrat). Nouvelle ligne `packets`
  par seconde : paquets de données distincts (identité bloc, ESI, fragment) et recaptures par
  voie, mémoire bornée (256 Kio), désactivable.
- Instantané JSON : champs `funnel` et `funnel_rates` (débits instantanés sur 5 s et moyens de
  la session active, du rattachement de la session jusqu'à sa complétion, tous calculés par
  `Funnel::rates_since`). Voir §8 pour les corrections après relecture.
- Écran Diagnostics : carte « Entonnoir » (débits et rendements, cumul, instantané, moyen).
- Aucun changement de signature JNI (19 symboles), d'`abi`, de format de paquet ni d'ordre
  d'émission ; aucun champ existant retiré ni renommé ; aucun réseau.

## 2. Ce qui sort du récepteur

### 2.1 Relevé `funnel` (trace et instantané)

`RxCore::funnel(progress, telemetry)` → `session::funnel::build` :

1. `Funnel::from_progress(&progress)` (tout ce que `vq-rx` compte) ;
2. `set_phy(&phy_counters(&telemetry))`, formules du §2.1 du contrat, sur des compteurs qui
   existaient déjà et dont l'incrément a été vérifié dans `telemetry.rs` / `mod.rs` :

   | Champ | Source (`Telemetry`) |
   |---|---|
   | `phy_frames_seen` | `frames_paused + frames_busy + frames_invalid + demod_panics + frames_processed` |
   | `phy_frames_demodulated` | `frames_processed` |
   | `phy_frames_locked` | `frames_locked` |
   | `phy_lane_tiles_active` | `Σ lanes[].tiles_active` |
   | `phy_rs_attempts` | `Σ lanes[].attempted` |
   | `phy_packets_valid` | `Σ lanes[].crc_ok` |
   | `phy_rs_failures` | `Σ lanes[].rs_crc_failures()` |
   | `phy_low_snr` | `Σ tiles[].low_snr[]` (images accrochées seulement, comme `tiles`) |
   | `phy_rs_corrected_bytes` | `Σ lanes[].rs_corrected_bytes` |
   | `phy_packets_dropped` | `packets_backlog_dropped` |

3. `packets_manifest`, `packets_data`, `symbols_completed` : `CallerCounters::record(pkt,
   outcome)` appelé pour chaque paquet dans `RxCore::ingest`, exactement selon le contrat
   (issue ni `Invalid` ni `Paused`, type `PacketV1::ptype` ; issues `Symbol(o)` avec
   `o ≠ InvalidBlock`). Entiers `u64` cumulés depuis l'ouverture du handle, aucune allocation.
   `LaneRx::manifest_packets` (qui ne compte que le paquet complétant un manifeste) n'est pas
   utilisé.
4. `set_verified_at_attach(attach.verified_at_attach)` quand la session active est celle
   rattachée à ce handle (création : 0 ; reprise : octets repris du disque). Sinon les valeurs de
   `vq-rx` restent (connues si rien n'a été rejoué, `null` sinon).

**Ordre des opérations du thread caméra.** `process_frame` comptait la télémétrie *après* avoir
déposé le lot : un relevé pouvait voir un paquet ingéré non encore compté côté PHY (I6 violé).
Les paquets sont maintenant comptés sous le verrou de télémétrie **avant** le `try_send`
(non bloquant), puis l'issue du dépôt est comptée sous le même verrou ; l'enregistreur d'images
passe après. Mêmes opérations, même nombre de prises de verrou, aucune allocation
(`alloc_per_frame` inchangé et vert). Tous les relevés lisent la progression du récepteur avant
la télémétrie, ou sous le verrou du récepteur : I6 tient pour toute ligne, avec égalité une fois
la file d'ingestion vide.

### 2.2 Trace JSONL

- `funnel` : objet complet (§2 du contrat) sur `progress` avec `lane = null`, `complete`,
  `fail` ; `null` sur `start`, `lock`, `pause`, `resume`, les `progress` par voie, `tiles` et
  `packets`. Une ligne `complete` (et au plus une `fail`) **par session** : le rattachement
  d'une nouvelle session sur le même handle les réarme (avant la relecture : une seule ligne
  `complete` par trace, comportement hérité de HEAD).
- `packets` (nouvelle ligne, une par seconde, juste après `tiles`, plus une à l'arrêt de la
  trace pour la fenêtre entamée) : identification et instant repris de la ligne `progress` de la
  même seconde, compteurs de progression à `null` (comme `tiles`), et le champ `packets` :

  ```json
  {"window_start_ns":…,"window_end_ns":…,"ids_per_lane":4096,"lanes":[
    {"lane":"B","data":372,"data_distinct":186,"data_first_seen":186,"data_recaptures":186,
     "data_untracked":0,"manifest":24,"idle":0,"refused_or_paused":0}, …H, V, D…]}
  ```

  (valeurs de la voie B d'une ligne réelle **[SIMULATION OPTIQUE]**, test
  `trace_funnel_holds_invariants_line_by_line_on_a_real_reception`.)

  | Champ (par voie) | Définition |
  |---|---|
  | `data` | paquets de données remis au récepteur dans la fenêtre (hors invalides et pause) |
  | `data_distinct` | identités (bloc, ESI, fragment) distinctes parmi les paquets gardés |
  | `data_first_seen` | parmi elles, identités absentes de la fenêtre précédente |
  | `data_recaptures` | paquets dont l'identité avait déjà été vue dans la fenêtre (`data − distinct − untracked`) |
  | `data_untracked` | paquets non classés : plafond de 4 096 identités atteint (≈ 227 images/s à 18 tuiles) |
  | `manifest`, `idle` | paquets de manifeste (répété, sans identité utile) et de bourrage |
  | `refused_or_paused` | issues `Invalid` ou `Paused` |

  Mémoire : identités de la fenêtre courante et de la précédente seulement, `Vec<u64>`
  préalloués (2 × 4 voies × 4 096 × 8 octets = 256 Kio) au démarrage de la trace, libérés à
  l'arrêt ; clôture par tri et dédoublonnage en place et échange des tampons, aucune allocation.
  Une ligne fait ≈ 1,9 Kio (borne testée < 4 Kio). Bornes de fenêtre en ns de l'horloge de
  session (`monotonic_ns`), instants **d'ingestion**.
- Activation : configuration de `nativeCreate` `trace_packets` (booléen, défaut `true`) ; la
  ligne n'existe que pendant une trace de diagnostic (réglage « Traces de diagnostic »,
  désactivé par défaut dans l'application) ; `{"trace_packets": false}` la supprime. Aucune
  identité n'est suivie hors trace.

### 2.3 Instantané JSON

- `funnel` : même objet que dans la trace, construit à chaque instantané.
- `funnel_rates` : `{window_ms: 5000, geometry, instant, average, average_basis,
  average_since_ms, average_until_ms}`.
  - `instant` : `rates_since` entre le relevé courant et le plus ancien relevé de moins de 5 s
    (relevés pris toutes les 250 ms par le thread de réception, 32 au plus), sur l'écart de temps
    mesuré ; `null` avec moins de 0,5 s d'historique (même règle que `throughput`).
  - `average` : `rates_since` entre un relevé de **base** et un relevé de **fin**, sur le
    **temps de réception actif** (pauses exclues, comme `verified_bytes_per_s_avg`) :
    - base : relevé pris au rattachement de la session active (confirmation, reprise explicite
      `resume_session`, reprise automatique quand le manifeste d'une session acceptée revient à
      l'écran), ou au premier accrochage s'il est postérieur (reprise explicite avant toute
      image) ; sans session rattachée, premier accrochage. `average_basis` vaut
      `temps_actif_depuis_rattachement_session` ou `temps_actif_depuis_premier_accrochage` ;
      `average_since_ms` date la base (ms de session) ;
    - fin : relevé pris au tour du thread de réception où tous les chunks de la session active
      sont prouvés (`chunks.verified = chunk_count`, ou fichier publié) ; `average_until_ms` la
      date ; `null` tant que la session n'est pas complète (la fin est alors l'instantané). Une
      révocation qui rend la session incomplète efface la fin ;
    - une nouvelle session (autre `manifest_id`) rebase le moyen et efface la fin : deux
      fichiers reçus sur le même handle ont chacun leur moyen.
  - `throughput.verified_bytes_per_s_avg` (champ antérieur, inchangé) a la même base
    (rattachement, au temps actif du dernier tour) mais **court encore après la complétion** :
    après COMPLETE, il baisse alors que `average.utile_final_octet_s` reste figé.
- Documenté dans les deux copies (identiques) de `NativeCore.kt`.

### 2.4 Écran Diagnostics

Carte « Entonnoir (de la capture aux octets prouvés) » avant « Réception native » : un tableau
des débits (brut reçu correct, corrigé, nouveaux, doublons, inutiles, symboles
nouveaux/doublons/inutiles, utile final) et un tableau des rendements, colonnes « Cumul »
(compteur natif brut), « Inst. N s » (N lu de `funnel_rates.window_ms`), « Moyen ». Le texte
sous les tableaux donne les durées couvertes, la base et l'éventuel arrêt du moyen à la
complétion, et les tailles de `funnel_rates.geometry` (P0 : 96, 60, 32 octets) : rien n'est codé
en dur pour P0. Aucune valeur recalculée par l'application (`FunnelTable`, `core/Funnel.kt`) ;
une grandeur absente s'affiche par un tiret long (`Format.UNKNOWN`). Tests JVM (`FunnelTableTest`, 5 tests) sur deux
instantanés réels écrits par les tests Rust : `native-fixtures/snapshot_funnel.json`
(`VQ_WRITE_FUNNEL_FIXTURE`, canal typique) et `native-fixtures/snapshot_funnel_resumed.json`
(`VQ_WRITE_FUNNEL_RESUMED_FIXTURE`, session reprise).

## 3. Perte par paquet émis (besoin de `M4_etude_fragments.md` §7.3)

Le récepteur seul ne peut pas compter un paquet qu'il n'a pas reçu (contrat §5). La ligne
`packets` fournit, par voie et par seconde, le nombre de paquets de données **distincts**
reçus ; rapprochée du bilan de l'émetteur (objet `emission`, §6.2 du contrat : `lanes[].
packets_data` en global, journal `present` par intervalle), elle donne :

- **taux de réception par paquet émis** d'une voie sur un intervalle commun
  = `Σ data_first_seen` / paquets de données émis sur cette voie dans l'intervalle ;
  perte par paquet émis = 1 − ce taux. Côté émetteur, le nombre de paquets de données d'un
  intervalle se déduit du journal `present` (`states[].packets` de la voie, moins manifeste et
  bourrage recalculés par `vq-sched` à partir de `(voie, slot_first)`), ou du bilan global.
  **Ce calcul n'est pas outillé** : `analyze-trace` (`apps/cli/src/trace_analysis.rs`, autre
  lot) ne lit pas la ligne `packets` (elle tombe dans `evenements_inconnus`, branche
  `_ => stats.evenements_inconnus += 1`), et aucun outil ne fait la division. Aujourd'hui, c'est
  un **rapprochement manuel** : `Σ data_first_seen` de la voie sur la durée de l'essai, divisé
  par `emission.lanes[].packets_data` (bilan global de l'émetteur), sur des fenêtres alignées à
  la main. Demande au lot « analyse » : une branche `("packets", _)` qui somme
  `data_first_seen` par voie et par intervalle de `series[]` et la rapproche de
  `emission.lanes[].packets_data` (global), puis du journal `present` (par intervalle, une fois
  la partition données/manifeste/bourrage par intervalle disponible côté émetteur) ;
- **taux de recapture** `data_recaptures / data` : sur-échantillonnage des états par la caméra
  (un état tenu plus longtemps qu'une pose est capté plusieurs fois) ;
- la **dynamique** de la perte seconde par seconde et par voie (pertes groupées ou
  indépendantes, §2.3 de l'étude), à comparer aux seuils de l'étude (p* = 2,75 %).

Pourquoi `data_first_seen` plutôt que `data_distinct` : un état de 18 paquets capté à cheval sur
la limite de deux fenêtres serait compté deux fois. Les bornes des fenêtres suivent l'horloge
murale du thread de réception : `data_distinct` et `data_recaptures` **dépendent du découpage**
et varient d'une exécution à l'autre ; seules les sommes `Σ data` et `Σ data_first_seen` sont
stables. Trace du test `trace_funnel_holds_invariants_line_by_line_on_a_real_reception`
**[SIMULATION OPTIQUE]**, deux exécutions après correction (`VQ_WRITE_FUNNEL_TRACE`, sommes
calculées par `work/instr/rx-fix/scripts/packets_sums.py`, hors dépôt) :

| Voie B | exécution 1 | exécution 2 | relecteur | rapport initial |
|---|---|---|---|---|
| `Σ data` (stable) | 8 251 | 8 251 | 8 251 | - |
| `Σ data_first_seen` (stable) | 4 134 | 4 134 | 4 134 | 4 134 |
| `Σ data_distinct` (varie) | 4 372 | 4 218 | 4 234 | 4 304 |
| `Σ data_recaptures` (varie) | 3 879 | 4 033 | 4 017 | 3 947 |
| doubles comptes évités, `distinct − first_seen` (varie) | 238 | 84 | 100 | 170 |

Voies H, V, D : `Σ data` = `Σ data_distinct` = `Σ data_first_seen` = 4 608, 1 996 et 8 215,
aucune recapture, dans les deux exécutions (une capture par état distinct présenté ; la voie B,
tenue 6 présentations contre 3, est captée deux fois par état). Ligne `packets` : au plus
1 958 octets.

Ce que la ligne ne permet pas : (a) connaître **quels** paquets manquent ni la probabilité
conjointe de perte des 8 fragments d'un même symbole (il faudrait la liste des identités,
volontairement non journalisée : volume non borné) ; (b) séparer une recapture d'une réémission
du même fragment à moins de 2 s (carrousel très court : petit fichier) ; (c) une horloge
commune : alignement par `utc` (± écart des horloges murales) ou `--offset-s`, plus la latence
d'ingestion (au plus `backlog_frames` images, `frames.backlog_batches`) ; sur des intervalles de
1 s, l'incertitude d'alignement domine : seuls des cumuls sur des dizaines de secondes sont
interprétables.

## 4. Vérification

| Commande | Résultat | Nature |
|---|---|---|
| `cargo fmt -p vq-ffi -- --check` | vert | - |
| `cargo clippy -p vq-ffi --all-targets -- -D warnings` | vert | - |
| `cargo test -p vq-ffi` | 16 unitaires (dont 5 du lot), `alloc_per_frame` 1, `diagnostics_e2e` 3, `funnel_e2e` 5 (+1 banc ignoré), `session_e2e` 10 : tous verts | UNITAIRE, SIMULATION |
| `VQ_ANDROID_TARGET_DIR=…/wf-instr-rx-android tools/build-android-libs.sh` | 19 symboles JNI (arm64-v8a, x86_64), alignement 16 Kio, aucune importation réseau, dépendances libdl, libm, libc | - |
| `./gradlew --offline lint testDebugUnitTest assembleDebug checkDebugApkPolicy` | BUILD SUCCESSFUL ; 56 tests JVM, 0 échec (dont `FunnelTableTest` 5) ; lint : 2 avertissements préexistants (`OldTargetApi`, `ChromeOsAbiSupport`) ; politique APK OK | - |

`crates/ffi/tests/funnel_e2e.rs` :

1. `trace_funnel_holds_invariants_line_by_line_on_a_real_reception` **[SIMULATION OPTIQUE]**
   (48 Kio, canal « téléphone typique », 489 images, transfert complet, SHA-256 exact) : sur
   **chaque** ligne portant `funnel`, I1, I2, I3, I4, I5, I6 (≥), I7, I8 et la somme
   optique + repris = vérifiés ; I10 (monotonie hors niveaux) d'une ligne à la suivante ;
   égalité I6 sur l'instantané file vide et sur la ligne finale ; I9 sur `complete` ;
   `funnel` `null` sur les `progress` par voie, `tiles`, `packets`, `start`, `lock` ; lignes
   `packets` contiguës, bornées, `data = distinct + recaptures + untracked`,
   `first_seen ≤ distinct`, et sommes égales aux compteurs (`Σ data = packets_data`,
   `Σ manifest = packets_manifest`, `Σ idle = packets_idle`, et par voie `Σ = lanes[].rx.
   packets`) ; une ligne `packets` par ligne `progress` globale ; débits de l'instantané :
   corrigé/brut = 60/96, utile moyen × durée = 49 152 octets, `rendement_rs < 1`, base au
   rattachement, fin figée avant l'instantané.
   Relevé final, stable d'une exécution à l'autre : 489 images démodulées,
   `phy_packets_valid` 24 520, `phy_rs_attempts` 26 660, `phy_rs_failures` 2 140,
   `packets_data` 23 070, `packets_manifest` 1 450, `bytes_verified` 49 152. **Variables** (le
   décodage du chunk est asynchrone : les derniers paquets ingérés tombent avant ou après la
   preuve) : `fragments_new` / `fragments_duplicate` / `fragments_for_verified_chunks` /
   `symbols_completed` = `symbols_new` valent 8 366 / 16 154 / 0 / 1 034 dans l'exécution
   initiale et 8 318 / 16 137 / 65 / 1 028 dans l'exécution d'après correction (la somme des
   trois classes de fragments reste 24 520 = paquets remis, I2).
2. `resumed_session_splits_optical_and_resumed_bytes` **[SIMULATION IDÉALE]** (4 chunks,
   handle fermé après ≥ 1 chunk, reprise sur un nouveau handle tracé avec
   `trace_packets: false`) : `commit_entries_replayed ≥ 1`, `bytes_verified_resumed` = octets
   repris, `bytes_verified_optical` = reste, égal à `throughput.optical_verified_bytes` ; utile
   moyen × durée = octets optiques ; aucune ligne `packets` ; invariants et monotonie.
3. `average_follows_the_active_session_and_stops_at_completion` **[SIMULATION IDÉALE]** (deux
   fichiers, 48 Kio puis 48 Kio + 4 000 octets, sur le même handle, trace relue) : après A,
   utile moyen × durée = octets de A, moyen **identique** 1,5 s plus tard sans image
   (`average_until_ms` fixé) ; après la confirmation de B, base ≥ instant de la confirmation,
   fin effacée ; après B, `sessions_created = 2`, utile moyen × durée = octets de B, durée du
   moyen ≤ `time.session_active_ms` ; deux lignes `complete` (PASS, `funnel.bytes_verified` =
   taille de chaque fichier) ; invariants et monotonie ligne à ligne sur les deux sessions.
4. `automatic_resume_rebases_the_average_on_the_resumed_session` **[SIMULATION IDÉALE]** (reprise
   automatique sur un nouveau handle, sans `resume_session`) : `sessions_resumed = 1`, utile
   moyen défini, × durée = octets optiques, base au rattachement, fin figée.
5. `pause_with_batches_in_flight_keeps_the_invariants` **[SIMULATION IDÉALE]** (pause juste
   après le dépôt d'une image, répétée jusqu'à ce qu'un lot soit ingéré pendant la pause) :
   `packets_ignored_paused > 0`, I1 et égalité I6 avec ce terme non nul, `phy_frames_seen >
   phy_frames_demodulated` (images refusées en pause), `Σ refused_or_paused` des lignes
   `packets` > 0 et égal à `packets_ignored_paused + packets_invalid`, lignes `pause`/`resume`
   présentes, durée du moyen ≤ temps mural − pauses.

Les débits en octet/s de ces tests (par exemple 75 500,2 o/s brut et 1 600,5 o/s utile en
moyenne sur 30,711 s dans la fixture actuelle) dépendent de la vitesse à laquelle le PC traite les images du test, pas d'une
cadence caméra : ils vérifient les formules, ils ne mesurent aucun débit physique.

## 5. Coût mesuré sur PC **[MESURE PC]**

### 5.1 Thread caméra : A/B entre HEAD (avant le lot) et l'arbre courant

Même banc `crates/ffi/examples/vq_ffi_bench.rs` (source identique dans HEAD et dans l'arbre
courant), deux binaires release : (A) HEAD extrait par `git archive HEAD` dans
`work/instr/rx-fix/head` (hors dépôt), (B) l'arbre courant (lot + corrections). Les deux copies
partagent les empreintes cargo dans le même répertoire cible (hachage relatif au workspace) : un
premier essai donnait deux binaires identiques. Les paquets du workspace ont donc été nettoyés
(`cargo clean --release -p …`) avant chaque construction, et `cmp` confirme deux binaires
différents. Entrée : 600 présentations PNG 1344×768 (`vorqalux export-frames f48k.bin --count
600 --scale 3`, 48 Kio, 200 états distincts), démodulation séquentielle (`--demod-threads 0`),
session confirmée (le banc confirme le manifeste ; transfert non terminé avec 200 états).
Exécutions alternées A, B sur la même machine (i9-13980HX, **partagée avec d'autres agents qui
compilent**). Temps moyen d'un appel `process_frame` (ms) :

| Série | Manches | Appels par manche | A (HEAD) | B (courant) | Rapport B/A par manche |
|---|---|---|---|---|---|
| 1 (`--repeat 3`) | 5 | 1 800 | 14,30 ; 13,95 ; 14,36 ; 16,85 ; 12,98 | 13,53 ; 15,16 ; 13,21 ; 19,80 ; 14,53 | 0,946 ; 1,087 ; 0,920 ; 1,175 ; 1,119 |
| 2 (`--repeat 1`, ordre alterné) | 12 | 600 | 9,12 à 23,43 | 9,07 à 29,89 | médiane 1,018, de 0,849 à 1,495 |

Sur les 17 manches : rapport médian 1,052, moyenne géométrique 1,055, étendue 0,849 à 1,495.
Lecture : la charge de la machine varie plus d'une manche à l'autre (A seul va de 9,1 à
23,4 ms) que l'écart cherché. **Aucun surcoût n'est démontré ; un surcoût de l'ordre de 5 %
n'est pas exclu.** Au thread caméra, le seul changement de code est l'ordre des opérations sous
le verrou de télémétrie (§2.1). Le reste du coût du lot est au thread de réception (§5.2), qui
tourne en parallèle et peut prendre du temps processeur au thread caméra sur une machine chargée.
Une mesure propre demanderait une machine au repos (ai1) ou le téléphone : **NOT RUN**.

### 5.2 Coûts unitaires des ajouts (thread de réception, instantané)

Banc `instrumentation_cost_is_measured` (`cargo test --release -p vq-ffi --test funnel_e2e
instrumentation_cost -- --ignored --nocapture`), deux exécutions sur le code corrigé. Les
exécutions du rapport initial, dont deux portaient sur un code antérieur, sont retirées.

| Grandeur | Exéc. 1 | Exéc. 2 |
|---|---|---|
| classement par paquet, thread de réception (compteurs appelant + identité, ns) | 4,70 | 2,00 |
| clôture d'une fenêtre de 1 080 paquets mélangés, 4 voies (µs) | 30,8 | 13,8 |
| construction d'un relevé `Funnel` (ns) | 48 | 26 |
| `rates_since` (ns) | 65 | 21 |
| sérialisation JSON d'un relevé, 1 487 octets (µs) | 2,62 | 1,07 |
| `snapshot_json` complet (µs/appel) | 30,7 | 21,6 |
| taille de l'instantané / dont `funnel` + `funnel_rates` (octets) | 10 991 / 2 804 | 10 997 / 2 801 |
| contrôle de non-régression, **pas un coût** : `process_frame` sans trace / avec trace + `packets` (µs/image, 360 appels alternés) | 22 988,7 / 23 009,2 | 19 558,2 / 19 494,8 |

La dernière ligne compare deux sessions qui exécutent **le même code** au thread caméra (la trace
et la fenêtre `packets` vivent au thread de réception). Elle vérifie seulement que la trace ne
bloque pas le thread caméra ; elle ne mesure pas le coût de l'instrumentation (voir §5.1).

Lecture :
- Thread de réception, par image P0 (au plus 72 paquets) : 72 × 2,0 à 4,7 ns = 0,14 à 0,34 µs.
  Par seconde : une clôture (14 à 31 µs) et quelques relevés (construction < 0,05 µs,
  sérialisation 1 à 2,6 µs par ligne), soit moins de 0,01 % d'un cœur. Les corrections ajoutent
  au plus deux relevés par session (base au rattachement, fin à la complétion).
- Instantané : `funnel` et `funnel_rates` ajoutent ≈ 2,8 Kio de JSON par appel (4 à 10 Hz).
- Téléphone (Galaxy S24+, ARM) : **NOT RUN**.

## 6. Limites et points ouverts

- **Contrat non modifié, points relevés** : `rendement_symboles = Δsymbols_new /
  Δsymbols_completed` peut dépasser 1 (1,0019 dans la fixture) : les symboles mis en pré-tampon
  avant la confirmation sont comptés complétés à l'assemblage mais stockés au drainage, parfois
  de part et d'autre de la base du moyen (avec la base au premier accrochage ; depuis que la
  base est prise au rattachement, après le drainage fait par `confirm`, la fixture donne 1,0) ;
  `rendement_utile` instantané peut dépasser 1 (1,42 dans la fixture actuelle : un chunk entier
  est prouvé d'un coup, §5 du contrat). La règle 1 de `utile_final_octet_s` (`null` dès que
  `sessions_resumed` change) ne touche plus le moyen : une reprise automatique rebase le moyen,
  donc `sessions_resumed` ne change pas entre la base et la fin.
- `phy_frames_seen` ne compte pas une image dont le rapport de démodulation manquerait
  (`E_INTERNAL` sans panique) ni les appels après fermeture (`E_CLOSED`) ; ni l'un ni l'autre
  n'est observé dans les tests.
- `phy_packets_dropped` = `packets_backlog_dropped` : la troncature d'un lot à
  `MAX_PACKETS_PER_FRAME` (72 = 18 × 4) est impossible en P0 ; un profil dense devra la compter.
- La fenêtre `packets` est datée à l'ingestion, pas à la capture ; elle ne porte que les paquets
  V1 (pas le chemin bulk) et identifie les paquets sans le tag de session (deux diffusions
  simultanées sont impossibles avec un seul écran).
- Le relevé de base du débit moyen est pris sous le verrou de l'appel `confirm` /
  `resume_session`, ou au tour du thread de réception (période 50 ms) qui suit une reprise
  automatique ou le premier accrochage ; le relevé de fin, au tour où la session devient
  complète : les deux bornes ont une résolution de 50 ms. Les débits instantanés utilisent le
  temps mural, les moyens le temps actif. Le rattachement d'une reprise automatique (champ
  antérieur `verified_at_attach`) est relevé après le `poll` du même tour : un chunk prouvé dans
  ce tour serait compté « repris » (non observé ; inchangé par ce lot).
- `throughput.verified_bytes_per_s_avg` (antérieur) court après la complétion ; il n'a pas été
  modifié (sémantique d'un champ existant).
- La ligne `fail` n'est exercée par aucun test : depuis `vq-ffi`, rien ne met le récepteur en
  état `Error` sans modifier d'autres crates. Les seules causes (`Session::suspend`) sont une
  collision de tag (`weaken_tag_check_for_tests`, `#[cfg(test)]` interne à `vq-rx`), un
  SHA-256 final différent du manifeste (il faudrait un manifeste forgé, que `TxSession` ne
  produit pas) ou une erreur d'E/S autre que « disque plein » (le disque plein donne
  `LOW_STORAGE`, récupérable). Le code de la ligne `fail` suit le même chemin que celui de
  `complete` (relevé construit par `RxCore::funnel`, puis écrit).
- `crates/ffi/src/session/framedump.rs::sampling_and_frame_cap_are_strict` (code non modifié) a
  échoué une fois sur une exécution de la suite complète sous charge (thread d'écriture plus lent
  que les 2 ms prévues), puis a passé 5 fois sur 5 isolément et à la relance de la suite :
  sensibilité au temps préexistante.
- Les fixtures `snapshot_funnel.json` et `snapshot_funnel_resumed.json` contiennent, comme
  `snapshot_complete.json`, le chemin local du fichier final du test (`final_file.path`).

## 7. Reproduction

```bash
source tools/env.sh
export CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/wf-instr-rx
cargo fmt -p vq-ffi -- --check
cargo clippy -p vq-ffi --all-targets -- -D warnings
cargo test -p vq-ffi
# Fixtures Android et trace conservée (facultatif ; chemins ABSOLUS, car le test s'exécute
# dans crates/ffi) :
FIX=$PWD/apps/android/app/src/test/resources/native-fixtures
VQ_WRITE_FUNNEL_FIXTURE=$FIX/snapshot_funnel.json \
VQ_WRITE_FUNNEL_RESUMED_FIXTURE=$FIX/snapshot_funnel_resumed.json \
VQ_WRITE_FUNNEL_TRACE=D:/dev/VORQALUX/work/instr/rx/trace.jsonl \
  cargo test -p vq-ffi --test funnel_e2e -- trace_funnel resumed_session
# Banc de coût :
cargo test --release -p vq-ffi --test funnel_e2e instrumentation_cost -- --ignored --nocapture
VQ_ANDROID_TARGET_DIR=D:/dev/VORQALUX/.target/wf-instr-rx-android tools/build-android-libs.sh
(cd apps/android && ./gradlew --offline lint testDebugUnitTest assembleDebug checkDebugApkPolicy)
```

A/B du thread caméra (§5.1), hors dépôt, sous `D:/dev/VORQALUX/work/instr/rx-fix` :

```bash
W=D:/dev/VORQALUX/work/instr/rx-fix; PK="-p vq-ffi -p vq-rx -p vq-phy -p vq-wire -p vq-content -p vq-fountain -p vq-sched -p vq-sim"
git archive HEAD Cargo.toml Cargo.lock crates apps/cli apps/desktop | tar -x -C $W/head
(cd $W/head && cargo build --release -p vorqalux --bin vorqalux \
  && cargo clean --release $PK && cargo build --release -p vq-ffi --example vq_ffi_bench)
cp $CARGO_TARGET_DIR/release/vorqalux.exe $W/bin/vorqalux-head.exe
cp $CARGO_TARGET_DIR/release/examples/vq_ffi_bench.exe $W/bin/bench-head.exe
cargo clean --release $PK && cargo build --release -p vq-ffi --example vq_ffi_bench
cp $CARGO_TARGET_DIR/release/examples/vq_ffi_bench.exe $W/bin/bench-cur.exe
cmp $W/bin/bench-head.exe $W/bin/bench-cur.exe   # doit différer
cd $W && ./bin/vorqalux-head.exe export-frames f48k.bin --out frames --count 600 --scale 3
for r in 1 2 3 4 5; do for v in head cur; do ./bin/bench-$v.exe --frames frames --store store-$v --repeat 3; done; done
```

## 8. Corrections après relecture

Revue adverse du lot : deux défauts majeurs (colonne « Moyen ») et cinq mineurs. Chaque défaut a
d'abord été vérifié ; tous sont fondés. Les tests ajoutés échouent sur le code d'avant la
correction (échec montré ci-dessous) et passent après, sauf le test de pause (§8.7), qui
comblait une lacune de couverture et passait déjà.

### 8.1 Majeur : base du moyen jamais rebasée (deux fichiers sur un handle, reprise automatique)

- **Vérification.** `FunnelHistory.first_lock` n'était posé qu'une fois par handle. Contre-exemple
  `cx2` du relecteur relancé avant correction **[SIMULATION IDÉALE]** : après B, « moyen utile
  1 492,5 o/s × 32,932 s = 49 152 octets » (octets de B seuls sur la durée A + B), alors que
  `throughput.verified_bytes_per_s_avg` = 2 614,6 o/s dans le même instantané.
- **Test d'abord.** `automatic_resume_rebases_the_average_on_the_resumed_session` échoue avant la
  correction : `utile moyen null`, `average_basis = temps_actif_depuis_premier_accrochage`,
  `average_since_ms = 94`, utile instantané 52 841,0 o/s. Le scénario à deux fichiers est couvert
  par `average_follows_the_active_session_and_stops_at_completion` (il échouait d'abord sur le
  défaut 8.2, voir ci-dessous).
- **Correction** (`session/funnel.rs`, `session/rxcore.rs`, `session/mod.rs`) :
  `RxCore::update_attach` rend vrai quand une autre session est rattachée. `refresh_attach`
  (sous le verrou de `confirm` et de `resume_session`) et le tour du thread de réception (reprise
  automatique) appellent alors `on_new_session`, qui fait `FunnelHistory::rebase`. La base passe
  au relevé courant, ou au premier accrochage si l'écran n'a pas encore été accroché, et la fin
  est effacée. Nouveaux champs de l'instantané : `average_basis` dynamique
  (`temps_actif_depuis_rattachement_session` ou `temps_actif_depuis_premier_accrochage`) et
  `average_until_ms`. Aucun champ existant n'est retiré.
  Même occasion : les drapeaux `complete`/`fail` de la trace sont réarmés pour la nouvelle
  session. Avant, une seule ligne `complete` était écrite par trace, et le second fichier n'avait
  pas de ligne `complete` portant son entonnoir.
- **Après.** Les cinq tests `funnel_e2e` passent. `cx2` relancé : après A, 4 800,0 o/s ×
  10,240 s = 49 152 ; après B, 5 048,5 o/s × 9,736 s = 49 152 (octets de B / temps actif de B),
  contre `throughput.verified_bytes_per_s_avg` = 5 031,4 o/s. `cx3` : « moyen utile
  27 666,9 o/s sur 9,475 s » (null avant), `throughput` 27 562,2 o/s. Tests unitaires
  `average_is_rebased_on_each_session_and_frozen_at_completion` et
  `session_attached_before_the_first_lock_takes_its_base_at_the_lock`.

### 8.2 Majeur : le moyen courait après la complétion

- **Vérification.** `average` prenait l'instantané courant comme fin et le temps actif court sans
  image. Le test `average_follows_the_active_session_and_stops_at_completion`, lancé avant la
  correction **[SIMULATION IDÉALE]**, échoue sur `moyen figé à la complétion` : 1,5 s plus tard
  sans image, `seconds` passe de 20,535 à 22,035 et `utile_final_octet_s` de 2 393,6 à
  2 230,6 o/s.
- **Correction.** Au tour du thread de réception où tous les chunks de la session active sont
  prouvés (`chunks.verified ≥ chunk_count`, ou fichier publié), `FunnelHistory::freeze` garde le
  relevé et le temps actif de fin. `average` s'arrête à ce relevé et `average_until_ms` le date.
  Une révocation (session redevenue incomplète) appelle `unfreeze`. Documenté dans les deux
  `NativeCore.kt` (identiques), dans `Snapshot.kt`/`Funnel.kt` et au §2.3.
- **Après.** Le test passe : moyen identique au champ près 1,5 s plus tard, et durée du moyen ≤
  `time.session_active_ms`. `cx1` relancé : « 3 789,4 o/s sur 12,971 s → 3 789,4 o/s sur
  12,971 s » sans image en 3 s. Son assertion « le moyen baisse » échoue désormais, comme
  attendu. Fixture actuelle : `average_until_ms` = 31 746 contre `since_create_ms` = 32 956 ;
  moyen sur 30,711 s, contre 31,946 s pour `time.session_active_ms`, qui court encore.

### 8.3 Mineur : banc « avec/sans instrumentation » nul au thread caméra

- **Vérification.** Fondé : les deux sessions du banc exécutent le même `process_frame`.
- **Correction.** Vrai A/B entre HEAD et l'arbre courant (§5.1, 17 manches alternées, rapport
  médian 1,052, étendue 0,849 à 1,495 : non résolu sur une machine partagée). L'ancienne ligne
  est renommée « contrôle de non-régression, pas un coût ». Les exécutions antérieures, dont
  deux sur un autre code, sont remplacées par deux exécutions du code corrigé (§5.2). Piège
  relevé au passage : deux copies du workspace dans un même `CARGO_TARGET_DIR` partagent leurs
  empreintes. Sans `cargo clean -p`, le binaire « courant » était celui de HEAD (`cmp` :
  identiques).

### 8.4 Mineur : géométrie P0 et fenêtre codées en dur dans l'interface ; Cumul « Global »

- **Vérification.** Fondé : le texte de `SettingsScreens.kt` (96, 60, 32 octets) et l'en-tête
  « Inst. 5 s » de `Components.kt` étaient codés en dur. La colonne Cumul de « Global » montrait
  `bytesVerified`. Dans la fixture reprise, `bytes_verified` = 816 432 et
  `bytes_verified_optical` = 262 144.
- **Correction.** `FunnelTable.legend(s)` lit `funnel_rates.geometry`, `instantHeader(s)` lit
  `window_ms` (tiret long, `Format.UNKNOWN`, si absent), et `spans(s)` dit la base et l'arrêt à la complétion.
  `FunnelRowsTable` reçoit l'en-tête en paramètre. La ligne « Global » affiche
  `bytesVerifiedOptical`. Fins de ligne CRLF de `Components.kt` et `SettingsScreens.kt`
  conservées.
- **Tests JVM.** `legendAndHeaderFollowTheSnapshotGeometry` : la fixture réelle, dont le test
  remplace la géométrie (255/223/200) et la fenêtre (2 500 ms), donne « Inst. 2,5 s » et
  « 255 octets », sans 96, 60 ni 32. `globalYieldCumulIsOpticalBytesAfterAResume` porte sur la
  nouvelle fixture réelle `snapshot_funnel_resumed.json`, écrite par
  `resumed_session_splits_optical_and_resumed_bytes`. Le test P0 existant vérifie aussi « Inst.
  5 s » et le texte en 96/60/32.

### 8.5 Mineur : ligne `packets` lue par aucun outil

- **Vérification.** Fondé : `apps/cli/src/trace_analysis.rs` n'a pas de branche `packets`, qui
  tombe dans `_ => stats.evenements_inconnus += 1`.
- **Correction.** Le §3 dit maintenant que le calcul n'est pas outillé et décrit le
  rapprochement manuel. La branche demandée au lot « analyse » est listée comme point ouvert.
  `apps/cli` est hors du périmètre de ce lot.

### 8.6 Mineur : chiffres variables cités comme fixes

- **Vérification.** Fondé. Deux exécutions après correction donnent, voie B, `Σ data_distinct` =
  4 372 et 4 218, contre 4 234 chez le relecteur et 4 304 dans le rapport. `Σ data` = 8 251 et
  `Σ data_first_seen` = 4 134 restent identiques.
- **Correction.** Tableau du §3 : sommes stables et variables séparées, avec les valeurs de
  chaque exécution. Même correction au §4 pour `fragments_new`, `fragments_duplicate` et
  `symbols_*` : 8 366/16 154/1 034, puis 8 318/16 137/1 028 avec 65 fragments pour un chunk déjà
  vérifié. Ces valeurs dépendent de l'instant où la preuve du chunk tombe.

### 8.7 Mineur : tests sans pause, sans plusieurs sessions, sans ligne `fail`

- **Vérification.** Fondé pour la pause et les sessions multiples. Pour la ligne `fail`, l'ajout
  est impossible dans le périmètre (voir §6).
- **Ajouts.** `pause_with_batches_in_flight_keeps_the_invariants` vérifie I1 avec
  `packets_ignored_paused > 0` et `Σ refused_or_paused > 0` égal à `packets_ignored_paused +
  packets_invalid`. Ce test passe aussi sur le code d'avant la correction : c'était une lacune de
  couverture, pas un défaut du code. `average_follows_the_active_session_and_stops_at_completion`
  couvre deux fichiers sur un handle, avec invariants et monotonie ligne à ligne et deux lignes
  `complete`. `automatic_resume_rebases_the_average_on_the_resumed_session` couvre la reprise
  automatique.
- **Non fait.** Ligne `fail` : aucune voie depuis `vq-ffi` sans modifier `vq-rx` ou
  `vq-sched` (§6). Le point reste ouvert.
