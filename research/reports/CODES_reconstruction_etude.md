# Familles de reconstruction : étude comparée, critères fixés avant essai et frontière de l'abstraction du moteur

Date : 2026-12-06. Lot ETU-1, piste RECHERCHE. Ligne de backlog `REC-CODES-01` (reprend `VQ-018`,
`VQ-033` et `VQ-034`) ; préparation de `IND-I1-26` (abstraction du moteur) et de `IND-I1-27`
(identifiant explicite de famille). Sources citées « arbitrage § n » et « complément du
2026-12-06 » : `docs/DIRECTIVE_2026-12-06_arbitrage_profil_universel.md`. Notes de lecture, une par
source : `research/reports/data/codes_reconstruction/notes/` (index : `README.md`). Calculs :
`research/reports/data/codes_reconstruction/calcul_familles.py` et sa sortie archivée
`calcul_familles.txt`.

**Portée.** Une étude et un plan. **Aucun code, aucun format, aucun registre, aucun identifiant n'est
modifié ni attribué ; aucun banc n'est lancé ni inventé.** Les seuls nombres neufs sont des CALCUL
(§ 6), reproduits deux fois à l'identique octet pour octet. Tout essai est **NOT RUN**.

**Propriété intellectuelle.** Elle est traitée par `research/reports/PI_codes_de_reconstruction.md` (lot
ARB-1, rapport documentaire), auquel chaque famille renvoie. Cette étude n'en refait rien et ne
conclut rien de juridique ; une licence de logiciel citée ici est une licence déclarée par la page
lue et ne dit rien des brevets (arbitrage § 6 : « Ne conclus pas qu'une bibliothèque open source
implique automatiquement une liberté d'exploitation des brevets correspondants. »).

**Étiquettes** : **MESURE**, **REJEU**, **SIMULATION**, **CALCUL**, **TEST**, **HYPOTHÈSE**,
**NOT RUN** ; **NON VÉRIFIÉ** pour ce qu'une source n'a pas permis d'établir. **Statuts** (ADR 0015
§ U8) : **EXIGENCE FERME**, **OBJECTIF EXPÉRIMENTAL**, **DÉCISION APRÈS MESURES**. Ce que cette étude
propose pour rendre l'arbitrage applicable est écrit « précisé par délégation, révisable par le
propriétaire » et n'est jamais présenté comme ses mots.

## 0. Lecture rapide

1. **Aujourd'hui** (vérifié dans le code, § 2) : chaque chunk de 256 Kio, avec sa preuve Merkle,
   forme un record codé comme un objet RaptorQ indépendant (T = 256, K = 1 024 à 1 028, ESI sur
   24 bits) par la crate `raptorq` 2.0.2, seule implémentation, derrière l'adaptateur `vq-fountain`.
   Le récepteur tente un décodage dès K symboles distincts, garde ses symboles sur disque et ne
   croit que la preuve Merkle. La réparation entre chunks (R2-Stripe, format E3) existe en format de
   laboratoire seulement : aucune émission, aucun solveur.
2. **Ce que disent les mesures existantes** (§ 2.8) : décoder un chunk coûte environ 2 ms sur le PC
   et 1,9 à 2,8 ms sur le Galaxy S24+ (MESURE, micro-bancs) ; 0,80 % d'échecs à exactement K
   symboles et aucun à K + 1 ni K + 2 sur 2 000 essais (MESURE logicielle) ; la queue de fin de
   transfert observée vient de l'ordre du carrousel, pas du code (MESURE puis SIMULATION calibrée).
   Le code de reconstruction n'est aujourd'hui ni le goulot de calcul ni la cause de la queue ; il
   n'a jamais été comparé à une autre famille (NOT RUN).
3. **Familles** (§ 3) : rangées en quatre groupes selon ce qu'elles codent : (a) famille
   principale par chunk sans rendement fixe (RaptorQ, Raptor, LT, codes en ligne, RLNC dense ou
   creux) ; (b) famille principale par chunk de longueur bornée (Reed-Solomon sur GF(2^16), LDPC de
   RFC 5170) ; (c) famille complémentaire entre chunks (R2-Stripe, codes à réparation locale, codes
   produits, fenêtre glissante) ; (d) code unique sur tout le fichier, écarté par le calcul pour les
   gros fichiers (§ 6.5) et gardé comme borne théorique.
4. **Deux exigences structurelles** découlent des textes et départagent déjà les familles sur le
   papier (§ 3.0) : tout ensemble suffisant de symboles distincts doit reconstruire, quel que soit le
   récepteur (arbitrage § 1 et § 4 ; ADR 0013, D2) ; l'espace des identifiants de symbole doit
   suffire aux couches, voies, écrans, tours et récepteurs en retard. Un code de longueur bornée à
   65 535 symboles par chunk épuise ses identifiants frais en 57 tours FF1 sans rattrapage (28 avec
   rattrapage) ou 62 époques P0, contre 14 768 (7 384) tours et 16 319 époques pour RaptorQ
   (CALCUL selon la règle de `crates/sched/src/fast.rs`, § 6.8) ; l'effet sur un récepteur très
   lent reste à simuler (HYPOTHÈSE, § 6.8).
5. **Critères** (§ 4) : les six grandeurs de l'arbitrage § 6 rendues mesurables, plus quatre
   contraintes dérivées, avec corpus (512 Kio à 100 Gio), modèles de pertes, budgets identiques,
   matériel et répétitions, **écrits avant tout essai**.
6. **Frontière de l'abstraction** (§ 5) : esquisse d'interface confrontée au code ; 38 points où
   RaptorQ ou ses grandeurs sont câblés hors de `crates/fountain`, rangés par nature, et un ordre de
   migration en six pas ; règle « aucune copie ni allocation de plus par symbole », avec le relevé
   des copies qui existent déjà.
7. **Plan** (§ 7, NOT RUN) : RaptorQ comme référence, puis RLNC dense sur GF(2^8) (référence de
   surcoût), RLNC creux, R2-Stripe, Reed-Solomon sur GF(2^16) par chunk, LT ; critère d'abandon
   justifié écrit d'avance (complément du 2026-12-06), où être dominée par RaptorQ seul n'est
   jamais un motif d'abandon et où au moins une famille principale de remplacement reste à l'étude
   tant que le choix normatif n'est pas fait (arbitrage § 6 : RaptorQ ne doit pas « devenir une
   dépendance architecturale irréversible »).
8. **Aucune recommandation normative.** Le choix du code obligatoire du profil public reste une
   DÉCISION APRÈS MESURES qui « devra tenir compte des performances, de l'interopérabilité et de la
   situation juridique » (arbitrage § 6).

## 1. Ce que demandent les textes, et le statut de cette étude

- Arbitrage § 6 : « Conserve RaptorQ pour le développement et les benchmarks actuels. » ; « il ne
  doit pas devenir une dépendance architecturale irréversible. » ; « Crée une abstraction propre du
  moteur de codage et de reconstruction permettant de substituer plusieurs familles
  algorithmiques. » ; « Étudie notamment : RaptorQ. Codes LT. Sparse RLNC. Codes à réparation
  locale. Codes produits. Notre architecture de réparation inter-chunks. D'autres alternatives
  documentées. » ; « Compare les alternatives en débit utile, taux de redondance, complexité,
  mémoire, accès disque et comportement de fin de transfert. »
- Arbitrage § 4 : « Fixe les critères d'évaluation avant les essais. » (écrit pour le partage
  entre voies ; le préambule valide « la définition préalable des critères expérimentaux » en
  général).
- Arbitrage § 9 : « Conserve la traçabilité des hypothèses et des résultats négatifs. »
- Complément du 2026-12-06 : « Les travaux demandés doivent être évalués sérieusement, mais une piste
  démontrée inefficace peut être abandonnée avec justification. »

| Élément | Statut | Origine |
|---|---|---|
| Conduire la comparaison des familles | EXIGENCE FERME de travail | arbitrage § 6 ; ADR 0015 § U8.2, OU-6 |
| Résultats de la comparaison | OBJECTIF EXPÉRIMENTAL | ADR 0015 § U8.2, OU-6 |
| Choix normatif du code obligatoire | DÉCISION APRÈS MESURES | arbitrage § 6 ; ADR 0017 § 3.4 ; condition CU-13 de l'ADR 0015 |
| Abstraction du moteur dans le code | EXIGENCE FERME ; travail à venir (`IND-I1-26`) | arbitrage § 6 ; ADR 0017 § 3.3 |
| Identification explicite des familles dans les futurs formats | EXIGENCE FERME (`IND-I1-27`) | arbitrage § 6 ; ADR 0017 § 3.2 ; ADR 0016 § 2.6 |
| Abandon d'une famille | permis après évaluation sérieuse, inefficacité démontrée, justification écrite, résultat négatif conservé | complément du 2026-12-06 ; règle d'application au § 7.3, précisée par délégation, révisable par le propriétaire |
| Critères, corpus, budgets et plan de ce rapport | précisés par délégation, révisables par le propriétaire ; gelés au commit de ce rapport, toute modification avant essai par révision datée | ce rapport |

## 2. Ce que fait le projet aujourd'hui (vérifié dans le code)

Relevé dans l'arbre de travail du 2026-12-06, commit `e06bde3` ; aucun des fichiers de code cités
n'est modifié dans l'arbre de travail (seuls `crates/fast/labreplay/**` le sont parmi les crates, et
ils ne sont pas cités). Rien n'a été compilé ni exécuté.

### 2.1 L'adaptateur `vq-fountain` et ses paramètres

| Fait | Où |
|---|---|
| Un record de bloc (F = 262 144 + 32·d octets) est un objet RaptorQ indépendant ; paramètres « fixés et non négociés » : T = 256, Z = 1, N = 1, Al = 4, SBN = 0, ESI sur 24 bits ; « aucun RaptorQ maison » | `crates/fountain/src/lib.rs` l. 3-6 |
| Un décodage réussi signifie « système linéaire résolu », jamais vérifié ici ; seule la preuve Merkle authentifie | `crates/fountain/src/lib.rs` l. 17-18 |
| Crate `raptorq` épinglée `=2.0.2`, Apache-2.0 ; l'adaptateur dépend de détails des sources 2.0.2 (mapping ESI vers ISI, assertions de `PayloadId::new`, `with_encoding_plan`) | `crates/fountain/Cargo.toml` l. 10-13 |
| Types de `raptorq` réexportés dans l'API publique : `ObjectTransmissionInformation`, `PayloadId` | `crates/fountain/src/lib.rs` l. 36 |
| Constantes : `SYMBOL_SIZE` = 256, `SYMBOL_ALIGNMENT` = 4, `SOURCE_BLOCK_NUMBER` = 0, `ESI_LIMIT` = 2^24, `MAX_SOURCE_SYMBOLS` = 56 403 (K'max), `MAX_RECORD_LEN` | `crates/fountain/src/lib.rs` l. 39-57 |
| K (symboles sources, ESI 0 à K − 1) distinct de K' (taille étendue interne, jamais transmise) ; OTI construit explicitement et contrôlé avec les fonctions de `raptorq` | `crates/fountain/src/params.rs` l. 7-11, l. 56-98 |
| Records du protocole : K = 1 024 (d = 0) à 1 028 (d = 32) ; K' = 1 032 | `crates/fountain/src/params.rs`, test `protocol_records` ; `crates/wire/src/manifest.rs` l. 205-222 |
| Plan d'encodage (inversion de la matrice de contraintes) calculé une fois par K, partagé ; cache de 8 plans ; « un plan pour K≈1026 pèse de l'ordre du mégaoctet » | `crates/fountain/src/plan.rs` l. 1-7, l. 16-19, l. 68-90 |
| Encodeur : record bourré gardé en mémoire (`padded`), symbole source par tranche, réparation par `repair_packets(r, 1)` pour tout ESI < 2^24 sans régénérer de plage | `crates/fountain/src/encoder.rs` l. 14-20, l. 104-133 |
| Décodeur : symboles gardés par ESI croissant dans une `BTreeMap`, ajout idempotent, quarantaine par retrait, plafond par défaut K + max(K, 64) ; un `SourceBlockDecoder` neuf est construit à chaque tentative ; chaque symbole est recopié (`sym.to_vec()`) à chaque tentative | `crates/fountain/src/decoder.rs` l. 60-108, l. 122-158, l. 222-246 (copie : l. 230) |
| Bourrage F à K·T vérifié nul après décodage ; non nul : état `Inconsistent` (symbole corrompu passé au travers du CRC) | `crates/fountain/src/decoder.rs` l. 238-243 |
| Conformité vérifiable hors ligne seulement : « ne livre aucun vecteur de référence public (ni interop avec une autre implémentation) » | `crates/fountain/tests/conformance.rs` l. 3-7 |

### 2.2 Les appelants : émission

| Fait | Où |
|---|---|
| Dépendent de `vq-fountain` : `vq-sched`, `vq-rx`, la CLI de recherche et l'exemple hors workspace `fragments_study` | `crates/sched/Cargo.toml` l. 15 ; `crates/rx/Cargo.toml` l. 16 ; `apps/cli/Cargo.toml` l. 26 ; `crates/sim/examples/fragments_study/Cargo.toml` l. 25-26 |
| Plan calculé dès la préparation de la session « pour ne pas le payer pendant la première présentation » | `crates/sched/src/session.rs` l. 379-382 |
| Cache LRU borné d'encodeurs par bloc (au plus 128 = 4 voies × 32) ; mémoire estimée « environ 0,8 Mo pour K = 1025 (estimation, non mesurée) » par encodeur | `crates/sched/src/session.rs` l. 18-29, l. 175-215 |
| Production d'un symbole (P0) et d'un groupe de symboles consécutifs (FF1), record relu et revérifié à la construction de l'encodeur | `crates/sched/src/session.rs` l. 539-560, l. 569-625 |
| Quota FF1 par chunk et par tour : `⌈(K + 2)(1 + ε)⌉` | `crates/sched/src/fast.rs` l. 424-428 |
| Carrousel P0 : K sources puis R = ⌈K/4⌉ réparations par visite, ESI de réparation `K + (4e + voie)·R + j` | `DOSSIER.md` § 7.1 |

### 2.3 Les appelants : réception

| Fait | Où |
|---|---|
| Un bloc devient candidat au décodage dès que le nombre de symboles utilisables atteint K ; en cas d'échec de rang, nouvel essai au symbole suivant (`retry_at`) | `crates/rx/src/session.rs` l. 1121-1137, l. 1471-1533 |
| Stratégie bornée (`max_decode_attempts` = 12 par défaut) : ensemble complet, concaténation directe si les K sources sont là (code systématique, bourrage RaptorQ nul), puis exclusion de groupes contigus, puis sous-ensembles pseudo-aléatoires de K + 2 (`MARGIN` = 2) | `crates/rx/src/decode.rs` l. 8-16, l. 26-27, l. 94-139, l. 177-245 ; `crates/rx/src/limits.rs` l. 47-48, l. 80 |
| Le travail de décodage reçoit une copie des symboles (« symboles copiés, aucun état partagé ») ; par défaut, décodage synchrone dans `poll()` (`worker_threads` = 0) ; un ou deux fils dédiés sur réglage (2 dans l'application Android), files bornées | `crates/rx/src/decode.rs` l. 4-6, l. 29-43, l. 262-371 ; `crates/rx/src/limits.rs` l. 31-32, l. 72 ; `apps/android/.../core/NativeSupport.kt` l. 59 |
| Une panique de la bibliothèque de décodage devient une quarantaine | `crates/rx/src/decode.rs` l. 157-175 |
| Au plus K + 1 100 symboles distincts gardés par bloc | `crates/rx/src/limits.rs` l. 41-42, l. 77 ; `crates/rx/src/session.rs` l. 346, l. 947-950 |
| Fragments V1 persistés pour les seuls symboles sources (ESI < K) : « Les réparations (ESI ≥ K) ne sont pas persistées : leur ESI change à chaque visite » | `crates/rx/src/limits.rs` l. 56-60 ; `crates/rx/src/session.rs` l. 1258-1266 |
| API publique d'ingestion typée sur un symbole de 256 octets et un ESI ≤ 0xFFFFFF | `crates/rx/src/receiver.rs` l. 329-347 |

**Surcoût de réception attendu.** RFC 6330 § 5.8 borne l'échec à 1 sur 100 avec K' symboles, 1 sur
10 000 avec K' + 1 et 1 sur 1 000 000 avec K' + 2 (note c01). Le projet ne transmet que K symboles,
les K' − K bourrages étant connus des deux côtés (`crates/fountain/src/params.rs` l. 9-11) ; lire
« K symboles reçus » comme le cas « K' symboles » de la RFC est une HYPOTHÈSE de lecture (note c01),
compatible avec la mesure du dépôt (§ 2.8). Le récepteur ne demande donc rien de plus que K pour
essayer ; `MARGIN` = 2 ne sert qu'à la récupération après un échec Merkle (`decode.rs` l. 229-243),
et le quota FF1 de l'émetteur compte K + 2 par prudence (`fast.rs` l. 424).

### 2.4 Chemins disque et mémoire du récepteur

| Élément | Fait | Où |
|---|---|---|
| Répertoire de session | `manifest.bin`, `file.part` (S octets, creux si possible, jamais en RAM), `commits.log`, `symbols/`, `final/` | `crates/rx/src/session.rs` l. 1-10 |
| Magasin de symboles | segments en ajout seul par groupe de blocs (`group_blocks` = 8 par défaut) ; enregistrement fixe de 268 octets (bloc, masque, ESI 24 bits, symbole de 256 octets « symbole RaptorQ », CRC32C) ; aucun index par symbole | `crates/rx/src/store.rs` l. 1-58, l. 75 ; `crates/rx/src/limits.rs` l. 38, l. 75 |
| Chaque symbole accepté est écrit | `store.append` après contrôle du plafond | `crates/rx/src/session.rs` l. 947-963 |
| Relecture | un bloc n'est relu que quand il devient décodable ou que son état de déduplication a été évincé, « en balayant séquentiellement le seul segment de son groupe » | `crates/rx/src/store.rs` l. 5-9 ; `crates/rx/src/session.rs` l. 1088-1100, l. 1476-1486 |
| RAM | 12 octets d'état par chunk (proportionnel à C) ; déduplication de `tracked_blocks` = 256 blocs, 12 octets par symbole suivi ; symboles de `active_decoders` = 6 blocs (« décodeurs actifs ») ; rien d'autre proportionnel aux symboles reçus | `crates/rx/src/session.rs` l. 12-15 ; `crates/rx/src/limits.rs` l. 22-30, l. 70-71 |
| Plafond des données temporaires | 1,5·S + 64 Mio par défaut | `crates/rx/src/limits.rs` l. 43-44, l. 119-125 |
| Chunk prouvé | écrit à sa place dans `file.part`, puis entrée `Verified` (avec la preuve) dans `commits.log` | `crates/rx/src/session.rs` l. 1695-1719 |
| Compaction | enregistrements morts des blocs vérifiés ; segment supprimé ou réécrit (renommage atomique) | `crates/rx/src/store.rs` l. 55-58 ; `crates/rx/src/session.rs` l. 51-54 |

### 2.5 Comportement de fin de transfert

- Récepteur : quand tous les chunks sont vérifiés, `finalize` fait un fsync de `file.part`, hache
  les S octets en flux (tampon de 1 Mio), compare au SHA-256 du manifeste, puis publie
  (`crates/rx/src/session.rs` l. 56, l. 1734-1790 ; `crates/rx/src/receiver.rs` l. 763-768). Le
  récepteur n'émet jamais rien, même à 100 % (`DOSSIER.md` § 7.2).
- Émetteur : sans retour, la fin d'un récepteur n'est pas connue. `DOSSIER.md` § 7.2 : « Un carrousel
  naïf est pénalisé par les derniers blocs : après une absence, attendre une revisite peut prendre
  autant qu'un cycle complet. Aucune solution sans feedback ne garantit qu'un symbole est utile à
  tous les récepteurs ni une durée de fin bornée sous pertes arbitraires. »
- FF1 : voie de rattrapage ρ (part des cases servant des réparations fraîches aux chunks déjà passés,
  à revisite décroissante), fixée à 0 par défaut (ADR 0012, D5 ; `research/reports/FF1_L4_transport.md`
  § 9).

### 2.6 Réparation entre chunks : textes et code

- Proposition R2-Stripe (`RECHERCHE_V2.md` § 4.2) : code extérieur « distinct de RaptorQ » ; une
  variable est un symbole **systématique** de 256 octets d'un record ; un paquet porte le XOR de
  symboles de même position j dans des blocs distincts ; trois classes de fenêtres (32, 256, ensemble
  global) ; degrés {2, 4, 8, 16, 32, 64, 128} ; « une inconnue isolée devient un symbole systématique
  candidat pour RaptorQ local » ; tirage déterministe par SHA-256 (`VQ-R2-STRIPE-v1`), sans graine
  propre à l'émetteur.
- Format E3 (`RECHERCHE_V2.md` § 4.3) et moteur borné (§ 4.4 : 64 Mio de RAM, peeling et
  élimination creuse bornée, désactivation locale si le coût détruit le débit). Critère écrit d'avance
  (§ 4.5) : « p95 tail réduit d'au moins 30 % sur corpus défini, sans baisse >10 % du débit médian
  global ni violation budget » ; « Si le modèle idéal ne se traduit pas en gain, conserver le
  carrousel simple et documenter pourquoi. »
- Code : format et dérivation des équations dans `crates/wire/src/e3.rs` (l. 1-9 : « E3 n'est pas
  émis ») ; vecteurs `docs/spec/fixtures/research_v2.json` et `research_vectors.py` ; aucun solveur dans
  `crates/rx`, aucune émission dans `crates/sched` (ADR 0017 § 3.1, recherche refaite : aucune
  occurrence de `e3` dans ces deux crates).
- État : « REPORTÉ : T variable ; réparation inter-chunks ; redondance incrémentale » (ADR 0012, D5) ;
  `research/MATRIX.md` : Q15 (R2, 100 graines, queue) NOT RUN, Q24 (code produit) PARTIEL (oracle XOR
  Python), Q26 (queue sans retour, R8) NOT RUN.
- Classement : famille **complémentaire** au sens de l'ADR 0017 § 3.2, point 4 (jamais
  indispensable, extension ignorable `0x0031` proposée par l'ADR 0016 § 7) ; elle dépend d'une
  famille principale **systématique**.
- Parentés notées par le dépôt : LRC (`RECHERCHE_V3.md` § 6 : « familles de réparation inspirées des
  LRC » ; variante « LRC avec récupération locale faible degré et complément global ») ; codes
  produits (`RECHERCHE_V3.md` § 4.1, oracle `v3_vectors.py`).

### 2.7 Codes par blocs des profils : hors comparaison

Les codes qui corrigent une trame optique relèvent du domaine DN-4 (profil physique), pas de DN-3
(ADR 0017 § 3.1, classement précisé par délégation, révisable par le propriétaire) : Reed-Solomon
RS(96, 60) des paquets V1 (`crates/wire/src/rs.rs`), RS(192, 144) de BulkV2 (`DOSSIER.md` § 4.5),
RS(32, 24) du bandeau FF1 (`crates/fast/src/ff1/banner.rs` l. 1), codes LDPC de FF1 (codes 0 à 3 et
4 à 6, `crates/softfec/src/code.rs`). **Ils ne sont pas l'objet de cette comparaison.** Deux
liens les touchent pourtant : les codes LDPC de FF1 sont dimensionnés sur des symboles de 256 octets
(« `k = 96 + 2 048·m` », `crates/softfec/src/code.rs` l. 44-49), et un bloc LDPC perdu efface d'un
coup m symboles consécutifs d'un même chunk (`crates/fast/src/ff1/packet.rs` l. 1-15). Le premier
est un couplage relevé par l'ADR 0017 § 2.2 ; le second fixe la forme des pertes que voit la famille
de reconstruction (§ 4.4, rafales).

De même, les options « XOR 9/8 », « RS(10,8) » et « produit 8×8 » de `research/reports/M4_etude_fragments.md`
§ 3 protègent les fragments d'un paquet P0 : ce sont des codes de transport ou de trame, pas des
familles de reconstruction au sens de DN-3. Leurs résultats (SIMULATION) sont rappelés au § 2.8 parce
qu'ils sont des résultats négatifs utiles, non comme une comparaison de familles.

### 2.8 Mesures, simulations et tests existants

| Grandeur | Valeur | Étiquette | Source |
|---|---|---|---|
| Décodage d'un chunk (K = 1 025 à 1 027), exactement K symboles, 10 à 40 % de sources remplacées | médianes 2,08 à 2,18 ms (≈ 115 à 120 Mio/s) | MESURE, PC peu chargé | `research/reports/M4_etude_fragments.md` § 5.1 ; `research/tools/study/out/raptorq_bench_2.txt` |
| Même grandeur, machine chargée | 6,3 à 7,9 ms | MESURE | `research/tools/study/out/raptorq_bench_machine_chargee.txt` |
| Plan d'encodage ; encodeur de chunk ; génération de réparations | 1,8 ms ; 0,63 ms ; 3,1 M symboles/s | MESURE, PC | M4 § 5.1 |
| Galaxy S24+ : décodage d'un chunk avec 10 % de réparations ; plan ; 2 048 réparations | 2,75 et 1,94 ms (91 et 129 Mio/s) ; 4,41 et 2,38 ms ; 1,90 et 1,46 ms (deux exécutions) | MESURE, téléphone | `research/reports/M3_ffi_arm.md` § 5.1 |
| Échecs de décodage à K, K + 1, K + 2 symboles distincts aléatoires (25 % de sources perdues), 2 000 essais | T = 256, K = 1 025 : 16 (0,80 %), 0, 0 ; T = 32, K = 8 196 : 9 (0,45 %), 0, 0 | MESURE logicielle | M4 § 5.2 ; `research/tools/study/out/raptorq_overhead.txt` |
| Mémoire d'un processus qui ne fait que décoder (K = 1 025) | pic 6,96 à 7,00 Mo ; surcoût du décodage ≈ 1,7 Mo | MESURE, PC | M4 § 5.1 ; `research/tools/study/out/raptorq_mem_decode_seul.txt` |
| RSS du récepteur Android pendant l'essai 2 | 190,9 à 255,1 Mio pour une cible de 256 Mio : « Marge quasi nulle » | MESURE | M4 § 5.4 |
| 100 Gio de bout en bout, 10 % de pertes indépendantes par paquet, voie B seule | 409 600 décodages réussis, 1 623 échecs FEC, 0 échec Merkle ; 3,00 cycles de B ; pic RSS 60,9 Mio (émetteur et récepteur dans le même processus) | SIMULATION logique | `research/reports/T09_logical_100GiB.md` |
| Concordance du récepteur réel et du modèle de comptage à K + 2 | « RaptorQ décode le plus souvent à K ou K + 1 » ; à la limite de couverture, `vq-rx` est plus favorable que le modèle | TEST ; SIMULATION | `apps/cli/src/fastlogical.rs` l. 1899-1901 ; `research/reports/FF1_L4_transport.md` § 9 |
| Queue de l'essai physique 2 (P0, 4 Mio) | 103 s pour les derniers 6,25 % (28 % du temps total) ; 70 s sans symbole nouveau | MESURE | M4 § 4 |
| Cause de cette queue | attente de la revisite du bloc par le carrousel ; l'ordre entrelacé la supprime (0 à 1 s) et divise le total par ≈ 2,1 | SIMULATION calibrée sur une seule réalisation | M4 § 4 |
| Codes par fragment (XOR 9/8, RS(10,8), produit 8×8) | allongent le temps total (453 à 468 s, 401 à 430 s, 408 à 438 s contre 341 à 354 s) ; effet sur la queue non conclusif | SIMULATION (résultat négatif) | M4 § 4 |
| Queue FF1 95 % → fin quand ε couvre les pertes ; quand il ne les couvre pas | 3 à 8,5 états ; 838 états médians (≈ 56 s) sans rattrapage, pire cas ramené de 2 395 à 1 417 états avec ρ = 5 % | SIMULATION (modèle de comptage, recoupé par 36 exécutions `vq-rx`) | `research/reports/FF1_L4_transport.md` § 9 |
| Taux d'échec imprimés par le test statistique | bornes larges seulement (« Garde-fou grossier ») | TEST | `crates/fountain/tests/statistics.rs` l. 92-140 |
| Réparation entre chunks, code produit en Rust, queue sans retour | non implémentés | NOT RUN | `research/MATRIX.md` Q15, Q24, Q26 |
| Toute autre famille que RaptorQ | aucune mesure, aucune simulation | NOT RUN | recherche dans le dépôt |

Remarque sur T09 : 1 623 / 409 600 = 0,40 % (CALCUL). Ce rapport n'établit pas si le compteur
d'échecs FEC compte des tentatives à exactement K symboles ou à davantage (les symboles arrivent
par paquets entre deux appels à `poll`) : NON VÉRIFIÉ, sans effet sur la conclusion qualitative
(surcoût de réception négligeable).

## 3. Les familles à comparer

### 3.0 Ce que le projet attend d'une famille principale

Exigences tirées des textes (le libellé ci-dessous est précisé par délégation, révisable par le
propriétaire ; chaque ligne cite sa source) :

- **R-1. Reconstruction par tout récepteur.** Un récepteur qui reçoit assez de symboles distincts,
  quels qu'ils soient, reconstruit (arbitrage § 1 : « Aucune partie indispensable du fichier ne doit
  être exclusivement accessible aux récepteurs haut de gamme » ; ADR 0013, D2, points 1 et 2 :
  symboles « distincts du même fichier (identifiants ESI disjoints entre couches) », « La couche la
  plus robuste reconstruit seule »).
- **R-2. Flux identique, sans négociation ni retour** (arbitrage § 4 ; ADR 0017 § 1.1, point 3) :
  aucun paramètre ne s'adapte à un récepteur.
- **R-3. Espace d'identifiants suffisant** pour des symboles frais sur plusieurs voies, couches,
  écrans et tours (`DOSSIER.md` § 7.2 : « Multi-écrans : même manifeste, ESI distincts » ; ADR 0013,
  D2), et accès direct à un symbole par son identifiant (l'ordonnanceur choisit l'ESI,
  `crates/fountain/src/encoder.rs` l. 1 et l. 104).
- **R-4. Mémoire de travail bornée indépendante de la taille du fichier** (`DOSSIER.md` § 8 : « Ne
  pas garder le RaptorQ de milliers de blocs en RAM » ; cible de 256 Mio de RSS sur Android). Un état
  de taille constante par chunk reste admis, comme les 12 octets d'aujourd'hui (4,7 Mio pour
  100 Gio, CALCUL § 6.9) ; ce qui est exclu, c'est une mémoire proportionnelle aux symboles du
  fichier ou aux équations non résolues de tout le fichier.
- **R-5. Définition complète publiable** : la fonction « identifiant de symbole → symbole » est
  normative (ADR 0017 § 3.3) ; une seconde implémentation doit pouvoir l'écrire (CU-10 de l'ADR 0015).
- **R-6. Vérification indépendante de la famille** par Merkle et SHA-256 (ADR 0017 § 3.3).

Une famille **complémentaire** n'a pas besoin de R-1 seule (la famille principale suffit, ADR 0017
§ 3.2, point 4), mais ne doit rien rendre indispensable.

### 3.1 RaptorQ (RFC 6330), famille 1, en service

- Principe : code fontaine systématique ; précode puis code de type LT ; symboles intermédiaires
  calculés par inversion d'une matrice de contraintes (notes c01, c07).
- Propriétés établies : K'max = 56 403 symboles par bloc, ESI sur 24 bits, échec ≤ 1/100, 1/10 000,
  1/1 000 000 à K', K' + 1, K' + 2 (RFC 6330 § 5.1.2, § 3.2, § 5.8 ; note c01) ; sous-blocs prévus
  pour une mémoire de travail limitée (§ 4.3) ; complexité non chiffrée par la RFC.
- Implémentations : `raptorq` 2.0.2 (Rust, Apache-2.0, en service) ; OpenRQ (Java, Apache-2.0,
  « Not being actively developed any more ») (note c11).
- Adéquation : R-1 à R-6 tenues dans le projet (§ 2) ; interopérabilité avec une seconde
  implémentation jamais vérifiée (`IND-I5-05`).
- Situation documentaire : `PI_codes_de_reconstruction.md` § 2, § 3, § 4.
- NON VÉRIFIÉ : comportement sous pertes adverses (motifs choisis contre la matrice) ; coût du
  décodage pour d'autres K (seuls K ≈ 1 026 et 8 196 sont mesurés).

### 3.2 Raptor (RFC 5053)

- Principe : prédécesseur de RaptorQ, sur GF(2) (note c02).
- Propriétés : Kmax = 8 192, ESI sur 16 bits (RFC 5053 § 5.1.2, § 3.1) ; systématique ; aucun
  chiffre d'échec dans la partie lue (NON VÉRIFIÉ).
- Adéquation : un chunk tient (8 192 > 1 027) ; l'ESI sur 16 bits borne les identifiants à 65 536
  par chunk, avec les conséquences du § 6.8 (R-3).
- Implémentations publiques : aucune relevée ce jour (NON VÉRIFIÉ).
- Pratique sur le même canal : les auteurs de RDCode, système écran-caméra, proposent eux-mêmes un
  LDPC à confiance souple suivi d'un code Raptor (`research/reports/ANTERIORITE_multipriorite.md` § 5.3,
  relevé du dépôt, article non relu ici).
- Situation documentaire : même titulaire et même structure d'engagement que RaptorQ
  (`PI_codes_de_reconstruction.md` § 5.2) ; « autre alternative documentée » de priorité basse
  (§ 7.2) : par rapport à RaptorQ, déjà en service, elle n'apporte ni un autre titulaire ni plus
  d'identifiants (16 bits contre 24), et la pratique de RDCode relève de la même lignée que la chaîne
  LDPC puis RaptorQ du projet.

### 3.3 Codes LT

- Principe : chaque symbole est le XOR d'un ensemble de symboles sources dont la taille (degré) suit
  une distribution, la distribution robuste de soliton ; décodage par effeuillage (note c06).
- Propriétés : définition de la distribution relevée (note c06) ; surcoût et complexité **NON
  VÉRIFIÉS** sur une source primaire (article fondateur non lu ; forme K + O(√K·ln²(K/δ)) relevée par
  un moteur de recherche seulement).
- CALCUL (§ 6.4) : pour K = 1 026, la normalisation Z de la distribution vaut 1,02 à 1,65 selon (c, δ)
  et le degré moyen 9,4 à 11,2 ; lire K·Z comme le nombre de symboles nécessaires est une HYPOTHÈSE
  (note c06). À K ≈ 1 000, le surcoût d'un LT pur est l'enjeu (HYPOTHÈSE à simuler, § 7).
- Adéquation : R-1, R-2, R-3 (identifiants libres), R-4 par chunk ; non systématique sous sa forme de
  base, ce qui supprime la concaténation directe et la persistance des fragments sources (§ 5.3).
- Implémentations publiques : aucune bibliothèque de référence relevée (NON VÉRIFIÉ).
- Situation documentaire : `PI_codes_de_reconstruction.md` § 5.1.

### 3.4 Codes en ligne

- Principe : code extérieur produisant des blocs auxiliaires, puis code intérieur produisant un flux
  de blocs de contrôle ; non systématique (note c07, source secondaire).
- Propriétés relevées : paramètres suggérés q = 3, ε = 0,01 ; reconstruction « with high
  probability, from (1+3ε)n check blocks » (page secondaire) ; article non lu (NON VÉRIFIÉ).
- Adéquation : R-1 à R-4 sur le papier ; non systématique (même remarque que LT).
- Implémentations : une bibliothèque Ruby archivée citée, non consultée.
- Priorité basse (§ 7.2) : surcoût (1 + 3ε) ≈ 3 % au réglage suggéré contre ≈ 0 pour RaptorQ à
  K ≈ 1 026 (CALCUL sur les chiffres de la page, à confirmer).

### 3.5 Codage linéaire aléatoire (RLNC), dense et creux

- Principe : chaque symbole est une combinaison linéaire des K symboles sources d'un chunk, à
  coefficients tirés d'une graine sur GF(2) ou GF(2^8) ; décodage par élimination de Gauss ; en
  version creuse, peu de coefficients non nuls (notes c05, c08).
- Propriétés : pour un code **dense** à coefficients uniformes, la probabilité de rang plein se
  calcule exactement (§ 6.3) : sur GF(2^8), 0,996 à K symboles et un surcoût moyen de 0,0039 symbole ;
  sur GF(2), 0,289 à K et 1,61 symbole en moyenne (CALCUL). Coût de décodage d'ordre K² opérations sur
  des lignes de K + T octets : de l'ordre de 10^9 octets touchés par chunk sur GF(2^8) (CALCUL d'ordre
  de grandeur, constante HYPOTHÈSE), à comparer aux ≈ 2 ms mesurés pour RaptorQ. Version **creuse** :
  la parcimonie réduit la complexité mais dégrade la probabilité de décodage, surtout en fin de
  transmission (résumés relevés, note c08) ; aucun chiffre lu (NON VÉRIFIÉ).
- Variante à fenêtre glissante (RFC 8681) : conçue d'abord pour des flux temps réel, utilisable
  aussi sans contrainte de temps réel selon son annexe C.3 (note c05) ; rangée en famille
  complémentaire au § 3.10.
- Adéquation : R-1, R-2, R-3 (identifiant = graine : espace libre pour une définition propre au
  projet ; 16 bits sous RFC 8681, dont le Repair_Key est un champ de 16 bits, note c05), R-5
  (définition simple : un
  générateur pseudo-aléatoire et un corps fini) ; R-4 dépend de K et de la densité ; peut être rendu
  systématique (sources émises telles quelles, combinaisons ensuite).
- Implémentations : Kodo (C++, licence NON VÉRIFIÉE : gratuite pour la recherche, payante pour un
  usage commercial selon des sources secondaires, note c11) ; aucune bibliothèque OSI de RLNC creux
  relevée.
- Situation documentaire : `PI_codes_de_reconstruction.md` § 5.3 (douze déclarations « Unwilling to
  Commit » sur RFC 8681).

### 3.6 Codes à réparation locale (LRC)

- Principe : chaque symbole appartient à un petit groupe de localité r qui le répare seul ; des
  parités globales couvrent le reste ; but d'origine : réduire les lectures de réparation d'un
  stockage réparti (note c09).
- Propriétés : borne d ≤ n − k − ⌈k/r⌉ + 2 (source secondaire, note c09) ; réduction des lectures
  (« reduces the bandwidth and I/Os required for repair reads ») d'après le résumé d'un article de
  conférence.
- Transposition au projet : famille **complémentaire** entre chunks (groupes de r chunks voisins,
  parité locale par position j, parités globales rares), variante de R2-Stripe déjà nommée par le
  dépôt (`RECHERCHE_V3.md` § 6). Le gain attendu porte sur l'accès disque (lectures par symbole
  réparé : r au lieu de d), pas sur le surcoût de réception.
- Usage en famille principale par chunk : non retenu. Un LRC est un code de longueur n et de
  rendement fixés à la construction, comme Reed-Solomon (§ 3.9) : il borne les identifiants de
  réparation d'un chunk (R-3, § 6.8), et sa borne de distance (ci-dessus) est strictement inférieure
  à celle d'un code MDS de mêmes n et k (n − k + 1) dès qu'il y a localité (r < k), donc il ne fait
  pas mieux que Reed-Solomon sur GF(2^16), au surcoût de réception nul, sur ce point ; son gain propre (lectures locales) n'a d'objet que là où l'on relit des symboles
  connus, c'est-à-dire entre chunks (raisonnement de ce rapport, précisé par délégation, révisable
  par le propriétaire).
- Adéquation à la diffusion sans retour et aux arrivées tardives : NON VÉRIFIÉE (aucune source lue).
- Implémentations publiques pour effacements : aucune relevée.
- Situation documentaire : `PI_codes_de_reconstruction.md` § 5.4.

### 3.7 Codes produits

- Principe : symboles rangés en tableau (ou tenseur) ; chaque ligne et chaque colonne est un mot d'un
  code composant ; décodage itératif ligne et colonne (note c10 ; article fondateur non lu).
- Propriétés : rendement produit des rendements (CALCUL § 6.7 : 0,790 pour 8×8 à une parité par axe,
  0,886 pour 16×16) ; des motifs d'effacement ne se résolvent pas (« rectangle 2×2 perdu en 2D »,
  `RECHERCHE_V3.md` § 4.1).
- Deux usages possibles : au niveau de la trame ou des fragments (DN-4, déjà simulé, résultat négatif
  sur le temps total : § 2.8) ; entre chunks (DN-3, famille complémentaire, NOT RUN, `VQ-033`).
- Usage en famille principale par chunk : non retenu. Longueur et rendement sont fixés (produit des
  longueurs des composants, `n_i <= 255` par axe sur GF(256), `RECHERCHE_V3.md` § 4.1), donc mêmes
  limites d'identifiants que Reed-Solomon (R-3) ; le code n'est pas MDS (des motifs comme le
  rectangle 2×2 ne se résolvent pas), donc le surcoût de réception à rendement égal ne peut pas être
  meilleur que celui d'un Reed-Solomon sur GF(2^16) d'un seul mot (raisonnement de ce rapport,
  précisé par délégation, révisable par le propriétaire).
- Adéquation : rendement fixe ; un récepteur en retard doit attendre le retour des parités dans le
  carrousel (HYPOTHÈSE à simuler).
- Implémentations : aucune bibliothèque publique relevée ; oracle XOR du dépôt (`v3_vectors.py`).
- Situation documentaire : `PI_codes_de_reconstruction.md` § 5.5.

### 3.8 Réparation entre chunks du projet (R2-Stripe)

- Principe et état : § 2.6. Famille complémentaire, dépendante d'une famille principale
  systématique.
- Propriété de base (`RECHERCHE_V2.md` § 4.1) : une équation de degré d est immédiatement utile avec
  probabilité ≈ d·p·(1 − p)^(d−1) quand une fraction p des blocs est incomplète ; maximale vers
  d ≈ 1/p ; CALCUL au § 6.6 (par exemple 0,36 à d = 128 pour p = 1 %). Une équation à zéro
  inconnue est redondante et une équation à plusieurs inconnues est différée (même source) : le
  récepteur, qui sait par son journal quels chunks sont vérifiés, ne lit des symboles connus que pour
  une équation à une seule inconnue, soit au plus d − 1 = 127 lectures par équation résolue dès
  réception et ≈ 45 par équation reçue à d = 128 et p = 1 %, plus les lectures différées (à
  simuler) ; 356 lectures par équation utile n'est que la borne haute d'un récepteur naïf (§ 6.6).
- Ce qu'elle vise : la queue de fin de transfert d'un carrousel (§ 2.5) ; ce qu'elle coûte : des
  lectures aléatoires de symboles déjà vérifiés (`RECHERCHE_V3.md` § 6 : « jusqu'à d, pas gratuit »)
  et un solveur.
- À noter : la queue mesurée est aujourd'hui supprimée en simulation par un simple changement
  d'ordre d'émission (§ 2.8). L'apport propre de R2-Stripe doit donc se juger **à ordre d'émission
  égal et optimisé** (§ 4.5), faute de quoi on lui attribuerait un gain d'ordonnancement.
- Implémentation : format et dérivation (`crates/wire/src/e3.rs`) seulement.
- Situation documentaire : `PI_codes_de_reconstruction.md` § 5.6.

### 3.9 Reed-Solomon de grande longueur et Reed-Solomon entrelacé

- Principe : code MDS, toute famille de k symboles parmi n suffit (RFC 5510, note c03) ; sur GF(2^8),
  n ≤ 255 ; sur GF(2^16), n ≤ 65 535 ; encodage et décodage en O(n log n) annoncés par des
  bibliothèques (note c11).
- Usage en famille principale par chunk : sur GF(2^8), un chunk de 1 026 symboles de 256 octets ne
  tient pas (CALCUL § 6.8). Découper chaque symbole en octets répartis entre mots ne sert à rien :
  la longueur d'un mot reste le nombre de symboles. Il faudrait **répartir les symboles** du chunk en
  au moins cinq groupes (⌈1 026/255⌉ = 5, davantage avec les réparations, chaque groupe ayant
  k_i + réparations ≤ 255), chaque groupe formant un mot de code. La propriété « tout ensemble de K
  symboles distincts » est alors perdue au niveau du chunk, par construction : il faut k_i symboles
  de chaque groupe, et une réparation d'un groupe n'aide pas un autre (R-1 tenue seulement si
  l'émetteur équilibre les groupes, ce qu'un récepteur à pertes par rafales ne voit pas). Sur
  GF(2^16), un chunk tient dans un mot, surcoût de réception nul, mais 64 509 identifiants de
  réparation au plus par chunk (§ 6.8).
- Accès direct à un symbole par identifiant : HYPOTHÈSE, non établie par les pages lues (API non
  lue), que les bibliothèques à transformée produisent tous les symboles de réparation d'un coup ;
  un carrousel qui veut l'identifiant e de la visite v devrait alors soit tout calculer et garder en
  cache (mémoire n × T par chunk en vol), soit calculer un seul symbole en O(k) (HYPOTHÈSE de
  coût).
- Implémentations : `reed-solomon-simd` (Rust, « MIT AND BSD-3-Clause »), Leopard-RS (C/C++,
  BSD-3-Clause), `reed-solomon-erasure` (Rust, MIT) (note c11).
- Situation documentaire : `PI_codes_de_reconstruction.md` § 5.7 (RFC 5510 : aucune déclaration).

### 3.10 Autres alternatives documentées

| Famille | Principe | Statut dans l'étude |
|---|---|---|
| LDPC Staircase et Triangle (RFC 5170) | code à rendement fixe sur XOR, décodage par effeuillage ou par élimination, au plus 2^20 symboles par bloc (note c04) | documentaire ; même limite d'identifiants qu'un code de longueur bornée ; priorité basse |
| RLC à fenêtre glissante (RFC 8681) | combinaisons aléatoires des symboles d'une fenêtre d'encodage, densité réglable, pour flux temps réel d'abord, flux sans contrainte de temps réel admis (annexe C.3) ; graine sur 16 bits (note c05) | candidate **complémentaire** entre chunks voisins dans l'ordre d'émission ; rapprochement avec R2-Stripe à étudier (HYPOTHÈSE) |
| Codes LDPC à couplage spatial, décodés par fenêtre glissante | chaîne de sections couplées, rendement fixe ; décodeur par fenêtre qui garde l'essentiel de la propagation de croyance à moindre latence et complexité, sur canal à effacement (résumé d'arXiv 1106.0075, note c13) | **non évalués**. Raison : rendement et longueur fixés à la construction (même limite d'identifiants que Reed-Solomon et RFC 5170, R-3) ; but de latence bornée sans objet pour un fichier ; récepteur en retard qui doit attendre le retour des sections passées (HYPOTHÈSE). Repris seulement si E2 montre un manque qu'ils combleraient |
| Wirehair | fontaine propre, « O(N) », « about N + 0.02 packets » en moyenne, K ≤ 64 000, BSD-3-Clause (note c11) | candidate de famille principale, chiffres des auteurs seulement ; en usage sur le même canal écran-caméra (libcimbar : Reed-Solomon par image puis fontaine Wirehair, `research/reports/ANTERIORITE_multipriorite.md` § 5.3) ; priorité basse (§ 7.2) parce que sa définition publique de la fonction « identifiant → symbole » est NON VÉRIFIÉE (R-5 : sans spécification publique, pas de seconde implémentation possible, donc pas de candidat au code obligatoire) ; remontée en priorité si une spécification publique est trouvée |
| Code unique sur le fichier entier (LT, Raptor ou RLNC sur S) | un seul objet pour tout le fichier | écarté pour les gros fichiers par le calcul du § 6.5 (R-4) ; gardé comme borne théorique du surcoût et de la queue |

### 3.11 Synthèse qualitative (avant essai)

« Établi » renvoie à une source lue ou au code ; « à mesurer » signifie qu'aucune valeur n'existe.
Aucune ligne n'est un résultat.

| Famille | Rôle | Surcoût de réception | Identifiants par chunk | Systématique | Décodage | Ce qui manque |
|---|---|---|---|---|---|---|
| RaptorQ | principale | établi (RFC § 5.8 ; mesuré 0,80 % à K) | 2^24 | oui | mesuré ≈ 2 ms par chunk | interop d'une seconde implémentation |
| Raptor | principale | NON VÉRIFIÉ | 2^16 | oui | non mesuré | tout |
| LT | principale | HYPOTHÈSE (calcul de Z) | libre | non (forme de base) | non mesuré | surcoût réel à K ≈ 1 026 |
| Codes en ligne | principale | page secondaire (1 + 3ε) | libre | non | non mesuré | tout |
| RLNC dense GF(2^8) | principale | CALCUL exact (0,0039 symbole en moyenne) | libre | possible | estimé coûteux (ordre de grandeur) | temps et mémoire réels |
| RLNC creux | principale | NON VÉRIFIÉ | libre | possible | non mesuré | densité, surcoût, temps |
| RS GF(2^16) par chunk | principale | nul (MDS) | 65 535 | oui | non mesuré | accès direct, carrousel au-delà de 57 tours (28 avec rattrapage) |
| R2-Stripe | complémentaire | sans objet | sans objet | requiert une principale systématique | non implémenté | queue, lectures, solveur |
| LRC entre chunks | complémentaire | sans objet | sans objet | idem | non implémenté | tout |
| Code produit entre chunks | complémentaire | sans objet | sans objet | idem | non implémenté | tout |
| RLC fenêtre glissante | complémentaire | NON VÉRIFIÉ | sans objet | oui | non implémenté | arrivée tardive |
| LDPC à couplage spatial | non évalués (§ 3.10) | NON VÉRIFIÉ | fixé par la construction | NON VÉRIFIÉ | non mesuré | tout |

## 4. Critères de comparaison, fixés avant tout essai

Les six grandeurs viennent de l'arbitrage § 6. Leur forme mesurable (grandeur, unité, méthode) est
précisée par délégation, révisable par le propriétaire. Les critères sont **gelés au commit de ce
rapport** ; un changement avant le premier essai passe par une révision datée de ce paragraphe, un
changement après le premier essai rend les résultats déjà obtenus non comparables et doit être
signalé comme tel.

### 4.1 Grandeurs

| Id | Grandeur de l'arbitrage | Grandeur mesurée | Unité | Méthode | Catégorie admise |
|---|---|---|---|---|---|
| CR-1 | Débit utile | (a) **débit utile comparatif en rejeu** : octets uniques reconstruits, vérifiés (Merkle puis SHA-256) et écrits sur disque par seconde de calcul, pour un même flux d'entrée de symboles (mêmes identifiants, mêmes pertes), et rapport octets utiles / octets de symboles reçus ; (b) **débit utile** au sens de l'arbitrage § 3, en réception temps réel | (a) Kio/s (REJEU), sans unité ; (b) Kio/s | (a) rejeu du flux dans le récepteur réel avec chaque famille (même chemin disque) ; (b) phase E6 seulement | (a) REJEU logique sur PC puis sur le téléphone, grandeur de **comparaison entre familles**, jamais publiée comme un débit ; (b) MESURE temps réel d'un finaliste |
| CR-2 | Taux de redondance | (a) surcoût de réception h = symboles distincts reçus au moment de la reconstruction − K, par chunk : moyenne, p95, p99, maximum ; (b) redondance émise ε minimale pour qu'un récepteur à pertes p termine en un passage ; (c) octets de format par symbole (identifiant, paramètres) | symboles ; % de K ; octets | décodeur réel de la famille sur tirages ; modèle de comptage alimenté par la distribution de h | CALCUL quand une formule exacte existe ; SIMULATION ; TEST |
| CR-3 | Complexité | temps de production d'un symbole d'identifiant **quelconque** à l'émetteur ; temps de décodage d'un chunk ; préparation par chunk (plan, encodeur) | µs par symbole ; ms par chunk | micro-banc, entrées fixées, 10 répétitions, médiane et extrêmes | MESURE (PC, téléphone) |
| CR-4 | Mémoire | pic par décodeur actif ; par encodeur en cache ; état gardé par chunk ; RSS du processus de réception complet | octets | lecture du pic (méthode de M4 § 5.1 sur PC ; `rss_bytes` de la trace sur Android) | MESURE |
| CR-5 | Accès disque | octets écrits et lus par octet utile au récepteur ; lectures aléatoires par seconde ; à l'émetteur, octets lus par symbole émis | sans unité ; opérations/s | compteurs du récepteur (`Counters`) et de l'émetteur (`records_read`) ; trace système si disponible | REJEU ; MESURE |
| CR-6 | Comportement de fin de transfert | durée 95 % → 100 % (p50, p95) ; durée jusqu'au SHA-256 ; rapport de complétion r_K = durée de complétion / (C·K / débit de symboles), dénominateur commun à toutes les familles ; r de CU-9 (ADR 0015, dénominateur C·(K + 2) / débit, propre à RaptorQ) gardé pour la seule comparaison avec CU-9 ; part des chunks reconstruits après le premier passage | s ; états ; sans unité | modèle de comptage et récepteur réel, à ordre d'émission identique **et** à ordre optimisé pour chaque famille (§ 4.5) | SIMULATION ; REJEU |

CR-1 et l'arbitrage § 3. Le texte entier : « Ce débit doit correspondre à des octets uniques
reconstruits, vérifiés et écrits sur disque, dans une véritable réception temps réel. » ; « Il ne
doit pas correspondre à un débit théorique, à un rejeu hors ligne ou à une courte rafale. » La
grandeur (a) est donc un rejeu hors ligne : elle sert à classer les familles entre elles à flux
d'entrée identique, elle n'est **pas** un débit utile au sens de l'arbitrage, et ses valeurs ne se
publient jamais comme un débit. Seule la MESURE temps réel de la phase E6 (§ 7.1) donne un débit
utile au sens de l'arbitrage § 3.

Contraintes dérivées (précisées par délégation, révisables par le propriétaire) :

| Id | Contrainte | Grandeur | Source |
|---|---|---|---|
| CR-7 | Espace d'identifiants et accès direct | tours ou époques avant réemploi d'un identifiant ; coût d'un symbole d'identifiant arbitraire | R-3 (§ 3.0) |
| CR-8 | Universalité | un récepteur limité à la couche la plus robuste reconstruit le même fichier, au même SHA-256 ; temps de complétion de ce récepteur | arbitrage § 1 ; ADR 0013, D2 |
| CR-9 | Spécifiabilité et interopérabilité | définition publique complète ; nombre d'implémentations indépendantes ; vecteurs | ADR 0017 § 3.3 ; CU-10 de l'ADR 0015 |
| CR-10 | Situation juridique | non mesurée ici | `PI_codes_de_reconstruction.md` ; arbitrage § 6 |

### 4.2 Corpus

| Taille | Rôle | C | K |
|---|---|---:|---:|
| 512 Kio | petit fichier, peu de chunks (séance G : `gC_512k.bin`) | 2 | 1 025 |
| 1 Mio | essai physique 1 | 4 | 1 025 |
| 4 Mio | essai physique 2 | 16 | 1 025 |
| 12 Mio | séance G (`gA_12m.bin`) | 48 | 1 025 |
| 100 Mio | transport FF1 (L4) | 400 | 1 026 |
| 1 Gio | critère CU-9 (plusieurs fenêtres) | 4 096 | 1 026 |
| 10 Gio | gros fichier | 40 960 | 1 026 |
| 100 Gio | très gros fichier (T09 ; limite produit `max_file_size`, `crates/rx/src/limits.rs` l. 66) | 409 600 | 1 027 |

Contenu : flux pseudo-aléatoire à graine déclarée (comme T09), plus un fichier de taille non
multiple de 256 Kio (4 Mio + 3 octets) pour le dernier chunk et le bourrage. C et K : CALCUL
(`calcul_familles.txt` § 1).

### 4.3 Budgets identiques

- Même nombre d'octets émis par seconde et même taille de symbole (T = 256) pour toutes les
  familles principales ; une famille qui exige un autre T est comparée à octets égaux, et l'effet de
  T est isolé (M4 § 5 a déjà mesuré T = 32 pour RaptorQ).
- Même nombre total d'octets émis pour les comparaisons de queue (`RECHERCHE_V2.md` § 4.5 : « à nombre
  total d'octets émis identique »).
- Familles complémentaires : budgets de 0, 5, 10 et 20 % des octets émis (`RECHERCHE_V3.md` § 6),
  pris sur les réparations de la famille principale, jamais sur les sources.
- Même récepteur (`Limits` par défaut, `crates/rx/src/limits.rs` l. 64-87), même plafond disque,
  sauf la grandeur étudiée ; fils de décodage : 2, réglage déclaré hors défaut (le défaut de
  `Limits` est 0, décodage synchrone, `limits.rs` l. 72 ; l'application Android règle 2,
  `NativeSupport.kt` l. 59), identique pour toutes les familles.
- Mêmes graines et mêmes tirages de pertes pour toutes les familles (pertes appariées).

### 4.4 Modèles de pertes

| Id | Modèle | Paramètres | Pourquoi |
|---|---|---|---|
| L0 | aucune perte | | coût de base, rapport r de CU-9 |
| L1 | pertes indépendantes par symbole | p = 1, 5, 10, 20, 50 % | référence de la littérature |
| L2 | rafales par symbole (chaîne à deux états) | perte moyenne 5 et 20 %, longueur moyenne 8, 64, 512 symboles | perte d'images, de blocs LDPC, de captures |
| L2b | motifs réels rejoués | motifs exportés par le lot L1 (`research/reports/data/ff1_L4/motifs`), états entiers perdus (FF1 : un bloc LDPC efface m symboles consécutifs d'un chunk) | forme réelle des effacements |
| L3 | arrivée tardive | 24 arrivées réparties sur deux tours (méthode de CU-9, ADR 0015) | diffusion sans retour |
| L4 | récepteur à débit très faible | récepteur qui ne lit que la couche la plus robuste, part de 1/10, 1/30, 1/100 et 1/300 des symboles | arbitrage § 1 (10 Kio/s contre 3 Mio/s : rapport 300) ; complément du 2026-12-06 (« écart de performances significatif ») |
| L5 | interruption et reprise | arrêt forcé à 30 % et 70 %, reprise persistante | arbitrage § 3 et § 7 |
| L6 | symbole corrompu à CRC valide | 1 symbole par chunk sur 1 % des chunks | quarantaine et coût des tentatives (`MATRIX.md` Q25) |

### 4.5 Ordre d'émission

Chaque famille est jugée (i) avec l'ordonnancement actuel du projet (carrousel P0 et fenêtres FF1)
et (ii) avec l'ordre le plus favorable connu pour elle (par exemple l'ordre entrelacé de M4 § 4).
Une différence entre familles qui disparaît sous (ii) est attribuée à l'ordonnancement, pas au code.
L'ordonnancement reste non normatif (ADR 0014 § 3.2 ; ADR 0017, DN-7).

### 4.6 Matériel et répétitions

| Essai | Matériel | Répétitions |
|---|---|---|
| CALCUL | aucun | exécuté deux fois, sorties identiques octet pour octet |
| Distribution de h | PC de développement | 2 000 essais par (famille, K, modèle de pertes), comme M4 § 5.2 |
| SIMULATION logique (queue, arrivée tardive, débit faible) | PC ; machine de tests lourds pour 10 et 100 Gio | 30 graines au moins par point (comme L4) ; 100 graines pour la queue (Q15) |
| Micro-banc (CR-3, CR-4) | PC non chargé, session ouverte ; Galaxy S24+ (RU-REF), état thermique relevé avant et après | 10 répétitions, deux campagnes (comme `M3_ffi_arm.md` § 5) |
| REJEU dans le récepteur réel (CR-1 (a), CR-5) | PC ; puis le téléphone par la FFI | 3 tirages par point au moins (comme L4), plus 1 Gio en entier |
| MESURE temps réel | un finaliste seulement, après l'abstraction et l'identifiant de famille | séance dédiée, critères écrits avant |

### 4.7 Ce qui se calcule, se simule, se mesure

| Question | Calcul | Simulation | Banc sur l'appareil |
|---|---|---|---|
| Rang plein d'un RLNC dense | oui (§ 6.3) | contrôle | non |
| Surcoût d'un RLNC creux, d'un LT, d'un RS entrelacé | non | oui | non |
| Épuisement des identifiants | oui (§ 6.8) | effet sur un récepteur lent | non |
| Queue, arrivée tardive, récepteur lent | bornes seulement | oui | finaliste |
| Temps d'encodage et de décodage | ordre de grandeur | non | oui |
| Mémoire, accès disque | bornes (§ 6.9) | compteurs | oui |
| Débit utile temps réel | non | non | oui (finaliste) |

## 5. Frontière de l'abstraction du moteur

### 5.1 Ce que le format voit, ce que l'implémentation cache

La frontière est celle de l'ADR 0017 § 3.3, reprise et détaillée par `docs/product/SDK_ARCHITECTURE.md`
§ 6.4 (lecture seule). Détails précisés par délégation, révisables par le propriétaire :

| Le format voit (DN-2, DN-3 ; normatif) | L'implémentation cache (DN-7) |
|---|---|
| identifiant de famille principale (octet 9 du manifeste) ; extension critique de paramètres si la famille en a ; familles complémentaires par extension ignorable (ADR 0016 § 2.6 et § 7) | bibliothèque, version, options de compilation, plan d'encodage et caches |
| T (champ du cœur) et longueur du record F, d'où K | algorithme de décodage, nombre de tentatives, seuil à partir duquel on essaie (K aujourd'hui, `session.rs` l. 1121-1137), marge de récupération (2 aujourd'hui) |
| fonction « identifiant de symbole → symbole » pour chaque record ; bornes de l'identifiant | choix et ordre des identifiants émis (politique d'émetteur) |
| caractère systématique (les identifiants 0 à K − 1 sont les tranches du record), s'il est défini par la famille | concaténation directe, persistance des fragments sources, comptage des sources : optimisations rendues possibles par ce caractère |
| refus propre d'une famille ou de paramètres inconnus, sans essai à l'aveugle (ADR 0017 § 3.2, point 5) | diagnostic interne, compteurs |
| vérification Merkle et SHA-256, quelle que soit la famille | mémoire, disque, fils, reprise |

### 5.2 Esquisse d'interface (non compilée ; précisée par délégation, révisable par le propriétaire)

Esquisse en pseudo-Rust pour fixer les idées ; ce n'est pas du code du projet. Les noms définitifs,
la place (`vq-fountain` gardée ou renommée) et la forme de l'erreur sont la décision A16 de
`SDK_ARCHITECTURE.md` § 20.

```text
FamilyId(u8)                       // octet 9 ; 1 = RaptorQ RFC 6330, paramètres de DOSSIER § 7
ObjectLayout { record_len: u64, symbol_size: u16 }     // tiré du manifeste (DN-2)
SymbolId(u32)                      // borné par la famille ET par le cadrage qui le porte

family_for(id: FamilyId, layout, params_ext: Option<&[u8]>, allow_experimental: bool)
    -> Result<Family, FamilyError>
    // aiguillage par énumération fermée (répartition statique), jamais par essai ;
    // familles 0xF0..0xFE derrière la fonctionnalité `experimental` (ADR 0016 § 4)

Family (énumération, une variante par famille compilée) :
    source_symbols() -> u32                    // K
    max_symbol_id() -> u32                     // 2^24 - 1 pour la famille 1
    is_systematic() -> bool ; is_source(SymbolId) -> bool
    attempt_threshold() -> u32                 // DN-7 : K pour la famille 1
    memory_hint() -> MemoryHint                // octets par encodeur, par décodeur (DN-7)
    encoder(record: &[u8]) -> Result<Encoder, FamilyError>
    decoder(limits: DecoderLimits) -> Result<Decoder, FamilyError>

Encoder :
    symbol_into(id, out: &mut [u8]) -> Result<(), FamilyError>      // out.len() == T
    symbols_into(first, out: &mut [[u8; T]]) -> Result<(), FamilyError>  // identifiants consécutifs (FF1)

Decoder :
    push(id, sym: &[u8]) -> PushOutcome        // une seule copie, dans le stockage du décodeur
    remove(id) -> bool                         // quarantaine
    status() -> DecodeStatus                   // Collecting, Ready, Failed, Inconsistent, Decoded
    try_decode_into(out: &mut [u8]) -> DecodeStatus   // écrit F octets dans un tampon de l'appelant
    ids() -> itérateur                         // persistance, diagnostic

FamilyError : UnknownFamily(u8) | InvalidParams | SymbolSize(u16) | SymbolIdOutOfRange(u32)
            | ObjectTooLarge | Internal(code)  // jamais le nom d'une bibliothèque dans l'API publique

Famille complémentaire (plus tard, séparée) :
    equation(id) -> liste bornée de (chunk, position)     // tirage déterministe, comme E3
    candidates(known: &dyn KnownSymbols, payload) -> symboles candidats à pousser dans le
        décodeur principal, jamais tenus pour vérifiés (RECHERCHE_V2.md § 4.2)
```

Règles de conception (précisées par délégation, révisables par le propriétaire) :

1. **Mémoire et disque.** La famille ne touche jamais au disque. Le récepteur persiste des symboles
   bruts, comme aujourd'hui ; le format du magasin (DN-7, hors spécification) suit la famille par sa
   version (`VQRXSEG1` porte un ESI de 24 bits et 256 octets, `store.rs` l. 30-38 : une famille qui
   sortirait de ces bornes demande une version 2 du segment, pas un changement de la version 1).
2. **Reprise persistante.** L'état du solveur n'est jamais persisté dans la première version : une
   reprise réinjecte les symboles stockés dans un décodeur neuf, ce que fait déjà `decode.rs`
   (décodeur reconstruit à chaque travail). Une famille à élimination incrémentale (RLNC) peut
   garder un état partiel en RAM, signalé par une capacité, jamais sur disque (sémantique de crash
   inchangée).
3. **Encodage incrémental.** Un encodeur par chunk construit depuis le record relu et revérifié
   (comme `session.rs` l. 546-548) ; le plan ou les tables propres à la famille restent internes.
4. **Décodage incrémental.** `push` idempotent, `try_decode_into` relancé seulement quand l'ensemble
   a changé (comportement actuel de `BlockDecoder`, `decoder.rs` l. 201-220).
5. **Caractère systématique exposé.** La concaténation directe (`decode.rs` l. 94-113), la
   persistance des fragments sources (`session.rs` l. 1258-1266) et le comptage des sources de
   l'émetteur (`broadcast.rs` l. 285, l. 499) passent par `is_source`, et se désactivent pour une
   famille non systématique : c'est un coût à mesurer (CR-1, CR-5), pas un détail.
6. **Une seule frontière de bibliothèque.** Aucun type d'une bibliothèque de codage dans une API
   publique (aujourd'hui deux réexportés, `lib.rs` l. 36).

### 5.3 RaptorQ câblé en dur hors de `crates/fountain`

Relevé du 2026-12-06 (commit `e06bde3`), par recherche textuelle de `vq_fountain`, `raptorq`,
`RaptorQ`, `SYMBOL_SIZE`, `MAX_ESI`, `K + 2` et lecture des lignes. « Lève par » renvoie au § 5.4.

| # | Fichier et lignes | Ce qui est câblé | Nature | Lève par |
|---|---|---|---|---|
| 1 | `crates/sched/src/session.rs` l. 8 | import de `BlockEncoder`, `EncodingPlan`, `SYMBOL_SIZE` | appel direct | P2 |
| 2 | `crates/sched/src/session.rs` l. 18-29 | dimensionnement du cache d'après la mémoire d'un encodeur RaptorQ (estimation) | constante | P2 (`memory_hint`) |
| 3 | `crates/sched/src/session.rs` l. 175-215, l. 241 | cache typé `BlockEncoder`, symbole `[u8; SYMBOL_SIZE]` | type | P2 |
| 4 | `crates/sched/src/session.rs` l. 379-382 | plan RaptorQ précalculé par K | appel direct | P2 |
| 5 | `crates/sched/src/session.rs` l. 546-548, l. 610-612 | `BlockEncoder::new` | appel direct | P2 |
| 6 | `crates/sched/src/session.rs` l. 584-588 | ESI ≤ 2^24 − 1 (`vq_wire::MAX_ESI`) | borne | hors MIG-2 bis (cadrage, ADR 0017 § 2.2) |
| 7 | `crates/sched/src/error.rs` l. 4, l. 52-53 | variante publique `Fountain(FountainError)`, message « RaptorQ : » | erreur publique | P2 |
| 8 | `crates/sched/src/fast.rs` l. 424-428 | quota `(K + 2)(1 + ε)` | constante | P2 (`attempt_threshold`) |
| 9 | `crates/sched/src/fast.rs` l. 459 | identifiants bornés par `MAX_ESI` du bloc FF1 | borne | hors MIG-2 bis |
| 10 | `crates/sched/src/broadcast.rs` l. 212-213 | « Octets d'un symbole RaptorQ » | constante | hors MIG-2 bis (T = 256 du format) |
| 11 | `crates/sched/src/broadcast.rs` l. 285, l. 499 | ESI < K compté comme source | hypothèse systématique | P2 (`is_source`) |
| 12 | `crates/sched/src/policy.rs` l. 23, l. 57, l. 70-74 | géométrie bornée par `MAX_ESI` ; formule d'ESI de réparation du carrousel | borne, politique | hors MIG-2 bis (DN-7, à garder) |
| 13 | `crates/sched/src/packet_sim.rs` l. 12-14 | modèle P(h ≥ j) = 0,01^j « de l'échec de décodage RaptorQ » | modèle de simulation | P5 (paramètre par famille) |
| 14 | `crates/rx/src/decode.rs` l. 22 | import de `BlockDecoder`, `DecodeStatus`, `SYMBOL_SIZE` | appel direct | P3 |
| 15 | `crates/rx/src/decode.rs` l. 26-27 | `MARGIN` = 2 « pour qu'un décodage RaptorQ réussisse » | constante | P3 |
| 16 | `crates/rx/src/decode.rs` l. 39, l. 99 | symboles `[u8; SYMBOL_SIZE]` | type | P3 |
| 17 | `crates/rx/src/decode.rs` l. 94-113 | concaténation des K sources, « le bourrage RaptorQ final doit être nul » | hypothèse systématique | P3 (`is_systematic`) |
| 18 | `crates/rx/src/decode.rs` l. 115-139 | `BlockDecoder::with_symbol_limit`, « Décodage RaptorQ » | appel direct | P3 |
| 19 | `crates/rx/src/decode.rs` l. 229-243 | sous-ensembles de K + `MARGIN` | constante | P3 |
| 20 | `crates/rx/src/session.rs` l. 1121-1137 | décodage tenté dès `usable >= k` | seuil | P3 (`attempt_threshold`) |
| 21 | `crates/rx/src/session.rs` l. 1258-1266 ; `crates/rx/src/limits.rs` l. 56-60 | fragments persistés pour ESI < K seulement | hypothèse systématique | P3 (`is_source`) |
| 22 | `crates/rx/src/limits.rs` l. 41-42, l. 77 | plafond K + 1 100 symboles par bloc | constante | P3 (garder, en part de K) |
| 23 | `crates/rx/src/receiver.rs` l. 10, l. 329-347 | API publique `ingest_symbol(…, sym: &[u8; 256])`, ESI ≤ 0xFFFFFF | API publique | hors MIG-2 bis (taille du format) ; à revoir à l'API 0.x |
| 24 | `crates/rx/src/store.rs` l. 30-38, l. 66, l. 75, l. 106, l. 138 | enregistrement « symbole RaptorQ », ESI 24 bits, 268 octets | format sur disque (DN-7) | version 2 du segment si une famille le demande |
| 25 | `crates/rx/src/funnel.rs` l. 433 | `symbol_bytes` = `ManifestV1::SYMBOL_SIZE` | instrumentation | P5 |
| 26 | `crates/wire/src/manifest.rs` l. 7, l. 40-41, l. 94, l. 132-134 ; `crates/wire/src/error.rs` l. 35 | octet 9 = 1 écrit, toute autre valeur refusée, message « 1 = RaptorQ attendu » | format (DN-2) | `IND-I1-27` (le refus actuel est conforme à l'ADR 0017 § 3.2, point 5) |
| 27 | `crates/wire/src/manifest.rs` l. 36, l. 144-146, l. 214-222 | T = 256 seul admis ; K = ⌈F/256⌉ | format (DN-2) | hors MIG-2 bis |
| 28 | `crates/wire/src/header.rs` l. 12 ; `crates/wire/src/lib.rs` l. 29 | `MAX_ESI` sur 24 bits | format (DN-1) | ADR 0017 § 2.2 (unité de transport unique) |
| 29 | `crates/wire/src/bulk.rs` l. 13, l. 20 ; `crates/wire/src/v1.rs` l. 57 | « symbole RaptorQ », charge de 256 octets | format, commentaire | hors MIG-2 bis |
| 30 | `crates/fast/src/ff1/packet.rs` l. 6, l. 17-29 | case de 256 octets « symbole RaptorQ (T = 256) », ESI 24 bits | format (DN-1 dans DN-4) | ADR 0017 § 2.2 |
| 31 | `crates/softfec/src/code.rs` l. 44-49, l. 122, l. 137 | LDPC « à charge alignée » sur des symboles RaptorQ de 256 octets | profil (DN-4 aligné sur DN-3) | ADR 0017 § 2.2 |
| 32 | `crates/ffi/src/session/trace.rs` l. 219 | chaîne « RaptorQ RFC 6330 T=256 » dans la trace | instrumentation | P5 (nom de famille tiré de l'identifiant) |
| 33 | `apps/cli/src/bench.rs` l. 13, l. 151-215 ; `apps/cli/tests/cli_commands.rs` l. 372-373 | banc RaptorQ et noms des mesures | outil, test | P5 (banc par famille ; anciens noms gardés pour la comparabilité) |
| 34 | `apps/cli/src/fastlogical.rs` l. 11-13, l. 1899-1901 | modèle de comptage à K + h, h = 2 par défaut | modèle de simulation | P5 |
| 35 | `crates/rx/src/tests.rs` l. 5, l. 14, l. 28 ; `crates/rx/src/decode.rs` l. 377, l. 397 | encodeur RaptorQ dans les tests | test | P3 (tests via l'interface ; doublure admise dans les tests seulement, `IND-I1-26`) |
| 36 | `crates/rx/tests/common/mod.rs` l. 13, l. 69, l. 119-125 ; `crates/sched/tests/common/mod.rs` l. 11, l. 69, l. 173 ; `crates/sched/tests/session.rs` l. 9, l. 110 | encodeurs et décodeurs RaptorQ des tests d'intégration | test | P3 |
| 37 | `Cargo.toml` (workspace) l. 34-38 | profil de compilation propre à la crate `raptorq` (assertions coupées en test) | construction | P1 (un profil par bibliothèque de famille) |
| 38 | `crates/sim/examples/fragments_study/Cargo.toml` l. 25-26 | dépendance directe à `raptorq` hors workspace | outil de recherche | hors produit ; reste tel quel |

Commentaires seulement (aucun effet de code) : `apps/android/.../NativeCore.kt` l. 88, l. 101,
l. 407, l. 437 et copie `crates/ffi/kotlin/NativeCore.kt` ; `apps/android/.../core/NativeSupport.kt`
l. 55 (« 0..2 threads RaptorQ/Merkle ») ; `apps/android/.../engine/FastEngine.kt` l. 19
(« décodages RaptorQ en cours ») ; `crates/ffi/src/session/**` (« threads de décodage
RaptorQ/Merkle ») ; `apps/desktop/src/prepare.rs` l. 1 ; `crates/sim/examples/prediction/Cargo.toml`
l. 30, qui justifie son profil `release` par le décodage RaptorQ (« inutilisable sans optimisation ») :
ce manifeste ne porte pas de profil propre à la crate `raptorq`, contrairement au workspace
(point 37). À reformuler en « reconstruction » lors de P5, sans urgence.

Dans `crates/fountain` lui-même, la réexportation de `ObjectTransmissionInformation` et `PayloadId`
(`lib.rs` l. 36) et le module public `esi` (`lib.rs` l. 23, conversions vers `PayloadId`) sont les
deux points où la bibliothèque traverse la frontière.

### 5.4 Ordre de migration proposé

Découpage de l'étape MIG-2 bis (`SDK_ARCHITECTURE.md` § 17) en pas courts, précisé par délégation,
révisable par le propriétaire. Aucun pas ne change un format, un vecteur figé ni un algorithme ;
chacun se vérifie par la batterie commune de MIG et l'identité octet pour octet des sorties.

| Pas | Contenu | Points du § 5.3 | Préalable |
|---|---|---|---|
| P0 | MIG-0 complet (empreintes des sorties figées, `IND-I1-17`) ; décision A16 ; mesure de référence avant migration (CR-3 et CR-4 sur le PC, banc de M4 § 5 et `vorqalux bench`) | aucun | lot G0 committé |
| P1 | Ajouter l'interface et l'implémentation RaptorQ dans `vq-fountain`, à côté de l'API existante (ajout seul) ; tests d'équivalence octet pour octet entre l'ancienne et la nouvelle voie | 37 | P0 |
| P2 | Faire passer l'émission par l'interface : `session.rs`, `error.rs` (erreur neutre), quota de `fast.rs`, comptage des sources de `broadcast.rs` | 1 à 5, 7, 8, 11 | P1 ; fichiers de `vq-sched` hors de tout lot en cours |
| P3 | Faire passer la réception par l'interface : `decode.rs`, seuil et fragments de `session.rs`, tests | 14 à 22, 35, 36 | P2 |
| P4 | Retirer de l'API publique de `vq-fountain` les types de la bibliothèque et l'ancienne API (après P2 et P3) | `lib.rs` l. 23 et l. 36 | P3 |
| P5 | Outils et instrumentation : bancs et modèles de comptage paramétrés par famille, nom de famille tiré de l'identifiant dans les traces | 13, 25, 32 à 34 | P4 |

Hors de MIG-2 bis, et rangés par l'ADR 0017 § 2.2 dans d'autres travaux : T = 256 dans les formats
et les profils (points 10, 27, 29 à 31), ESI sur 24 bits dans les cadrages (6, 9, 12, 28, 30),
octet 9 (26, `IND-I1-27`), format du magasin (24), API publique d'ingestion (23).

### 5.5 Ce que l'abstraction ne doit pas coûter

Copies et allocations **déjà présentes** par symbole, relevées dans le code (aucune n'est mesurée
isolément) :

| Étape | Copie ou allocation | Où |
|---|---|---|
| Réception : image RAM du bloc vers le travail de décodage | une copie de 256 octets par symbole et par travail | `crates/rx/src/session.rs` l. 1505 |
| Travail vers `BlockDecoder` | une copie par symbole (insertion dans la `BTreeMap`) | `crates/rx/src/decode.rs` l. 123-126 ; `crates/fountain/src/decoder.rs` l. 139 |
| `BlockDecoder` vers la bibliothèque | une allocation et une copie par symbole **et par tentative** (`sym.to_vec()`) | `crates/fountain/src/decoder.rs` l. 226-231 |
| Dans la bibliothèque | NON VÉRIFIÉ | |
| Émission : symbole de réparation | un vecteur de paquets alloué par appel (`repair_packets(r, 1)`), puis une copie vers `out` | `crates/fountain/src/encoder.rs` l. 115, l. 131 |

Règles (précisées par délégation, révisables par le propriétaire) :

1. L'interface n'ajoute **aucune copie ni allocation par symbole** à ce tableau ; elle écrit dans des
   tampons fournis par l'appelant (`symbol_into`, `try_decode_into`).
2. Répartition statique (énumération fermée ou générique) dans les boucles par symbole, jamais un
   appel virtuel par symbole (`SDK_ARCHITECTURE.md` § 18, risque « Coût d'abstraction »).
3. Mesure avant et après sur la même machine : temps médian d'encodage d'un chunk, de production de
   2 048 réparations et de décodage d'un chunk (10 répétitions), et rejeu L8a ; écart attendu dans
   le bruit de mesure, sinon le pas est repris.
4. Les copies existantes ci-dessus sont des pistes d'optimisation de la famille 1 ; les réduire n'est
   **pas** l'objet de MIG-2 bis (sorties identiques, algorithmes inchangés) et se ferait dans un lot
   distinct, mesuré.

## 6. Calculs préliminaires (CALCUL)

Script : `research/reports/data/codes_reconstruction/calcul_familles.py` (bibliothèque standard seule) ;
sortie : `calcul_familles.txt`, produite deux fois à l'identique (commande dans l'en-tête du script).
Constantes relevées dans le code (§ 2) ; formules sourcées ci-dessous. Aucune mesure.

### 6.1 Corpus

Surcoût du format (preuve Merkle et bourrage d'un record, C·K·256 − S rapporté à S) : 0,098 % pour
512 Kio à 12 Mio, 0,195 % pour 100 Mio à 10 Gio, 0,293 % pour 100 Gio (tailles multiples de
256 Kio ; un dernier chunk partiel ajoute son bourrage). Commun à toutes les familles par chunk.

### 6.2 RaptorQ par chunk et bornes de la RFC

Avec les bornes de RFC 6330 § 5.8 (lecture HYPOTHÈSE du § 2.3), le nombre attendu de chunks qui
demandent plus de K symboles est au plus 0,01·C : 4 pour 100 Mio, 41 pour 1 Gio, 4 096 pour 100 Gio ;
plus de K + 1 : au plus 0,41 pour 1 Gio et 41 pour 100 Gio ; plus de K + 2 : au plus 0,41 pour
100 Gio. Avec h le nombre de symboles reçus au-delà de K, la somme des trois bornes donne
E[min(h, 3)] ≤ 0,0101 symbole par chunk (moins de 0,001 % de K) ; au-delà de K' + 2, la RFC ne borne
rien, donc E[h] lui-même n'est pas borné par elle (HYPOTHÈSE de queue négligeable, compatible avec
aucun échec à K + 1 ni K + 2 sur 2 000 essais, § 2.8). T09 donne 1 623 échecs FEC pour
409 600 décodages (0,40 %), sous la borne de 1 % (SIMULATION, définition du compteur NON VÉRIFIÉE,
§ 2.8). Un objet RaptorQ à un seul bloc source fait au plus K'max × T = 14 439 168 octets
(13,77 Mio) : au-delà, un découpage en blocs est obligatoire, ce que le projet fait déjà par chunk.

### 6.3 RLNC dense : probabilité de rang plein

Dérivation : pour une matrice K × N à coefficients uniformes indépendants sur GF(q), N ≥ K, la ligne
i (i = 0 à K − 1) sort du sous-espace engendré par les i précédentes avec probabilité
1 − q^(i − N), d'où P(rang K) = ∏ (1 − q^(i − N)) ; le surcoût moyen est la somme sur m ≥ 0 de
P(rang < K avec K + m symboles). Hypothèse du modèle : coefficients uniformes, ce qui décrit un RLNC
dense et pas un RLNC creux.

| Corps | P à K | à K + 1 | à K + 2 | à K + 5 | surcoût moyen |
|---|---:|---:|---:|---:|---:|
| GF(2) | 0,289 | 0,578 | 0,770 | 0,969 | 1,61 symbole |
| GF(2^8) | 0,9961 | 0,99998 | ≈ 1 | ≈ 1 | 0,0039 symbole |
| GF(2^16) | 0,99998 | ≈ 1 | ≈ 1 | ≈ 1 | 0,000015 symbole |

Mémoire de la matrice des coefficients pour K = 1 026 : 131 584 octets sur GF(2), 1 052 676 sur
GF(2^8), 2 105 352 sur GF(2^16), pour 262 656 octets de symboles. Ordre de grandeur de l'élimination
(≈ K² combinaisons de lignes de K/8 + T ou K + T octets) : 4,0 × 10^8 octets touchés sur GF(2),
1,35 × 10^9 sur GF(2^8) par chunk ; la constante et le débit d'une machine sont des HYPOTHÈSES, et
seul un banc dira si cela fait des dizaines ou des centaines de millisecondes par chunk.

Lecture : un RLNC dense sur GF(2^8) a un surcoût de réception du même ordre que la borne de RaptorQ ;
son coût de décodage est l'enjeu. À 1 Mio/s utile il faut 4 chunks par seconde, à 10 Mio/s 40
(CALCUL : 1 Mio / 256 Kio) ; RaptorQ y consacre aujourd'hui ≈ 8 et ≈ 80 ms de calcul par seconde
(CALCUL sur la MESURE de ≈ 2 ms par chunk).

### 6.4 Codes LT : distribution robuste de soliton

Pour K = 1 026 (définition de la note c06 ; K/R arrondi à l'entier le plus proche) :

| c | δ | R | pic K/R | Z | degré moyen |
|---:|---:|---:|---:|---:|---:|
| 0,01 | 0,5 | 2,44 | 420 | 1,0195 | 9,90 |
| 0,03 | 0,5 | 7,33 | 140 | 1,0586 | 10,57 |
| 0,1 | 0,05 | 31,80 | 32 | 1,3249 | 11,23 |
| 0,2 | 0,05 | 63,61 | 16 | 1,6489 | 9,42 |

Le degré moyen est le nombre moyen de symboles sources combinés par symbole émis (≈ 10 XOR de
256 octets). Lire K·Z (1 046 à 1 692 symboles) comme le nombre de symboles nécessaires est une
HYPOTHÈSE (note c06) ; un petit Z va avec un δ grand, c'est-à-dire une probabilité d'échec élevée,
et le surcoût effectif de LT à K ≈ 1 000 doit être simulé (§ 7, phase E2).

### 6.5 Un code sur le fichier entier

Pour 100 Gio à T = 256 : K = 419 430 400 symboles ; ln K ≈ 19,85. Pour un code **LT pur**, si un
symbole émis combine de l'ordre de ln K symboles sources dispersés dans le fichier (HYPOTHÈSE d'ordre
de grandeur, note c06), l'émetteur lit au hasard ≈ 7 900 symboles de 256 octets par seconde à
100 Kio/s émis, ≈ 81 000 à 1 Mio/s et ≈ 810 000 à 10 Mio/s. Cette hypothèse ne vaut ni pour un code
Raptor, dont l'encodage est annoncé en temps linéaire, donc à degré moyen borné (source secondaire,
note c07, NON VÉRIFIÉ), ni pour un RLNC dense, qui combine les K symboles. Dans tous les cas, les
lectures de l'émetteur restent aléatoires sur tout le fichier et le récepteur doit garder les
équations non résolues de tout le fichier. Contraire à R-4 et à `RECHERCHE_V2.md` § 4.2 (« éviter de
coder un fichier de 100 Gio comme une matrice dense ») : le code unique est écarté pour les gros
fichiers et ne sert que de borne. Le découpage par chunk n'est pas propre à RaptorQ : toute famille
principale y est évaluée.

### 6.6 Réparation entre chunks : probabilité d'utilité et lectures

Approximation d·p·(1 − p)^(d−1) (`RECHERCHE_V2.md` § 4.1) :

| p (blocs incomplets) | d = 2 | d = 8 | d = 16 | d = 32 | d = 64 | d = 128 |
|---:|---:|---:|---:|---:|---:|---:|
| 50 % | 0,500 | 0,031 | 0,000 | 0,000 | 0,000 | 0,000 |
| 10 % | 0,180 | 0,383 | 0,329 | 0,122 | 0,008 | 0,000 |
| 1 % | 0,020 | 0,075 | 0,138 | 0,234 | 0,340 | 0,357 |
| 0,1 % | 0,002 | 0,008 | 0,016 | 0,031 | 0,060 | 0,113 |

Valeur exacte (hypergéométrique, même source) pour C = 400 (100 Mio) et 4 chunks incomplets : 0,020,
0,076, 0,143, 0,251, 0,382, 0,404 pour d = 2, 8, 16, 32, 64, 128.

Lectures de symboles connus. `RECHERCHE_V2.md` § 4.1 : « Les équations à zéro inconnue sont
redondantes ; celles à plusieurs inconnues peuvent être différées. » Le récepteur sait par
`commits.log` quels chunks sont vérifiés avant toute lecture ; il ne lit donc que pour une équation à
une seule inconnue :

| Lectures de 256 octets, p = 1 % | d = 2 | d = 8 | d = 16 | d = 32 | d = 64 | d = 128 |
|---|---:|---:|---:|---:|---:|---:|
| par équation résolue dès réception (au plus, d − 1) | 1 | 7 | 15 | 31 | 63 | 127 |
| par équation reçue, lectures immédiates seulement, (d − 1)·P | 0,0 | 0,5 | 2,1 | 7,3 | 21,4 | 45,4 |
| borne haute d'un récepteur **naïf** qui lit d − 1 symboles pour chaque équation reçue, par équation utile, (d − 1)/P | 50,5 | 93,9 | 109,0 | 132,3 | 185,4 | 355,6 |

S'y ajoutent les lectures **différées** des équations stockées à plusieurs inconnues qui deviennent
utiles plus tard (au plus d − 1 chacune) : leur nombre dépend de l'ordre d'émission et des pertes,
il se simule (phase E2, NOT RUN). Une équation de degré élevé est utile en fin de transfert mais
coûte jusqu'à une centaine de lectures aléatoires de 256 octets par équation résolue : le critère
CR-5 est décisif pour cette famille.

### 6.7 Codes produits

Rendement à une parité par axe : 8×8 : 0,790 (2 axes), 0,702 (3 axes) ; 16×16 : 0,886 et 0,834 ;
32×32 : 0,940 et 0,912. RS(18,16) par axe : 0,790 et 0,702, comme `RECHERCHE_V3.md` § 4.1 (79,0 %
et 70,2 %). Entre chunks, ce rendement se paie sur les octets émis de tous les récepteurs.

### 6.8 Espace des identifiants

Règles reprises du code. P0 : ESI de réparation `K + (4e + voie)·R + j`, R = ⌈K/4⌉ = 257
(`DOSSIER.md` § 7.1), d'où des époques fraîches au nombre de ⌊(n_max − K)/(4R)⌋. FF1 : au tour t,
les ESI d'un chunk partent de t·E, avec un pas E = Q + m et Q = m·⌈(K + 2)(1 + ε)/m⌉
(`crates/sched/src/fast.rs` l. 424-431) ; le tour 0 porte aussi les K sources ; l'espace des tours
est tout l'espace des ESI sans rattrapage (ρ = 0, défaut) et sa moitié basse avec rattrapage
(ρ > 0, la moitié haute servant au rattrapage), d'où ⌊2^24/E⌋ ou ⌊2^23/E⌋ tours (l. 457-463). Le
script recoupe la règle sur le test du code (l. 1588-1591 : K = 1 024, m = 6, E = 1 140,
⌊2^24/1 140⌋ = 14 716 et ⌊2^23/1 140⌋ = 7 358). Pour K = 1 026, le code FF1 1 (« défaut du
produit », m = 4, `crates/softfec/src/code.rs` l. 54) et ε = 10 % (`fast.rs` l. 97) : Q = 1 132 et
E = 1 136. Pour un code de n_max identifiants autre que RaptorQ, la même règle est transposée
(HYPOTHÈSE : moitié haute réservée au rattrapage, comme aujourd'hui).

| Famille | Identifiants au total par chunk (dont K = 1 026 sources) | Identifiants de réparation | Époques P0 fraîches (4 voies × R = 1 028) | Tours FF1, ρ = 0 (E = 1 136) | Tours FF1, ρ > 0 |
|---|---:|---:|---:|---:|---:|
| RaptorQ (ESI 24 bits) | 16 777 216 | 16 776 190 | 16 319 | 14 768 | 7 384 |
| RS sur GF(2^16) (n ≤ 65 535) ; ordre de grandeur de Raptor (ESI 16 bits) | 65 535 | 64 509 | 62 | 57 | 28 |
| RS sur GF(2^8) (n ≤ 255) | 255 : un chunk ne tient pas dans un mot | | | | |

Lecture (HYPOTHÈSE, à simuler en phase E2) : un code de longueur bornée reste MDS, donc un récepteur
qui finit par recevoir K identifiants **distincts** reconstruit ; la question est celle d'un
récepteur très lent qui ne voit qu'une couche (L4, § 4.4). Si l'attribution des identifiants aux
couches est fixe et se répète après 57 tours (28 avec rattrapage), ce récepteur revoit les mêmes
identifiants et cesse de progresser dès qu'il les a tous ; si l'attribution tourne d'un cycle à
l'autre, il progresse comme un collectionneur de coupons. Un récepteur au centième du débit d'un
autre a besoin d'environ cent tours pour réunir K symboles d'un chunk (CALCUL : 1 026 / (1 132 / 100)
≈ 91 tours), au-delà des 57 tours (28 avec rattrapage) d'un code à 65 535 identifiants. Le dépôt garde
la même alerte pour RaptorQ au-delà de 2^24 (`DOSSIER.md` § 7.1 : « répéter demeure sûr, mais n'est
plus innovant »), mais à 14 768 tours (7 384 avec rattrapage).

### 6.9 Mémoire et disque du récepteur actuel

- Symboles gardés au plus par bloc : K + 1 100 = 2 126, soit 544 256 octets ; pour 6 décodeurs
  actifs : 3 265 536 octets (CALCUL, bornes de `limits.rs`).
- Déduplication : 256 blocs suivis × 12 octets par symbole (`limits.rs` l. 23, l. 70) : 3 151 872
  octets à K symboles par bloc, 6 531 072 au plafond de K + 1 100 (CALCUL). État par chunk : 12·C
  octets, soit 4 800 pour 100 Mio et 4 915 200 (4,7 Mio) pour 100 Gio, seul poste proportionnel à
  la taille du fichier (admis par R-4, § 3.0).
- Écrit par octet utile, à exactement K symboles par chunk et sans doublon : 1,049 dans les segments
  (K·268 / 262 144) plus 1 dans `file.part`, soit au moins 2,05. Lu : au moins 1 (hachage final),
  plus la relecture du segment de groupe pour chaque bloc décodé hors du cache RAM, jusqu'à 1,049 fois
  le nombre de blocs du groupe qui portent des symboles (8 par défaut).
- Plafond temporaire 1,5·S + 64 Mio contre minimum C·K·268 en segments : 109 987 200 octets pour
  100 Mio (plafond 224 395 264) ; 112 736 665 600 octets pour 100 Gio (plafond 161 128 382 464).
- Pour toute famille non systématique, la persistance des fragments sources et la concaténation
  directe disparaissent (§ 5.2, règle 5) : effet sur CR-1 et CR-5 à mesurer.

## 7. Plan des essais (NOT RUN)

### 7.1 Phases

| Phase | Contenu | Catégorie | Préalable |
|---|---|---|---|
| E0 | Calculs du § 6 | CALCUL | fait (ce rapport) |
| E1 | Abstraction `IND-I1-26`, RaptorQ seule implémentation, sorties identiques (pas P0 à P4 du § 5.4) | TEST | A16 ; MIG-0 complet |
| E2 | Modèle de comptage par famille : distribution de h tirée d'un décodeur hors ligne de chaque famille (2 000 essais par point), injectée dans le modèle de comptage du carrousel (`fast-logical --count-overhead` généralisé) ; modèles L0 à L5 ; corpus complet | SIMULATION | E0 ; outil neuf (`REC-CODES-02`) |
| E3 | Prototypes de recherche derrière l'interface, hors produit, derrière `experimental` ; aucun identifiant attribué tant qu'aucun symbole n'est émis (ADR 0017 § 3.2, point 6) | TEST ; MESURE (micro-banc PC) | E1 |
| E4 | Rejeu des flux de E2 dans le récepteur réel avec chaque famille : CR-1 (a), CR-4, CR-5, L6 | REJEU | E3 |
| E5 | Micro-bancs et rejeu sur le Galaxy S24+ par la FFI : CR-3, CR-4 | MESURE (téléphone) | E4 |
| E6 | Réception temps réel d'un finaliste, avec l'identifiant de famille (`IND-I1-27`) et un second récepteur hétérogène ; seule phase qui donne un débit utile au sens de l'arbitrage § 3 (CR-1 (b)) | MESURE physique | E5 ; manifeste V2 prototype |

### 7.2 Ordre de priorité

1. **RaptorQ** : référence de toutes les grandeurs ; la seule mesurée ; reste la famille du
   développement et des bancs (arbitrage § 6).
2. **RLNC dense sur GF(2^8) par chunk** : borne de surcoût d'un code aléatoire (calcul exact du
   § 6.3) et définition simple à spécifier (R-5) ; son coût de décodage est la question.
3. **RLNC creux (GF(2) et GF(2^8)) par chunk** : la voie annoncée pour réduire ce coût (note c08) ;
   balayage de densité.
4. **R2-Stripe** (complémentaire) : seule piste du dépôt dédiée à la queue ; format et vecteurs
   existent ; critère de `RECHERCHE_V2.md` § 4.5 déjà écrit.
5. **Reed-Solomon sur GF(2^16) par chunk** : surcoût nul, bibliothèques disponibles ; à juger sur
   CR-7 (§ 6.8) et sur l'accès direct à un symbole.
6. **LT par chunk** : surcoût probablement élevé à K ≈ 1 000 (§ 6.4) ; évaluation par E2 d'abord ;
   sortie du plan de priorité sur ce seul résultat si E2 confirme un surcoût élevé, **abandon
   seulement selon le § 7.3** (une SIMULATION de surcoût ne suffit pas à abandonner une famille que
   l'arbitrage § 6 nomme).
7. **LRC et codes produits entre chunks** : variantes de la famille complémentaire après R2-Stripe
   (`VQ-033`, `VQ-034`), jugées avec le même critère que R2-Stripe (§ 7.3, point 4) et dans la même
   phase E2 dès que l'outil de `REC-CODES-02` existe (pas après la fin de R2-Stripe).
8. **Raptor (RFC 5053), codes en ligne, LDPC de RFC 5170, RLC à fenêtre glissante, Wirehair** :
   documentaires ; **non abandonnées, seulement non priorisées** ; entrent en E2 si E2 montre un
   manque qu'elles pourraient combler, ou si un fait nouveau change leur place (par exemple une
   spécification publique de Wirehair, § 3.10). Les codes LDPC à couplage spatial sont « non
   évalués », raison écrite au § 3.10.

Cet ordre est **technique** : il ne tient pas compte de la situation juridique, qui pèse sur le choix
normatif et non sur l'ordre des essais. Pour mémoire, sans conclusion juridique
(`PI_codes_de_reconstruction.md` § 5.8) : codes LT, famille de brevets citée donnée expirée, brevets
voisins actifs (inactivation) ; Reed-Solomon pour objets (RFC 5510), aucune déclaration IETF ; RLNC,
douze déclarations « Unwilling to Commit » sur RFC 8681 ; Raptor, même titulaire et même structure
d'engagement que RaptorQ. Le choix normatif devra tenir compte de ces éléments (arbitrage § 6) ;
l'ordre ci-dessus ne les préjuge pas, et une famille de rang bas n'est pas écartée par lui.

### 7.3 Critère d'abandon justifié (écrit avant essai)

Application du complément du 2026-12-06, précisée par délégation, révisable par le propriétaire. Une
famille est abandonnée, avec un rapport qui le dit et garde ses chiffres, dans l'un de ces cas :

1. **Contrainte violée** : elle ne tient pas R-1, R-2, R-4 ou R-6 (§ 3.0) dans une configuration du
   corpus, constaté par un essai et non supposé.
2. **Dominée** (au sens de Pareto) : **un même** candidat **qui n'est pas RaptorQ** l'égale ou la
   dépasse sur toutes les grandeurs CR-1 à CR-9, mesurées ou établies selon le § 4 avec le nombre de
   répétitions prévu, et la dépasse strictement, au-delà de la dispersion mesurée, sur au moins une.
   Être battue sur chaque grandeur par un candidat différent ne suffit pas. **Être dominée par
   RaptorQ seul n'est jamais un motif d'abandon** : RaptorQ est la référence et sa supériorité
   attendue en performances ne doit pas le rendre irremplaçable (arbitrage § 6 : « il ne doit pas
   devenir une dépendance architecturale irréversible » ; le choix normatif tient compte aussi de
   l'interopérabilité et de la situation juridique, CR-9 et CR-10).
3. **Hors budget sur le téléphone** : temps de décodage médian d'un chunk sur le Galaxy S24+ supérieur
   à 62 ms (CALCUL : à 1 Mio/s, 4 chunks par seconde ; 62 ms × 4 = 25 % d'un cœur) ; ou pic mémoire
   d'un décodage qui dépasse celui de RaptorQ, mesuré de la même façon, de plus de 4 Mio, sauf si le
   rejeu E4 dans le récepteur complet montre une économie au moins égale ailleurs. Justification : au
   plus deux décodages simultanés (`worker_threads` ≤ 2, `crates/rx/src/limits.rs` l. 91-94), donc
   au plus 8 Mio de plus, alors que la RSS mesurée pendant l'essai 2 atteint 255,1 Mio pour une cible
   de 256 Mio (M4 § 5.4, « Marge quasi nulle ») ; M4 § 5.4 juge déjà qu'environ 19 Mo de plus
   (2 × 9,6 Mo, T = 32) seraient « à trouver ailleurs ». Un seuil plus haut contredirait cette marge ;
   un seuil nul écarterait toute famille plus gourmande que RaptorQ, même de peu. Seuils précisés par délégation,
   révisables par le propriétaire.
4. **Famille complémentaire** : critère de `RECHERCHE_V2.md` § 4.5, repris tel quel : p95 de la queue
   réduit d'au moins 30 % sur le corpus, sans baisse de plus de 10 % du débit médian ni violation de
   budget, **à ordre d'émission optimisé égal** (§ 4.5) ; sinon « conserver le carrousel simple et
   documenter pourquoi ».

Règle de maintien (précisée par délégation, révisable par le propriétaire) : tant que le choix
normatif du code obligatoire n'est pas fait, **au moins une famille principale de remplacement**
(autre que RaptorQ) reste à l'étude. Si les cas 1 à 3 écartaient toutes celles du plan, la moins
mauvaise est gardée, ses défauts écrits, et une famille non priorisée du § 7.2, point 8, entre en E2.

Une famille abandonnée ne l'est que pour l'usage évalué (par exemple « principale par chunk à
T = 256 ») ; le rapport écrit ce qui la ferait revenir (autre T, autre matériel, autre situation
juridique). La situation juridique seule n'est pas un motif d'abandon technique dans cette étude ;
elle pèse sur le choix normatif (arbitrage § 6).

### 7.4 Risques

| Risque | Effet | Parade |
|---|---|---|
| Comparer des bibliothèques plutôt que des familles | une famille jugée sur une implémentation lente | E2 compare des distributions de h indépendantes de la vitesse ; CR-3 rapporte l'implémentation et sa version |
| Attribuer au code un gain d'ordonnancement | conclusion fausse sur la queue | double jugement du § 4.5 |
| Simulation ou rejeu pris pour une mesure | promesse de débit | étiquettes ; CR-1 (a) nommé « débit utile comparatif en rejeu », jamais publié comme débit ; seul CR-1 (b), MESURE temps réel de E6, est un débit utile au sens de l'arbitrage § 3 |
| Coût de l'abstraction dans le chemin chaud | perte de temps réel | § 5.5 ; mesure avant et après |
| Couplages T = 256 et ESI 24 bits hors de DN-3 | une famille utile qui demande d'autres bornes ne peut pas être portée | les noter comme résultat (couple cadrage, famille, ADR 0017 § 3.3) plutôt que de les contourner |
| Licences non OSI ou incertaines (Kodo) | prototype inutilisable hors recherche | relever la licence de chaque dépendance avant E3 ; préférer une implémentation propre d'une définition publique |
| Situation juridique des alternatives | aucune n'est libre de tout brevet dans les documents lus (`PI_codes_de_reconstruction.md` § 5.8) | renvoi au conseil ; aucune conclusion ici |
| Temps de calcul et mémoire du PC | essais longs, mesures faussées | gros fichiers sur la machine de tests lourds ; jamais de mesure de performance pendant une autre charge |
| Ralentir la recherche optique en cours | conflit avec les lots G et A | E1 attend la fin des lots qui touchent `vq-sched` ; E2 est un outil séparé (arbitrage § 9 : « Ne ralentis pas inutilement les travaux scientifiques actuellement en cours. ») |

## 8. Ce qui reste ouvert

- **Au propriétaire** : seuils du § 7.3 (62 ms ; 4 Mio de pic au-delà de RaptorQ) et règle de
  maintien d'une famille de remplacement ; place des familles complémentaires dans le futur profil
  public (une famille complémentaire normative ou seulement expérimentale) ; registre des familles
  complémentaires (ADR 0016 § 7, « À décider »).
- **Au propriétaire, hygiène des sources** : (1) trois recherches bibliographiques ont contenu des
  noms d'auteurs d'articles publics, et une autre le nom de l'éditeur d'une bibliothèque, contre la
  règle qui interdit tout nom de personne dans une requête (déclaré dans
  `data/codes_reconstruction/notes/README.md` et au § 9 ; aucune recherche nominative depuis) ;
  (2) les adresses des dépôts publics de Wirehair, Leopard-RS et OpenRQ (§ 9, note c11) contiennent
  le nom du compte tiers qui les héberge : la règle de citation (adresse de chaque source) et la
  règle « aucun nom de compte dans un fichier » se contredisent ; les adresses sont gardées faute
  d'autre source, la décision (garder, retirer, remplacer par une archive publique) lui revient.
- **Aux lots qui tiennent l'ADR 0017 et `SDK_ARCHITECTURE.md`** (signalement, ces fichiers ne sont
  pas modifiés ici) : l'ADR 0017 § 2.3 (tableau des couplages, « marge K + 2 codée en dur ») et § 3.3
  (« marge au-delà de K (aujourd'hui K + 2, `crates/rx/src/decode.rs` l. 26-27) »), ainsi que
  `SDK_ARCHITECTURE.md` § 6.4 (« marge de K + 2 symboles »), décrivent une marge de K + 2 ; le code
  tente le décodage dès K symboles utilisables (`crates/rx/src/session.rs` l. 1121-1137) et ne se
  sert de `MARGIN` = 2 que pour les sous-ensembles de récupération après un échec (`decode.rs`
  l. 229-243). Le quota FF1 de l'émetteur compte bien K + 2 (`crates/sched/src/fast.rs` l. 424). De
  même, un critère qui compte K + 2 (CU-9) se relit pour toute autre famille (ADR 0017 § 3.3) : ce
  rapport propose le dénominateur commun C·K (CR-6).
- **À l'équipe** : décision A16 (`SDK_ARCHITECTURE.md` § 20) ; forme de l'interface de famille
  complémentaire ; version 2 du segment du magasin si une famille sort de T = 256 ou de 24 bits.
- **NON VÉRIFIÉ** : surcoût de LT, de RLNC creux, des codes en ligne et de Raptor sur une source
  primaire ; licence de Kodo et d'OpenFEC ; API d'accès direct à un symbole des bibliothèques
  Reed-Solomon ; définition publique de Wirehair ; interopérabilité de `raptorq` avec une seconde
  implémentation ; définition exacte du compteur d'échecs FEC de T09.
- **NOT RUN** : toutes les phases E1 à E6.

Lignes de backlog proposées (à reporter par le lot qui tient `docs/backlog.csv`, mot pour mot) :
voir le retour du lot ETU-1. Ce rapport ne modifie pas le backlog.

## 9. Sources (lues le 2026-12-06)

| Source | Adresse | Note |
|---|---|---|
| RFC 6330 | https://www.rfc-editor.org/rfc/rfc6330.txt | c01 |
| RFC 5053 | https://www.rfc-editor.org/rfc/rfc5053.txt | c02 |
| RFC 5510 | https://www.rfc-editor.org/rfc/rfc5510.txt | c03 |
| RFC 5170 | https://www.rfc-editor.org/rfc/rfc5170.txt | c04 |
| RFC 8681 | https://www.rfc-editor.org/rfc/rfc8681.txt | c05 |
| Codes LT (encyclopédie, secondaire) | https://en.wikipedia.org/wiki/Luby_transform_code | c06 |
| Distribution de soliton (encyclopédie, secondaire) | https://en.wikipedia.org/wiki/Soliton_distribution | c06 |
| Codes Raptor (encyclopédie, secondaire) | https://en.wikipedia.org/wiki/Raptor_code | c07 |
| Codes en ligne (encyclopédie, secondaire) | https://en.wikipedia.org/wiki/Online_codes | c07 |
| RLNC creux, résumé | https://arxiv.org/abs/1607.05037 | c08 |
| LRC, résumé USENIX ATC 2012 | https://www.usenix.org/conference/atc12/technical-sessions/presentation/huang | c09 |
| LRC (encyclopédie, secondaire) | https://en.wikipedia.org/wiki/Locally_recoverable_code | c09 |
| Codes produits irréguliers, résumé | https://arxiv.org/abs/1206.2276 | c10 |
| RFC 8681, relue pour l'annexe C.3 et le § 4.1.3 | https://www.rfc-editor.org/rfc/rfc8681.txt | c05 |
| `raptorq`, `reed-solomon-simd`, `reed-solomon-erasure` (registre) | https://crates.io/api/v1/crates/raptorq ; https://crates.io/api/v1/crates/reed-solomon-simd ; https://crates.io/api/v1/crates/reed-solomon-erasure | c11 |
| `reed-solomon-simd` 3.1.0, fiche servie par le registre | https://static.crates.io/readmes/reed-solomon-simd/reed-solomon-simd-3.1.0.html | c11 |
| OpenRQ, Wirehair, Leopard-RS (dépôts ; adresses avec nom de compte tiers, § 8) | https://github.com/openrq-team/OpenRQ ; https://github.com/catid/wirehair ; https://github.com/catid/leopard | c11 |
| Synthèse sur les codes fontaines, résumé | https://arxiv.org/abs/1305.0918 | c12 |
| Codes LDPC à couplage spatial, décodage par fenêtre, résumé | https://arxiv.org/abs/1106.0075 | c13 |

Non lus : articles fondateurs des codes LT (FOCS 2002), Raptor (IEEE Transactions on Information
Theory, 2006), codes en ligne (NYU TR2002-833), codes produits (1954), article « Fountain codes »
(IEE Proceedings - Communications, 2005) ; documentation de Kodo (connexion refusée) ; site d'OpenFEC
(domaine redirigé vers une page de vente). Sources du dépôt : citées à leur place, par fichier et
ligne ou par section.

Écart aux règles de recherche, déclaré : trois recherches bibliographiques ont contenu, en plus de
termes techniques, des noms d'auteurs d'articles publics (codes fontaines, codes produits, codage
creux), et une autre le nom de l'éditeur d'une bibliothèque. Aucune ne contenait le nom du projet,
d'une personne liée à lui ni une donnée du dépôt ; l'écart reste contraire à la règle et est remonté
au propriétaire (§ 8). Les recherches suivantes se font par titre, DOI, numéro arXiv ou termes
techniques seulement (c'est le cas de celle de la note c13).
