# M4, instrumentation de l'émetteur : ce qui est réellement affiché

Date : 2026-12-02. Contrat : `docs/TRACE_FUNNEL.md` §6.2 (objet `emission`, journal par
présentation). Nature des chiffres de ce rapport : **tests unitaires** et **simulation, sans
écran** (sous-commande cachée `vorqalux-tx simulate` : vrai diffuseur, vraie file de
pré-calcul, vraie instrumentation, mais aucune fenêtre, aucun GPU et une horloge de présentation
simulée). Aucune diffusion plein écran n'a été lancée : `send` / `selftest` réels avec
`--txlog`, interface graphique en diffusion et essai téléphone : **NOT RUN**.

Ce rapport a été mis à jour après la relecture adverse du lot : les corrections sont
résumées au §9, et les sections 3, 4, 6, 7 et 8 décrivent l'état corrigé.

## 1. Ce qui a changé

| Lieu | Changement |
|---|---|
| `crates/sched/src/broadcast.rs` | `BroadcastCounters` : 7 compteurs cumulés par voie (B, H, V, D) ajoutés ; méthodes `codeword_bytes`, `packet_bytes`, `payload_bytes` ; `StateSummary` / `DataId` (résumé borné de chaque état) ; champ `TickFrame::states` ; constantes `CODEWORD_BYTES` (96), `PACKET_BYTES` (60), `FRAGMENT_PAYLOAD_BYTES` (32), `FRAGMENTS_PER_SYMBOL` (8), `SYMBOL_BYTES` (256), `TILES_PER_STATE` (18), tirées de `vq_wire` |
| `crates/sched/src/lib.rs` | exports |
| `crates/sched/tests/emission_counters.rs` | 5 tests (nouveau) |
| `apps/desktop/src/emission.rs` | `EmissionRecorder` (une entrée par présentation réelle, sans horloge propre), objet `Emission` (nouveau) |
| `apps/desktop/src/txlog.rs` | journal `--txlog` : file bornée, thread d'écriture (nouveau) |
| `apps/desktop/src/offscreen.rs` | simulation sans écran (`simulate`, cachée) (nouveau) |
| `apps/desktop/src/broadcast.rs` | boucle de rendu : horodatage QPC, comptes après présentation effective, journal, débits mesurés dans `LiveStats` |
| `apps/desktop/src/win32.rs`, `Cargo.toml` | `qpc_ns()` / `qpc_frequency()` (`QueryPerformanceCounter`) ; fonctionnalité `Win32_System_Performance` de `windows-sys` (déjà dépendance, aucune nouvelle crate) |
| `apps/desktop/src/main.rs`, `app.rs` | `--txlog` pour `send` et `selftest`, objet `emission` au premier niveau du bilan JSON, bilan texte |
| `apps/desktop/src/gui.rs` | débit brut affiché et charge utile émise mesurés pendant la diffusion |

Aucun changement de l'ordre d'émission ni du contenu des paquets : le classement réutilise le
`PacketV1` déjà produit par `TxSession::next_packet` avant `try_to_wire`. Les tests existants
de vq-sched (`p0_order`, `joint`, `broadcast`, `end_to_end`, `session`, `r1s`, `coverage`)
passent sans modification. Aucun champ existant des bilans n'est retiré ni renommé.

### 1.1 Correction incidente de la boucle de rendu

Avant ce lot, si l'acquisition du tampon d'échange échouait (`Timeout`, `Occluded`, `Outdated`,
`Lost`), l'itération suivante retirait une **nouvelle** présentation logique : la précédente,
déjà retirée de la file, n'était jamais affichée (ses paquets étaient sautés, contrairement à
la doctrine « aucun paquet n'est sauté »). La présentation retirée reste désormais en attente
(`awaiting`) jusqu'à sa présentation effective. En conséquence, `logical_frames`,
`pipeline_underflows` et `paused_presents` de `LiveStats` sont comptés après `present`, pas au
retrait. Cette correction n'a pas pu être éprouvée en plein écran (NOT RUN).

## 2. Compteurs de vq-sched

Mis à jour dans `Broadcaster::present` après construction complète du lot de 18 paquets d'une
voie (en cas d'erreur, la voie fautive ne compte rien). Tous `[u64; 4]`, cumulés, monotones,
sans allocation :

| Champ | Définition |
|---|---|
| `lane_updates` (existant) | états neufs de la voie |
| `packets` (existant) | paquets affectés aux tuiles = `lane_updates × 18` |
| `packets_manifest`, `packets_data`, `packets_idle` | partition de `packets` par `PacketV1::ptype` |
| `fragments_source`, `fragments_repair` | partition de `packets_data` : ESI < K ou ≥ K |
| `symbols_source`, `symbols_repair` | symboles dont le fragment `frag = 7` a été émis |
| `prolonged` (existant) | présentations sautées par l'appelant (`present(n)` avec trou) |

Comptage des symboles : toutes les politiques émettent les 8 fragments d'un symbole consécutifs
dans le flux de la voie, seulement interrompus par les slots manifeste (en-tête de `policy.rs`) ;
le dernier fragment émis marque le symbole complet. Après une reprise au milieu d'un symbole,
le symbole est compté à son `frag = 7` même si ses premiers fragments l'avaient été dans une
diffusion précédente.

`TickFrame::states[voie]` résume l'état **affiché** par chaque voie (mis à jour ou tenu) :
`slot_first` (slot du premier paquet de l'état), nombre de paquets par type, fragments et
symboles sources / réparations, premier et dernier paquet de données (`DataId` : bloc, ESI,
fragment). Taille fixe, copiable.

Les compteurs d'une `TickFrame` sont cumulés jusqu'à elle comprise. La boucle de rendu ne lit
que ceux de la dernière `TickFrame` **effectivement présentée** : le pré-calcul peut avoir
produit d'autres images, jamais montrées, qui n'entrent pas dans le bilan.

Tests (`crates/sched/tests/emission_counters.rs`, simulation logique) : chaque résumé d'état est
recalculé indépendamment sur une seconde session identique (P0 et fenêtre conjointe, toutes voies
ou B seule, présentations sautées) ; sommes par voie = slots émis ; octets = paquets × taille ;
P0 : `packets_manifest = ceil(slots / 16)` ; 400 présentations à 60 Hz donnent
`lane_updates = [67, 134, 134, 134]` et `(67 + 3 × 134) × 18` paquets ; B seule, 4 000
présentations : au moins 1 025 symboles sources puis des réparations ; la file de pré-calcul
transporte les mêmes compteurs et résumés que le calcul synchrone ; une présentation en erreur
(fichier modifié) laisse des partitions cohérentes.

## 3. Objet `emission` du bilan

Écrit au premier niveau du bilan JSON de `send --report` et `selftest --report` (et de
`simulate --report`), répété dans la ligne `end` du journal. Champs du contrat §6.2, dans son
ordre : `emission_version` (1), `run_id` (`tx-<pid>-<ms Unix hex>`), `profile` (`P0`),
`schedule` (`PolicyChoice::name`), `manifest_id` (hexadécimal complet), `geometry` (mêmes noms
et valeurs que `FunnelGeometry::v1_p0()` : 96, 60, 32, 8, 256), `tiles_per_state` (18),
`utc_start`, `utc_end`, `first_present_ns`, `last_present_ns`, `duration_s`, `paused_s`,
`presentations`, `presentations_paused`, `missed_refreshes`, `late_presentations`,
`pipeline_underflows`, `journal_dropped`, `lanes[]` (B, H, V, D : `lane`, `active`,
`states_displayed`, `states_prolonged`, `packets`, `packets_manifest`, `packets_data`,
`packets_idle`, `fragments_source`, `fragments_repair`, `symbols_source`, `symbols_repair`,
`codeword_bytes`, `packet_bytes`, `payload_bytes`), `totals`.

Ajouts (débits côté émetteur uniquement, jamais d'estimation de réception) :

| Champ | Formule |
|---|---|
| `active_s` | `duration_s − paused_s` (`null` si ≤ 0) |
| `brut_affiche_octet_s` | `totals.codeword_bytes / active_s` (contrat §6.2) |
| `charge_utile_emise_octet_s` | `totals.payload_bytes / active_s` (manifeste + données, 32 o par paquet) |
| `donnees_emises_octet_s` | `totals.packets_data × 32 / active_s` |
| `source_emise_octet_s` | `totals.fragments_source × 32 / active_s` |
| `logical_presentations` | présentations logiques neuves effectivement présentées |
| `symbols_source_distinct` | symboles sources **distincts** (bloc, ESI < K) émis au moins une fois, toutes voies (§9.6) |
| `source_distincte_emise_octet_s` | `symbols_source_distinct × 256 / active_s` (octets nominaux de symbole) |
| `nominal_hz`, `clock`, `missed_refreshes_method`, `nature` | contexte (`ecran` ou `simulation, sans écran`) |
| `source` | `materiel` (écran réel) ou `simulation` (sans écran) : mêmes mots que la trace du récepteur, lus par `analyze-trace` (§9.2) |
| `journal_truncated` | lignes `present` non écrites, taille maximale du journal atteinte (§9.5) |

Par voie et dans `totals`, ajout de `states_prolonged_underflow` (§9.7).

**Les champs `symbols_source`, `fragments_source` et `source_emise_octet_s` comptent des
émissions** : un symbole réémis par un nouveau cycle du carrousel, ou émis sur plusieurs voies,
y est compté à chaque fois. Ce ne sont pas des symboles sources distincts. Le nombre de
symboles distincts est `symbols_source_distinct`.

Précisions de mise en œuvre :
- `states_prolonged` = `prolonged` du diffuseur, comme le définit le contrat. Il vaut 0 en
  diffusion réelle, car la file de pré-calcul appelle `step()` et ne saute aucune présentation.
  `states_prolonged_underflow` compte, pour une voie active, les présentations où l'état a été
  tenu faute d'image prête : il vaut `pipeline_underflows`.
- `paused_s` : somme des intervalles (QPC) qui se terminent sur une présentation en pause.
- Ancre UTC unique : QPC puis horloge murale lus l'un juste après l'autre
  (`UtcAnchor::capture`), avant la boucle de rendu. `utc_start` et `utc_end` en dérivent
  (`utc_anchor + (t_ns − t_ns_anchor)`), sans seconde lecture de l'horloge murale, qui pourrait
  avoir été recalée entre-temps. La ligne `start` du journal porte la même ancre (`utc_ref`,
  `t_ns_ref`). En simulation, `utc_start`, `utc_end` et `utc_ref` valent `null`.
- `missed_refreshes` : estimation existante, `round(intervalle / période) − 1` au-delà de
  1,5 période, l'intervalle étant celui entre deux acquisitions du tampon d'échange (Fifo,
  latence 1). Un débit vaut `null` (jamais 0 fabriqué) si la durée active est nulle.

Le bilan texte de `send` / `selftest` ajoute les lignes `émission`, `débit brut affiché mesuré`,
une ligne par voie active et le bilan du journal.

## 4. Journal par présentation (`--txlog FICHIER.jsonl`)

Option de `send` et `selftest` (et de `simulate`). Le fichier est créé avant la préparation :
un chemin impossible est refusé avec le code 1 avant tout plein écran. Un `--txlog` ou un
`--report` qui désigne le fichier à diffuser, ou un bilan et un journal confondus, sont refusés
(code 1) avant toute écriture (§9.4). La taille est bornée par `--txlog-max-mb N` (Mo = 10⁶ o,
défaut 1 024, minimum 1). Au-delà, les lignes `present` sont comptées dans
`journal_truncated` au lieu d'être écrites, et les lignes `start` et `end` sont toujours écrites
(§9.5).

Écriture : le thread de rendu copie un `PresentRecord` de taille fixe dans une
`sync_channel` de 4 096 places (34 s à 120 Hz) par `try_send` ; file pleine (ou thread
d'écriture arrêté) ⇒ ligne perdue et comptée (`journal_dropped`). Aucun blocage, aucune
allocation par présentation. Le thread d'écriture **sonde** la file toutes les 20 ms au lieu
d'attendre dans `recv` : avec une attente bloquante, chaque dépôt devait réveiller le thread
d'écriture (mesure §6.2) ; il vide son tampon (`BufWriter` 64 Kio) dès que la file est vide.
Une erreur d'écriture est rapportée (`txlog.error`) sans bloquer le rendu.

Trois sortes de lignes, toutes avec `event` et `run_id` :
- `start` : identification (`profile`, `schedule`, `manifest_id`, `nature`, `source`),
  **horloge murale UTC de référence** `utc_ref` lue juste après le compteur monotone
  `t_ns_ref` (la même ancre que le bilan ; `null` en simulation), `journal_max_bytes`, `clock`,
  `qpc_frequency_hz`, `nominal_hz`, `period_ns`, tenues, voies, `geometry`, C, K, R,
  `file_size`, écran, méthode d'estimation des rafraîchissements manqués ;
- `present` (une par présentation réelle) : `presentation` (rang de la présentation réelle,
  0 = première), `logical` (compteur `n` de la `TickFrame` affichée), `t_ns` (QPC de
  l'acquisition du tampon), `interval_ns` (depuis l'acquisition précédente ; **absent** de la
  première ligne, faute de présentation précédente, §9.1), `missed_refreshes` (estimés avant
  cette présentation), `paused`, `underflow`, `updated` (voies à état neuf, ex. `"HVD"`), `state_index` (indice 0.. de l'état affiché par
  chaque voie, ordre B, H, V, D, `null` si inactive), `states[]` (une entrée par voie mise à
  jour : `lane`, `slot_first`, `packets`, `manifest`, `data`, `idle`, `source`, `repair`,
  `symbols_source`, `symbols_repair`, `first_data` et `last_data` = `[bloc, ESI, fragment]`
  du premier / dernier paquet de données), `work_ns` (acquisition → retour de `present`,
  `null` hors écran) ;
- `end` : `emission` final (avec `journal_dropped` et `journal_truncated`).

Lignes réelles (simulation, sans écran, P0, 120 Hz, run `tx-35524-1a23843b0b9`, états
abrégés à une voie, produites avant les corrections du §9 ; les lignes `present` suivant la
première ont gardé la même forme) :

```json
{"event":"present","run_id":"tx-35524-1a23843b0b9","presentation":6,"logical":6,"t_ns":101863247989700,"interval_ns":8333333,"missed_refreshes":0,"paused":false,"underflow":false,"updated":"HVD","state_index":[0,1,1,1],"states":[{"lane":"H","slot_first":18,"packets":18,"manifest":1,"data":17,"idle":0,"source":17,"repair":0,"symbols_source":2,"symbols_repair":0,"first_data":[4,2,0],"last_data":[4,4,0]}],"work_ns":null}
{"event":"present","run_id":"tx-35524-1a23843b0b9","presentation":48,"logical":47,"t_ns":101863597989700,"interval_ns":8333333,"missed_refreshes":0,"paused":false,"underflow":true,"updated":"","state_index":[3,7,7,7],"states":[],"work_ns":null}
{"event":"present","run_id":"tx-35524-1a23843b0b9","presentation":113,"logical":112,"t_ns":101864147989700,"interval_ns":16666667,"missed_refreshes":1,"paused":false,"underflow":false,"updated":"","state_index":[9,18,18,18],"states":[],"work_ns":null}
```

Usage visé (`research/lab/docs/RESONANCE.md` §5.4, lecture seule) : attribuer un saut de phase observé
par la caméra à un rafraîchissement manqué. Le journal donne, pour chaque présentation, son
instant QPC, l'intervalle et l'estimation des rafraîchissements manqués, et l'état affiché par
chaque voie ; l'alignement avec la trace du récepteur passe par `utc_ref` / `utc_start` (pas
d'horloge commune, incertitude = écart des horloges murales) ou par un décalage explicite.

## 5. Interface graphique

Pendant la diffusion (et dans « Dernière diffusion »), la grille d'état affiche, à côté du
« débit émis théorique » existant : « Débit brut affiché (mesuré) » (global sur la durée
active et dernière seconde environ, mots de code de 96 o, toutes voies), « Charge utile émise
(mesurée) » (global, dernière seconde, dont sources émises, réémissions comprises) et, avec un
journal, ses lignes, ses lignes perdues et ses lignes non écrites faute de place. Grandeurs
côté émetteur uniquement. Les débits sont recalculés à chaque publication (10 fois par
seconde), pas à chaque présentation. Rendu visuel de l'interface : NOT RUN (aucune fenêtre
ouverte).

## 6. Mesures hors écran (simulation, sans écran)

Fichier pseudo-aléatoire de 4 Mio (C = 16, K = 1025, R = 257), binaire `--release`, poste de
développement Windows (QPC à 10 MHz, résolution 100 ns). Commande type :
`vorqalux-tx simulate sample_4MiB.bin --seconds 10 --hz 120 [--paced] [--schedule p0]
[--underflow-every 97 --missed-every 113] --report R.json --txlog J.jsonl`.

### 6.1 Bilans sur 10 s simulées à 120 Hz, quatre voies (tenues 12/6)

| Cas | Présentations / logiques / prolongées / manquées | Durée (s) | Paquets | Brut affiché (o/s) | Charge utile (o/s) | Sources (o/s) |
|---|---|---:|---:|---:|---:|---:|
| `joint:64`, cadencé, sans injection | 1 200 / 1 200 / 0 / 0 | 9,991666667 | 12 600 | 121 060,9 | 40 353,6 | 37 829,9 |
| `p0`, injections (1 prolongation / 97, 1 manqué / 113) | 1 200 / 1 188 / 12 / 10 | 10,075 | 12 474 | 118 859,0 | 39 619,7 | 37 139,1 |

Cas sans injection, par voie : B 100 états, 1 800 paquets (113 manifeste, 1 687 données),
210 symboles sources ; H, V, D 200 états, 3 600 paquets (225 manifeste, 3 375 données),
421 symboles sources ; totaux 1 209 600 o de mots de code, 756 000 o de paquets, 403 200 o de
charge utile. Aucune réparation en 10 s (chaque voie reste dans les K sources de ses blocs).
Cas avec injections : 12 prolongations faute d'image prête par voie active
(`states_prolonged_underflow` ; `states_prolonged` = 0 depuis la correction §9.7),
10 présentations en retard d'un rafraîchissement.

Remesuré après les corrections du §9 (binaire `--release`, mêmes commandes, fichier
pseudo-aléatoire de 4 Mio régénéré) : brut 121 060,9 o/s, charge utile 40 353,6 o/s,
sources émises 37 829,9 o/s, 12 600 paquets, journal de 1 202 lignes et 435 784 o pour le cas
cadencé ; 1 200 / 1 188 / 12 / 10, 10,075 s, 118 859,0 o/s pour le cas avec injections. Les
symboles sources distincts égalent les symboles sources émis sur 10 s : 1 473 sur 1 473 (cadencé)
et 1 459 sur 1 459 (injections). Aucun symbole n'est réémis en 10 s. Le débit source distinct
(37 740,3 et 37 072,4 o/s) est un peu plus bas que le débit source émis, parce qu'il ne compte
que les symboles complets (256 o au fragment 7), alors que `source_emise_octet_s` compte tous les
fragments.

Le débit brut théorique à 120 Hz est 1 260 paquets/s × 96 o = 120 960 o/s. Le brut mesuré
(121 060,9) le dépasse de 0,083 % parce que la formule du contrat divise les octets de
1 200 états présentés par `last − first`, soit 1 199 intervalles (biais d'une période, voir §7).

### 6.2 Coût de l'instrumentation par présentation

Mesuré par QPC autour de `EmissionRecorder::on_present` et du dépôt dans la file du journal
(hors écran : sans le rendu GPU ni `present`), 1 200 présentations par essai :

| Essai | moyenne | p50 | p99 | p99,9 | max |
|---|---:|---:|---:|---:|---:|
| cadencé 120 Hz, journal, écrivain en attente bloquante (version abandonnée) | 16 699 ns | 13 600 ns | 45 100 ns | 754 500 ns | 1 287 600 ns |
| cadencé 120 Hz, journal, écrivain en sondage (version livrée), essai 1 | 2 898 ns | 2 600 ns | 8 700 ns | 33 800 ns | 51 100 ns |
| idem, essai 2 | 2 664 ns | 2 400 ns | 6 000 ns | 28 500 ns | 151 200 ns |
| cadencé 120 Hz, sans journal, essai 1 | 1 769 ns | 1 600 ns | 4 800 ns | 10 700 ns | 20 000 ns |
| cadencé 120 Hz, sans journal, essai 2 | 2 032 ns | 1 900 ns | 5 400 ns | 7 700 ns | 23 000 ns |
| non cadencé, journal, `p0` avec injections | 302 ns | 200 ns | 1 500 ns | 3 900 ns | 19 600 ns |
| après §9 : cadencé 120 Hz, journal, `joint:64` | 4 547 ns | 3 500 ns | 14 300 ns | 33 800 ns | 34 700 ns |
| après §9 : non cadencé, journal, `p0` avec injections | 294 ns | 200 ns | 1 400 ns | 2 900 ns | 16 800 ns |

Les corrections du §9 n'ajoutent rien au thread de rendu par présentation. L'ancre UTC est lue
une fois avant la boucle, la borne de taille est vérifiée par le thread d'écriture, et le
marquage des symboles distincts se fait dans le thread de pré-calcul : un bit dans une table de
C × K bits allouée à la création du diffuseur. Le coût cadencé varie d'un essai à l'autre (même
ordre de grandeur que les essais 1 et 2).

« Cadencé » : le thread dort jusqu'à l'instant simulé de chaque présentation, comme un thread
de rendu qui attend la synchronisation verticale ; le coût y est plus élevé qu'en boucle
continue (caches froids au réveil). Le budget d'une présentation à 120 Hz est 8,33 ms : le pire
cas livré mesuré (151 µs) en est 1,8 %. Ces chiffres ne mesurent pas le thread de rendu réel
(GPU, pilote) : coût en diffusion réelle NOT RUN. Le classement des paquets dans
`Broadcaster::present` (18 `match` par mise à jour de voie, sur le thread de pré-calcul) n'a
pas été mesuré séparément.

### 6.3 Taille du journal

Simulations non cadencées de 60 s, `joint:64`, mêmes conditions (une ligne `present` par
présentation, plus `start` et `end`) :

| Fréquence, voies | Lignes | Octets pour 60 s (avant §9) | Octets pour 60 s (après §9) |
|---|---:|---:|---:|
| 60 Hz, BHVD | 3 602 | 1 706 113 | 1 706 361 |
| 120 Hz, BHVD | 7 202 | 2 624 267 | 2 631 719 |
| 144 Hz, BHVD | 8 642 | 3 017 835 | 3 026 727 |
| 120 Hz, B seule | 7 202 | 1 987 492 | 1 987 741 |

Après §9, cela fait environ 2,6 Mo par minute à 120 Hz sur quatre voies : 2 631 719 × 60 =
157,9 Mo par heure, soit 6 h 29 min avant la borne par défaut de 1 024 Mo. Les lignes `start`
et `end` portent les champs ajoutés, et la première ligne `present` n'a plus `interval_ns`.
Dans le journal cadencé de 10 s (1 202 lignes, 435 784 octets), les 1 000 lignes sans état
neuf (`states: []`) font 244 à 257 octets, saut de ligne compris, et chaque état neuf ajoute
176 à 186 octets. La ligne `start` fait 939 octets et la ligne `end` 2 969 octets.

Artefact de la simulation **non cadencée** : 7 200 présentations sont produites en 50 à 60 ms,
alors que le thread d'écriture sonde la file toutes les 20 ms. La file de 4 096 places peut donc
déborder. Un premier essai « 120 Hz, B seule » a perdu 164 lignes (7 038 lignes écrites),
comptées dans `journal_dropped` comme prévu. Deux nouveaux essais n'en ont perdu aucune
(7 202 lignes, 1 987 741 o). Une diffusion réelle, ou `--paced`, présente au plus une ligne
par période.

## 7. Limites

- **Statistiques DXGI non lues.** L'API sûre de wgpu 30.0.2 n'expose pas
  `IDXGISwapChain::GetFrameStatistics` (`PresentCount`, `SyncRefreshCount`, `SyncQPCTime`). Le
  chemin existe par `wgpu::Surface::as_hal::<Dx12>()` puis `Surface::swap_chain()` de
  wgpu-hal 30.0.2, mais il exige du code `unsafe` hors de `win32.rs` (interdit par le test
  `unsafe_isolated_and_no_network_api`), la crate `windows` en dépendance directe, et n'a pas
  pu être éprouvé sans plein écran. Les rafraîchissements manqués restent donc l'**estimation**
  existante par intervalles d'acquisition ; `t_ns` est l'instant d'acquisition du tampon, pas
  un horodatage matériel de balayage.
- `duration_s = last_present_ns − first_present_ns` couvre N − 1 intervalles pour N
  présentations : `brut_affiche_octet_s` global surestime d'une période sur la durée (0,083 %
  sur 10 s à 120 Hz, mesuré §6.1). Formule du contrat conservée.
- Le journal ne donne pas l'identité de chacun des 18 paquets d'un état, seulement
  `slot_first`, les comptes par type et le premier / dernier paquet de données ; le reste se
  recalcule hors ligne par vq-sched à partir de (voie, slot) et des paramètres de session
  (`start`), comme prévu par le contrat.
- Taille du journal : ≈ 2,6 Mo/min à 120 Hz, bornée par `--txlog-max-mb` (défaut 1 024 Mo).
  Il n'y a pas de rotation : au-delà de la borne, les lignes `present` sont perdues et
  comptées. Si le disque est plein **avant** la borne, l'écriture s'arrête à la première
  erreur (`txlog.error`) et la dernière ligne peut rester tronquée. `analyze-trace` la compte
  alors comme invalide.
- Contrôle « même fichier » (§9.4) : chemins canoniques, ou chemins absolus si les fichiers
  n'existent pas encore (casse ignorée sous Windows). Deux liens physiques distincts vers un
  même fichier ne sont pas reconnus.
- L'ancre UTC est lue une fois. Une dérive entre QPC et horloge murale sur une longue diffusion
  (ordre du ppm, non mesurée ici) s'ajoute à l'incertitude déclarée par l'analyse.
- À chaque publication (10 par seconde), le thread de rendu construit l'objet `emission`
  (quelques chaînes et un vecteur de 4 voies) : allocation à la cadence de publication, pas
  par présentation, comme la copie de `LiveStats` qui existait déjà.
- La simulation `simulate` n'exerce ni le GPU, ni `present`, ni les échecs d'acquisition : la
  correction §1.1 et `work_ns` ne sont vérifiés que par compilation et relecture.

## 8. Vérification

| Commande | Résultat | Nature |
|---|---|---|
| `cargo fmt -p vq-sched -p vorqalux-tx -- --check` | propre | - |
| `cargo clippy -p vq-sched -p vorqalux-tx --all-targets -- -D warnings` | aucun avertissement | - |
| `cargo test -p vq-sched` | 71 réussis, 1 ignoré (existant) ; avant §9 : 69 | unitaire, simulation logique |
| `cargo test -p vorqalux-tx` | 35 unitaires + 10 CLI réussis, 1 ignoré (plein écran, existant) ; avant §9 : 30 + 8 | unitaire, simulation sans écran |
| `cargo build --release -p vorqalux-tx` | compile | - |
| `vorqalux-tx simulate …` (§6) | bilans et journaux produits | simulation, sans écran |

Tests ajoutés côté application : `emission::tests` (horloge simulée à 120 Hz avec
prolongations, pause et rafraîchissements manqués : sommes par voie, octets = paquets × taille,
débits, dates UTC ; débits `null` sans durée), `txlog::tests` (écrivain bloqué : file pleine,
12 lignes perdues sur 20, jamais de blocage, lignes dans l'ordre, chaque ligne JSON de la forme
attendue ; erreur d'écriture rapportée), `offscreen::tests` (bilan et journal relu cohérents),
`win32::tests::qpc_is_monotonic_and_tracks_instant`, `main::tests::txlog_arguments_are_parsed`,
`tests/cli.rs` : `txlog_option_is_parsed_and_checked_before_fullscreen`,
`simulate_offscreen_writes_emission_report_and_journal`.

NOT RUN : `vorqalux-tx send … --txlog` et `selftest … --txlog` en plein écran, interface
graphique en diffusion, `hardware_selftest_every_display`, tout essai avec téléphone.

## 9. Corrections après relecture

Sept défauts ont été signalés par la relecture adverse : un majeur et six mineurs. Chacun a été
vérifié avant d'être corrigé, et tous étaient fondés. Pour chacun, un test échoue sur le code
d'avant et passe après la correction. Quand le test repose sur une API nouvelle, l'échec
« avant » est une erreur de compilation ou une option inconnue, et c'est indiqué. Aucun test
existant n'a été affaibli. Les tests `p0_order`, `joint` et `broadcast` de vq-sched ne sont pas
modifiés. Nature : tests unitaires, simulation logique et simulation sans écran.

### 9.1 (majeur) Première ligne `present` rejetée par `vorqalux analyze-trace`

- **Constat reproduit.** `vorqalux-tx simulate small.bin --seconds 10 --hz 120 --report r1.json
  --txlog j1.jsonl`, puis `vorqalux analyze-trace rx.jsonl --tx r1.json --txlog j1.jsonl --json`
  (`rx.jsonl` produit par `vorqalux logical small.bin --store st --trace rx.jsonl`). Résultat :
  `"lignes": 1202, "presentations": 1199, "lignes_invalides": 1`. La première ligne contient
  `"interval_ns":null`, et `PresentLine.interval_ns: u64` (apps/cli) refuse `null`.
- **Correction côté émetteur**, la seule possible dans ce lot : `interval_ns` est **omis** de
  la première ligne `present` (`skip_serializing_if`). Il n'y a pas de présentation précédente,
  et un 0 serait une valeur fabriquée. Un champ absent est lu par la CLI actuelle grâce à
  `#[serde(default)]`, et le sera aussi par une future version en `Option<u64>`.
- **Tests.** `offscreen::tests::every_present_line_parses_with_the_analyzer_schema` relit
  chaque ligne `present` d'un journal de `simulate` avec une copie conforme du schéma de la CLI.
  Avant correction : échec, « ligne 2 illisible par l'analyse : invalid type: null, expected
  u64 ». Après : réussi, avec `presentations = emission.presentations` et des paquets égaux
  à `totals.packets`. `txlog::tests::full_queue_…` vérifie que `interval_ns` est absent de la
  première ligne et présent ensuite.
- **Bout en bout après correction** (simulation, sans écran) : `"lignes": 1202,
  "presentations": 1200, "lignes_invalides": 0`, identique sur deux journaux du binaire
  `--release` (cas cadencé `joint:64` et cas `p0` avec injections).
- **Reste à faire hors périmètre** : le test d'intégration demandé, qui relit avec
  `analyze-trace` un journal de `vorqalux-tx simulate`, appartient au lot analyse
  (apps/cli). `TRACE_FUNNEL.md` §6.2 doit préciser que `interval_ns` est absent de la première
  ligne ; ce document appartient au lot contrat.

### 9.2 Heures UTC fabriquées et nature illisible en simulation

- **Constat reproduit.** Le bilan de `simulate` (10 s simulées, calcul en 0,022 s) portait
  `utc_start 2026-12-02T19:54:21.639Z` et `utc_end 2026-12-02T19:54:31.631Z`, et
  `analyze-trace` rendait `emission.source = null`.
- **Correction.** `simulate` n'ancre plus l'horloge murale, même avec `--paced` :
  `utc_start`, `utc_end` et `utc_ref` (ligne `start`) valent `null`. L'objet `emission` et la
  ligne `start` reçoivent le champ `source` : `simulation`, ou `materiel` pour `send`,
  `selftest` et l'interface graphique. Le champ `nature` est conservé.
- **Tests.** `offscreen::tests::simulation_fabricates_no_wall_clock`. Avant correction :
  échec, `left: Some("2026-12-02T19:55:30.067Z") right: None`. Après : réussi (UTC à `null`,
  `source` dans le bilan, la ligne `start` et la ligne `end`).
  `txlog::tests::start_line_and_report_share_one_utc_anchor` vérifie aussi `utc_ref = null`
  et `source` en simulation.
- **Bout en bout.** `analyze-trace` lit désormais `emission.source = "simulation"`. Le
  rapprochement donne `method: "aucun"` au lieu d'un alignement sur des heures fictives.

### 9.3 Biais de l'ancre UTC en diffusion réelle

- **Constat**, à la relecture du code (non mesurable sans plein écran) : le QPC venait de
  l'acquisition de la première image, et l'horloge murale était lue après le dessin, la
  soumission et `present`.
- **Correction.** Une seule ancre, `UtcAnchor::capture(win32::qpc_ns)`, lit le QPC puis
  `SystemTime::now()` sans rien entre les deux. Elle est capturée une fois avant la boucle de
  rendu et sert au bilan (`EmissionRecorder::anchor_utc`) comme à la ligne `start`
  (`StartLine::new(…, anchor.t_ns, Some(anchor.utc), …)`). L'ancrage paresseux dans la boucle
  est supprimé.
- **Test.** `txlog::tests::start_line_and_report_share_one_utc_anchor` : la ligne `start` porte
  l'ancre donnée, et `utc_start` du bilan vaut exactement `utc_ref` plus l'écart QPC
  (1,5 s → `…00.250Z` puis `…01.750Z`). Avant correction, ce test ne compilait pas : il n'y
  avait ni `UtcAnchor`, ni ancre partagée. Le chemin plein écran n'est vérifié que par
  compilation et relecture (NOT RUN).

### 9.4 `--txlog` ou `--report` égal au fichier à diffuser

- **Constat reproduit, et plus large que signalé.** `simulate victim.bin --seconds 1 --txlog
  victim.bin` répondait « erreur : pré-calcul : Failed(SourceChanged(Size { expected: 0,
  actual: 901 })) », et `victim.bin` ne faisait plus que 901 o. `--report victim.bin` rendait
  le code 0 et remplaçait le fichier par le bilan de 4 060 o.
- **Correction.** `check_outputs` (main.rs) refuse avec le code 1, avant toute écriture et
  avant la préparation, un `--txlog` ou un `--report` qui désigne le fichier à diffuser. Il
  refuse aussi un `--report` égal à `--txlog`. Cela vaut pour `send`, `selftest` et
  `simulate`. La comparaison porte sur les chemins canoniques, ou sur les chemins absolus
  (casse ignorée sous Windows) si un fichier n'existe pas encore.
- **Tests.** `tests/cli.rs::outputs_aliasing_the_input_file_are_refused_before_any_write`
  couvre 7 cas : chemin identique, chemin avec `.`, `--report`, bilan égal au journal, `send`
  et `selftest` avec `--display 99`. Avant correction : échec au premier cas, sur le message
  `SourceChanged`. Après : réussi, et le fichier reste identique octet pour octet.
  `main::tests::same_file_detection` complète la couverture. Vérification manuelle :
  `cmp small.bin victim.bin` donne « INTACT » après les deux refus.

### 9.5 Journal sans limite de taille

- **Constat**, à la relecture : `put` écrivait sans aucune borne. La mesure donne 157,9 Mo/h
  à 120 Hz sur quatre voies (§6.3).
- **Correction.** Option `--txlog-max-mb N` (Mo = 10⁶ o, défaut 1 024, entier ≥ 1) sur `send`,
  `selftest` et `simulate`. Le thread d'écriture n'écrit plus une ligne `present` qui ferait
  dépasser la borne : il la compte (`journal_truncated`). Les lignes `start` et `end` sont
  toujours écrites. La ligne `end`, le bilan (`emission.journal_truncated`,
  `txlog.journal_truncated`, `txlog.max_bytes`) et le bilan texte en rendent compte. Le thread
  de rendu reste inchangé.
- **Tests.** `txlog::tests::journal_size_is_bounded_and_end_is_always_written` (borne
  d'environ 3 lignes, 40 dépôts). `tests/cli.rs::simulate_journal_respects_size_limit`
  (30 s simulées, borne de 1 Mo). Avant correction, le premier ne compilait pas et l'option
  était inconnue (code 2). Après, les deux réussissent.
- **Mesure** (simulation, sans écran) : `simulate sample_4MiB.bin --seconds 30 --hz 120
  --txlog-max-mb 1` donne 2 756 lignes (2 754 `present`), 1 002 871 o dont 999 882 o hors
  ligne `end`, 846 lignes non écrites, et `journal_truncated = 846` dans le bilan.
- **Limite restante** : un disque plein **avant** la borne peut laisser une dernière ligne
  tronquée (§7).

### 9.6 `source_emise` compte les réémissions

- **Constat.** C'est le comportement voulu, mais il n'était pas documenté. Il est confirmé
  sur 6 000 présentations simulées (fichier de 790 000 o, 120 Hz, quatre voies, binaire
  `--release`) :

  | Ordonnancement | Σ `symbols_source` (émissions) | `symbols_source_distinct` | Sources émises (o/s) | Sources distinctes (o/s) |
  |---|---:|---:|---:|---:|
  | `p0` | 6 581 | 4 100 (= C × K) | 33 706,1 | 20 995,5 |
  | `joint:64` | 5 716 | 4 100 (= C × K) | 29 277,8 | 20 995,5 |

  Ces chiffres sont identiques à ceux du programme indépendant du relecteur
  (6 581 et 5 716 émissions pour au plus 4 100 identifiants).
- **Correction.** Le texte (§3, interface, bilan texte) précise que ces champs comptent des
  émissions, réémissions comprises. Ajout dans vq-sched de
  `BroadcastCounters::symbols_source_distinct` : une table de C × K bits allouée à la création
  du diffuseur (2 Mio pour 4 Gio), marquée au fragment 7 dans le thread de pré-calcul,
  seulement si le lot entier est construit. Dans l'objet `emission`, ajout de
  `symbols_source_distinct` et de `source_distincte_emise_octet_s`.
- **Tests.** `crates/sched/tests/emission_distinct.rs` (nouveau, 2 tests) compare, image par
  image, le compteur à l'ensemble des couples (bloc, ESI < K) relus sur une seconde session
  (`p0` et `joint:64` sur 4 voies, `p0` sur B seule). Avec `p0` sur 6 000 présentations :
  distincts = C × K et émissions > distincts. Avant correction, le test ne compilait pas
  (erreur E0609 : le champ `symbols_source_distinct` n'existait pas).
  `emission::tests::recorder_…` vérifie le débit distinct.
- **Reste à faire hors périmètre** : `TRACE_FUNNEL.md` §6.2 doit dire que `symbols_source`,
  `fragments_source` et `source_emise_octet_s` comptent des émissions, et y ajouter les champs
  distincts. Ce document appartient au lot contrat.

### 9.7 Écarts au contrat (`states_prolonged`, `presentation`)

- **`states_prolonged`, corrigé.** Il suit maintenant le contrat : `prolonged` du
  diffuseur, comme l'émetteur simulé de la CLI. Les prolongations faute d'image prête passent
  dans le champ ajouté `states_prolonged_underflow`, par voie et dans `totals`. Test :
  `emission::tests::recorder_counts_presented_states_with_simulated_clock` attend
  `states_prolonged = 0` et `states_prolonged_underflow = 24` par voie. Avant correction :
  échec, `left: 24 right: 0` sur la voie B. Après : réussi. Mesure (`p0` avec injections) :
  `states_prolonged` vaut `[0, 0, 0, 0]` et `states_prolonged_underflow` vaut
  `[12, 12, 12, 12]`.
- **`presentation`, inchangé.** Le contrat dit « compteur n ». `vorqalux-tx` y écrit le rang
  de la présentation réelle, unique et croissant, comme le demande la tâche (« numéro de
  présentation »). Le compteur `n` est écrit dans `logical`. Les deux valeurs ne diffèrent
  qu'après une prolongation ou une pause, où `n` n'avance pas. Adopter `n` aurait donné le
  même numéro à plusieurs lignes. **Décision à prendre par le lot contrat** : définir dans
  §6.2 `presentation` comme le rang réel et `logical` comme `n`, ce que la relecture propose.
  L'analyse actuelle n'utilise pas la valeur de `presentation` : elle compte les lignes.
