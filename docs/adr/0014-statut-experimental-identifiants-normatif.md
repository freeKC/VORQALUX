# ADR 0014 : profils expérimentaux historiques, espace d'identifiants, frontière entre normatif et non normatif

Date : 2026-12-06.

Statut : accepté, **décidé le 2026-12-06 par délégation du propriétaire, révisable par lui**
(consigne du 2026-12-06 : « pas besoin de mes validations, tu fais juste attention, et tu poursuis
en autonomie »). Lot I1-0 de la piste INDUSTRIALISATION, ligne `IND-I1-00` de `docs/backlog.csv`.
Tranche DEC-01, DEC-02 et DEC-03 de `docs/product/INDUSTRIALIZATION_ROADMAP.md` § 9.2 (ligne 1 du
premier lot, § 6.3) et le principe de DEC-27, option (a) (point (d) de cette ligne) ; reprend telle
quelle la décision V1 de l'audit de protocole, déjà retenue le même jour (`STATUS.md`, entrée du lot
I0-bis) ; tranche V4, V6 et le principe de V3. Le format de V3, ainsi que V2 et V5, restent aux lots
`IND-I3-00` et `IND-I1-14` (§ 5 ci-dessous).

Précision du 2026-12-20 (décision du propriétaire, durée de lecture de FF1-H par les récepteurs) :
section « Précision du 2026-12-20 » en fin de document.

Portée : un texte. **Aucun code, aucun format, aucun registre, aucun identifiant n'est modifié.**
Les binaires et le registre de la séance G ne changent pas.

## Contexte

Faits vérifiés dans le code (arbre de travail au commit `79df6c4`, code identique à `61fb4dd` ;
aucun des fichiers de code cités n'y est modifié) et dans l'audit de protocole du lot I0 (`work/i0/audit_protocole.md`, hors dépôt,
§ 2, § 3, § 4 et § 11) :

1. **`0xF1` est à la fois l'identifiant du profil FF1 et sa version** : `pub const VERSION: u8 = 0xF1`
   (`crates/fast/src/ff1/mod.rs` l. 65), écrit à l'octet [0] du bandeau
   (`crates/fast/src/ff1/banner.rs` l. 114) ; toute autre valeur rend le bandeau « étranger »
   (`banner.rs` l. 141-142). P0 n'a aucun identifiant à l'écran : il est reconnu à sa géométrie
   (`crates/phy/src/profile.rs` l. 37-39) ; P0, P1 et FF1 affichent les mêmes marqueurs ArUco
   `DICT_4X4_50` d'identifiants 0 à 3 (`crates/phy/src/aruco.rs` l. 1 et l. 33-34 ;
   `crates/fast/src/ff1/render.rs` l. 11 et l. 181).
2. **La révision FF1-H a changé le format sans changer `0xF1`** : drapeaux des bits 1 à 3 de
   l'octet [1] (`mod.rs` l. 71-95) et cellules étendues à {2, 3, 4, 6, 8, 12}
   (`crates/fast/src/ff1/geometry.rs` l. 49), alors que `research/reports/FF1_L3_format.md` § 2 (l. 49)
   écrit « Changer un élément de cette section change l'octet de version ». Le choix était défendable
   (une session à un type reste identique octet pour octet, § 2.9 du même rapport), mais il n'est
   écrit nulle part comme règle.
3. **Les codes expérimentaux partagent l'espace des codes du produit** : quartet faible de l'octet [7]
   du bandeau ; codes 0 à 3 dans `FF1_CODES` (`crates/softfec/src/code.rs` l. 64-69), codes 4 à 6
   dans `FF1_EXPERIMENTAL_CODES` (l. 91-92), admis seulement avec `Ff1CodeSet::WithExperimental`.
   Le commentaire des l. 83-87 dit qu'« un ADR futur reste libre de leur attribuer d'autres
   paramètres ». Le lot A3 (`REC-A3-01`) doit ajouter des codes de rendement 1/4 et 1/6.
4. **Le registre de la séance G fixe des identifiants de recherche** :
   `research/reports/data/g_seance/registre_G.json` (fichier du lot G0, en cours de gel, modifié et non
   committé à la rédaction) écrit, sous la clé `"program"` des entrées `"G-A"` et `"G-C"` de l'objet
   `"programmes"`, les programmes
   `c2:3x10,c2:0x6` et `c2:3x4,c2:2x3,c4:3x4,c8:0x5` (version committée au commit `79df6c4` :
   l. 56 et l. 283), donc les codes 0, 2 et 3, les cellules 2, 4 et 8, `FLAG_MIXED`, `p = 16` et
   `0xF1`.
5. **Le texte qui fait foi est dispersé** (audit § 2) ; P0 est réimplémentable par un tiers à partir
   du kit, de l'ADR 0006 et des vecteurs (preuve : l'oracle `tools/sim/p0_reference.py`) ; **FF1 ne
   l'est pas** : les matrices LDPC ne se déduisent que du code, la construction décrite
   (`research/lab/docs/CODES.md` § 2.5) ne fixe pas l'ordre exact des tirages, et seule une empreinte de `H`
   est figée (`crates/softfec/tests/vectors/lab_ldpc_ff1_vectors.txt`).
6. Le dépôt source est **public depuis le 2026-12-06** : ces identifiants sont lisibles par des tiers,
   qui pourraient les prendre pour une norme de fait.
7. Invariants (directive du 2026-12-06, § 2) : écran vers caméra exclusivement, aucun canal de retour,
   aucun appairage, aucun acquittement, aucun serveur. Aucun identifiant ne peut donc se négocier :
   le récepteur doit tout savoir de ce qu'il lit.

## Décision

### 1. Statut des profils actuels (DEC-01, décision V1)

| Élément | Statut | Identifiants gelés |
|---|---|---|
| P0 (trame 208 × 112, Haar 4 voies, paquets V1 RS(96,60)) | EXPÉRIMENTAL HISTORIQUE | « VQ » version 1, types 0 à 2 ; marqueurs 0 à 3 ; géométrie |
| P1 (P1-Turbo, BulkV2 ; modulateur seul, ADR 0006 « Écarts ») | EXPÉRIMENTAL HISTORIQUE | « VQ » version 2 |
| FF1 (bandeau, codes 0 à 3, blocs) | EXPÉRIMENTAL HISTORIQUE | `0xF1`, drapeau bit 0, cellules 2 à 4, codes 0 à 3, types de bloc 0 à 2, condition `0xF1` et flux 3 à 5 du générateur |
| FF1-H (sessions à types mêlés, révision H de FF1) | EXPÉRIMENTAL HISTORIQUE (« FF1 expérimental, révision H ») | `0xF1` inchangé, drapeaux bits 1 à 3, cellules 6, 8 et 12, au plus 6 types, `p` ∈ {16, 32, 64} |
| Codes LDPC 4 à 6 | EXPÉRIMENTAUX HISTORIQUES, hors jeu par défaut | 4 = LDPC(16512, 12384), 5 = LDPC(18040, 14432), 6 = LDPC(19776, 16480), construction de `LdpcCode::standard` |
| E3 / EXT_XOR (labo) | EXPÉRIMENTAL HISTORIQUE | « VQ » version 3, type 3 |

Ce statut signifie :

- **gelé** : chaque identifiant garde pour toujours son sens actuel, défini par le code au commit
  qu'un registre ou une capture cite ; il n'est jamais réattribué, même si le profil est retiré ;
- **rejouable** : registres, captures, journaux, vecteurs figés et binaires de séance (dont ceux de la
  séance G) restent valides et se relisent à l'identique ;
- **non standard** : aucun de ces profils n'est normatif, stabilisé, « universel » ni « compatible
  VORQALUX » ; « décidé » dans l'ADR 0012 (codes 0 à 3, `Ff1CodeSet::Decided`) veut dire « jeu par
  défaut des outils et applications de recherche », pas « normatif » ;
- **le futur profil public aura ses propres identifiants** et ne réutilisera jamais `0xF1`, ni
  aucune autre valeur gelée, avec un autre sens.

Reclassement des codes 4 à 6 : ils restent hors du jeu par défaut et **leurs paramètres sont gelés**.
Cet ADR retire la liberté que donnait le commentaire de `code.rs` l. 83-87 : un code de paramètres
différents prend un identifiant neuf (§ 2.2). Leur passage au jeu par défaut, à paramètres
inchangés, reste possible par un ADR, comme l'a été celui du code 3 (ADR 0012, « Décisions après le
lot des hauts rendements »).

Le transport commun (manifeste V1, record, Merkle VQ, paramètres RaptorQ, SHA-256 final) n'est pas
un profil : il n'est pas déclaré expérimental, mais il n'est pas non plus un standard. Son statut est
**provisoire, candidat à la voie normative** (spécification `1.0-draft`, `IND-I5-01`) ; ses
identifiants sont gelés comme les autres.

### 2. Espace d'identifiants (DEC-02, décision V4)

#### 2.1 Inventaire des identifiants déjà consommés

Relevé dans les crates du dépôt (`crates/`, `apps/desktop`). Colonne « Inconnu » : traitement
actuel d'une valeur non listée.

**Sur le fil, transport et enveloppes P0 / P1 / labo**

| Espace | Valeurs consommées | Où | Inconnu |
|---|---|---|---|
| Magie des paquets | `"VQ"` (commune à V1, BulkV2, E3) | `crates/wire/src/header.rs` l. 6 | refus |
| Version des paquets « VQ » (octet 2) | 1 = PacketV1 ; 2 = BulkV2 ; 3 = E3 | `crates/wire/src/v1.rs` l. 35 ; `bulk.rs` l. 24 ; `e3.rs` l. 25 | refus (`header.rs` l. 108-113 ; `e3.rs` l. 50) |
| Type des paquets V1 et BulkV2 (octet 3) | 0 manifeste ; 1 données ; 2 vide | `header.rs` l. 17-32 | refus |
| Type E3 (octet 3) | 3 = `TYPE_EXT_XOR` | `e3.rs` l. 26 | refus (`e3.rs` l. 56-58) |
| Drapeaux et réservés de V1 | octet 21 = 0 ; octets 22-23 = 0 | `v1.rs` l. 14-15 et l. 127 | refus (`v1.rs` l. 183-185) |
| Numéro de bloc (chunk) | `0xFFFFFFFF` (`NO_BLOCK`) = paquets manifeste et vide ; repris par FF1 : bloc de type 1 « manifeste seul » | `header.rs` l. 9 ; FF1 : `crates/sched/src/fast.rs` l. 1374-1380, `crates/rx/src/ff1.rs` l. 290 | FF1 : bloc de type 0 portant `0xFFFFFFFF`, ou chunk au-delà du nombre de chunks connu, refusé `Chunk` (`rx/src/ff1.rs` l. 292-295) |
| Magie du manifeste | `"VORQALUX"` | `crates/wire/src/manifest.rs` l. 38 | refus (l. 123) |
| Version du manifeste (octet 8) | 1 | `manifest.rs` l. 39 | refus (l. 126) |
| Algorithme FEC du manifeste (octet 9) | 1 = RaptorQ | `manifest.rs` l. 41 | refus (l. 132) |
| Taille de chunk, de symbole | 262 144 ; 256 | `manifest.rs` l. 35-36 | refus |
| Nombre de chunks | au plus `0xFFFFFFFE` ; l'index `0xFFFFFFFE` n'est donc jamais un chunk valide | `manifest.rs` l. 44 | refus |

**Séparation de domaines (constantes de format)**

| Usage | Valeur | Où |
|---|---|---|
| Merkle VQ : feuille, parent, bourrage | `0x00`, `0x01`, `0x02` | `crates/content/src/merkle.rs` l. 16-18 |
| `blob_id` | `"VQ3-BLOB\0"` | `crates/content/src/lib.rs` l. 47 |
| Catalogue D1 (pas sur le fil) | magie `"VQD1"` ; domaine `"VQ3-CATALOG\0"` | `crates/content/src/d1.rs` l. 24 et l. 30 |
| R1-S | `"VQ-R1S-AFFINE-v1"` | `crates/sched/src/policy.rs` l. 659 |
| R2-Stripe (E3) | `"VQ-R2-STRIPE-v1"` | `crates/wire/src/e3.rs` l. 105 |
| Brouillage des blocs LDPC | `0x5346_4543_5343_5231` | `crates/softfec/src/block.rs` l. 32 |
| Graine canonique des codes LDPC | `0x4C44_5043_0000_0001` (combinée à `n` et `k`) | `crates/softfec/src/code.rs` l. 202 |

**À l'écran, P0, P1 et FF1 / FF1-H**

| Espace | Valeurs consommées | Où | Inconnu |
|---|---|---|---|
| Marqueurs | ArUco `DICT_4X4_50`, identifiants 0 à 3 (P0, P1 et FF1) | `aruco.rs` l. 1, l. 33-34 ; `render.rs` l. 181 | sans objet |
| Octet [0] du bandeau (codage RS(32, 24) + CRC32C) | `0x01` = lab-frame v1, retiré (captures v1 « étrangères », `research/lab/docs/FORMAT.md` l. 15-17) ; `0x02` = lab-frame v2 ; `0xF1` = FF1 et FF1-H | `crates/fast/src/header.rs` l. 21 ; `research/lab/crates/vq-lab-core/src/layout.rs` l. 23 ; `ff1/mod.rs` l. 65 | bandeau « étranger », ignoré (`banner.rs` l. 141-142) |
| Octet [1], drapeaux FF1 | bit 0 = mire (`0x01`) ; bit 1 = types mêlés (`0x02`) ; bits 2-3 = `v`, `p = 16 · 2^v`, `v` ∈ {0, 1, 2}, `v = 3` refusé | `ff1/mod.rs` l. 67, 71, 74, 83-95 | bits 4 à 7 : refus `ReservedFlags` (`mod.rs` l. 79 ; `banner.rs` l. 144-145) |
| Octet [7], quartet fort : cellule | valeur = pixels : 2, 3, 4, 6, 8, 12 | `geometry.rs` l. 49 ; `ff1/program.rs` l. 40 ; lecture `banner.rs` l. 151 | refus `CellPx` (`geometry.rs` l. 154-155) |
| Octet [7], quartet faible : code | 0 à 3 (jeu par défaut) ; 4 à 6 (expérimentaux) | `softfec/src/code.rs` l. 64-69 et l. 91-92 | 7 à 15, et 4 à 6 hors `WithExperimental` : refus `FormatError::Code` (`geometry.rs` l. 150) |
| Programme FF1-H | au plus 6 types ; `p` ∈ {16, 32, 64} | `program.rs` l. 32-34 | refus |
| Générateur : condition (champ `u16` de la clé, avec la graine, l'état et le flux) | FF1 : `0xF1` ; labo : indices de condition 0 à (nombre de conditions de la campagne − 1) | `ff1/mod.rs` l. 122 et l. 151 ; labo : `research/lab/crates/vq-lab-core/src/prng.rs` l. 53-57, `research/lab/docs/FORMAT.md` l. 76 et l. 157 | sans objet (la graine sépare aussi : étiquette de session pour FF1, graine de campagne pour le labo) |
| Générateur : flux | 1 = données (labo) ; 2 = charge codée (labo) ; 3 = pilotes ; 4 = bourrage ; 5 = mire ; ≥ 16 = greffons du labo | flux 1 : `crates/fast/src/labgen.rs` l. 6 ; flux 2 : `research/lab/docs/FORMAT.md` l. 81-82 ; flux 3 : `labgen.rs` l. 13 ; flux 4 et 5 : `ff1/mod.rs` l. 126-128 ; ≥ 16 : `FORMAT.md` l. 81-82 | sans objet |
| Type de bloc FF1 (octet [0] de l'en-tête de 8 octets) | 0 données ; 1 manifeste et données ; 2 bourrage | `crates/fast/src/ff1/packet.rs` l. 44-59 | `PacketError::Kind` (l. 142) : bloc refusé et compté (`refused_kind`), les autres blocs sont traités (`crates/rx/src/ff1.rs` l. 228-240 et l. 275) |
| Champ chunk d'un bloc FF1 de type 2 en mode mire | compteur d'état, pas un numéro de chunk | `ff1/packet.rs` l. 12-14 ; `ff1/mod.rs` l. 174-176 | sans objet (le transport ignore le type 2) |
| Étiquette de session FF1 (octets [12..20] du bandeau) | étiquette nulle réservée à la mire | `ff1/mod.rs` l. 66 ; `banner.rs` l. 14 | session de fichier à étiquette nulle : blocs refusés `NoTag` (`rx/src/ff1.rs` l. 266-267) ; mire à étiquette non nulle : bandeau refusé `MireWithTag` (`banner.rs` l. 164) |

**Hors protocole (implémentation, jamais normatif)** : magies des fichiers de reprise et de stockage
`"VQRXLOG1"` (`crates/rx/src/commits.rs` l. 41), `"VQRXSEG1"` (`crates/rx/src/store.rs` l. 71),
`"VQSCHED1"` (`crates/sched/src/policy.rs` l. 495), `"VQTXST01"` (`crates/sched/src/session.rs`
l. 244), `"VQFCST02"` et `"VQFCSM01"` (`crates/sched/src/fast.rs` l. 106 et l. 109) ; journal
d'émission `"vorqalux-ff1-txlog-1"` (`apps/desktop/src/fast_log.rs` l. 39) ; `ABI_VERSION = 2`
(`crates/ffi/src/lib.rs` l. 39) et codes de retour négatifs de `crates/ffi` (par exemple
`crates/ffi/src/session/frame.rs` l. 16, `session/fast/mod.rs` l. 78) ; syntaxe de programme
`c<cellule>:<code>x<nombre>` (`program.rs` l. 113 et l. 215-216) ; base des ESI de rattrapage
`2²³` (`crates/sched/src/fast.rs` l. 101), qui est une politique d'émetteur (§ 3.2).

Limites du relevé : les identifiants propres au labo (`research/lab/`, conditions de campagne, drapeaux de
lab-frame) ne sont relevés que là où ils partagent un espace avec FF1 (octet [0] du bandeau,
condition et flux du générateur) ; le code Kotlin de `apps/android` n'est pas
relevé ; rien n'a été compilé ni exécuté pour ce relevé.

#### 2.2 Règle d'attribution

Règles générales :

- **G1. Une valeur consommée n'est jamais réattribuée.** Un identifiant retiré est « retiré », jamais
  « libre ».
- **G2. Le profil public n'emprunte aucun espace propre à un profil expérimental** (drapeaux de
  l'octet [1], quartets de l'octet [7], types de bloc FF1, étiquette et champ chunk des blocs FF1
  au-delà de leur sens actuel). Il aura un en-tête commun à l'écran (DEC-27, `IND-I3-00`) et ses
  registres (§ 2.3). Dans ces espaces, toute valeur libre est donc expérimentale ou d'usage privé.
  La famille des paquets « VQ » (magie, versions, types) et le manifeste ne sont pas propres à un
  profil : ils sont partagés avec le transport commun, provisoire et candidat à la voie normative
  (§ 1), et leurs plages réservent donc une part à la voie normative (tableau ci-dessous).
- **G3. Tout changement incompatible d'un format prend un identifiant neuf.** La règle de
  `FF1_L3_format.md` § 2 est rétablie pour l'avenir ; FF1-H garde `0xF1` (pas d'effet rétroactif).
- **G4. `0x00` et `0xFF` sont interdits pour tout nouvel octet de version, de profil ou
  d'algorithme** : un tampon nul ou saturé ne doit jamais désigner un format.
- **G5. Une valeur d'usage privé** sert aux essais locaux ; elle n'apparaît jamais dans un registre
  de séance, un vecteur figé, une capture publiée ni une publication.

Plages par espace (« dans l'ordre » : la plus petite valeur libre d'abord) :

| Espace | Gelé (historique) | Expérimental | Réservé à la voie normative | Usage privé | Interdit |
|---|---|---|---|---|---|
| Octet [0] du bandeau | `0x01` (lab-frame v1, retiré), `0x02` (lab-frame v2), `0xF1` | `0xF2` à `0xFE`, dans l'ordre, commune à la famille FF (nouvelle révision incompatible) et aux futures versions de lab-frame (`FORMAT.md` l. 12-13 impose une version neuve à tout changement d'un élément normatif du labo) | `0x03` à `0xEF`, attribuables par la seule spécification de l'en-tête commun si elle reprend ce codage | `0xF0` | `0x00`, `0xFF` |
| Octet [1], drapeaux FF1 | bits 0 à 3, `v = 3` gardé refusé | bits 4 à 7, dans l'ordre ; chacun fait refuser la session par les récepteurs actuels | aucune | aucune | aucune |
| Quartet de cellule | 2, 3, 4, 6, 8, 12 | 5, 7, 9, 10, 11 au sens littéral (pixels) ; 13 et 14 par table, dans l'ordre (16 px est cité comme représentable par l'ADR 0012, révision FF1-H § 1.1, sans être prévu ; aucune valeur ne lui est réservée) | aucune | 15 | 0, 1 (sous `MIN_CELL_PX = 2`, `geometry.rs` l. 44) |
| Quartet de code | 0 à 3 ; 4 à 6 | 7 à 14, dans l'ordre (le lot A3 prend 7 puis 8) ; à épuisement, une nouvelle révision (octet [0]) | aucune | 15 | aucune |
| Type de bloc FF1 | 0, 1, 2 | 3 à `0xEF`, dans l'ordre | aucune | `0xF0` à `0xFE` | `0xFF` |
| Version des paquets « VQ » | 1, 2, 3 | `0xF0` à `0xFE`, dans l'ordre | 4 à `0xEF` (unité de transport unique, si elle garde la magie « VQ ») | aucune | `0x00`, `0xFF` |
| Type des paquets « VQ » (octet 3, lu sous sa version) | 0 à 2 sous les versions 1 et 2 ; 3 sous la version 3 | aucun type neuf sous les versions 1 à 3 (G3) ; une version expérimentale définit ses types dans son ADR | une version normative définit ses types dans sa spécification | aucune | aucune |
| Version du manifeste | 1 | `0xF0` à `0xFE`, dans l'ordre (dont les prototypes de l'esquisse du manifeste V2, `IND-I1-14`, tant que la spécification n'existe pas) | 2 à `0xEF` (2 réservée, non attribuée, au manifeste V2 s'il garde la magie ; inscrite seulement par la voie normative) | aucune | `0x00`, `0xFF` |
| Algorithme FEC du manifeste | 1 = RaptorQ | `0xF0` à `0xFE` | 2 à `0xEF` (fontaine de remplacement, DEC-28) | aucune | `0x00`, `0xFF` |
| Index de chunk spécial (champ chunk des paquets V1 et BulkV2 et des blocs FF1 de types 0 et 1 ; le type 2 en mode mire y porte un compteur, hors de cette règle) | `0xFFFFFFFF` (manifeste et vide ; « manifeste seul » en FF1) | aucune | `0xFFFFFFFE` (une piste pour transporter un manifeste V2, audit § 4.2 point 5 ; réservé, non attribué, inscrit seulement par la voie normative) | aucune | aucune |
| Condition du générateur (`u16`) | `0xF1` (FF1) ; 0 à `0xEF` : indices de condition du labo | `0xF2` à `0xFFFF`, dans l'ordre, attribuée par l'ADR du profil ; une campagne du labo ne doit pas dépasser `0xF0` conditions (indices 0 à `0xEF`), règle écrite ici et non vérifiée par le code du labo | aucune | `0xF0` | aucune |
| Flux du générateur | 1 à 5 ; ≥ 16 greffons du labo | 6 à 15, dans l'ordre | aucune | aucune | aucune |
| Chaînes et constantes de domaine | celles du § 2.1 | toute chaîne neuve, distincte, suffixée d'une version | préfixe choisi par la spécification, distinct des préfixes `VQ-` et `VQ3-` | aucune | toute réutilisation |
| Marqueurs ArUco 0 à 3 | servent à la géométrie de P0, P1 et FF1 | un nouveau format peut les réutiliser pour la géométrie | ils ne doivent pas servir à identifier un profil | aucune | aucune |

Une plage « expérimentale » ne devient jamais normative telle quelle : un identifiant expérimental
qui réussit est réattribué dans un registre normatif sous une valeur neuve (`OPEN_SOURCE_STRATEGY.md`
§ 8.3).

DEC-02, option (a), est retenue sous cette forme : l'espace séparé est celui du futur en-tête commun
et de ses registres, puisque tous les espaces propres à FF1 sont expérimentaux (G2) ; c'est pourquoi
les codes neufs restent dans le même quartet que les codes 0 à 6, sans plage stable. Les registres à
quatre plages (stable, provisoire, expérimentale, usage privé) naîtront avec `spec/registries/`
(§ 2.3).

#### 2.3 Qui attribue, où cela s'écrit

- **Valeur expérimentale** : le lot qui en a besoin l'attribue dans son ADR (ou dans une section
  « Précisions » de l'ADR du profil), en prenant la plus petite valeur libre de la plage, dans le même
  commit que le code qui l'utilise. Tant que le registre public n'existe pas, **les tableaux du § 2 de
  cet ADR font office de registre** : le lot ajoute une ligne à la section « Attributions
  postérieures » ci-dessous, sans jamais modifier une ligne existante. Deux lots en parallèle : le
  premier committé garde la valeur, l'autre prend la suivante.
- **Valeur normative** : seulement par la voie normative (proposition écrite, `OPEN_SOURCE_STRATEGY.md`
  § 8.2), dans les registres publics `spec/registries/` (§ 8.3, quatre plages : stable, provisoire,
  expérimentale, usage privé), créés par la spécification (`IND-I5-01`, puis `IND-I8-01`). À leur
  création, ils reprennent l'inventaire du § 2.1 avec la mention « expérimental historique ».
- **Usage privé** : aucune attribution.

### 3. Frontière entre normatif et non normatif (DEC-03, décision V6 de l'audit)

#### 3.1 Ce qui fera foi dans la future spécification publique

- les **formats** sur le fil et à l'écran : disposition des octets, ordre des octets et des bits
  (exceptions regroupées), identifiants et leurs plages, bornes de validité ;
- la **fonction ESI → symbole** (RaptorQ, paramètres du manifeste), le manifeste, le record, le
  Merkle, le SHA-256 final, l'identité des contenus ;
- les **codes correcteurs avec leurs données complètes** : un code dont la matrice n'est publiée ni
  comme données ni par une construction entièrement déterminée ne peut pas être normatif ;
- les **comportements obligatoires du récepteur** : refuser proprement ce qui doit l'être (champ
  critique inconnu, format invalide, taille excessive) ; ne publier un fichier qu'après la
  vérification du SHA-256 ; ne jamais traiter le nom comme un chemin ; n'allouer selon aucune longueur
  non validée ; ne rien exécuter ;
- les **limites de protocole** : minimums qu'un émetteur conforme garantit, maximums qu'un récepteur
  conforme peut refuser au-delà ;
- les **vecteurs de conformité**, positifs et négatifs (niveaux N1 à N5 de
  `docs/product/INTEROPERABILITY_PLAN.md` § 2) ;
- les **invariants** : aucune disposition normative ne peut exiger un canal de retour, un appairage,
  un acquittement, une négociation ni un serveur.

Principe pour tout **futur** format normatif (DEC-27, option (a)) : chaque drapeau, type ou extension
est déclaré **critique** (inconnu : refus propre) ou **ignorable** (inconnu : ignoré, sans effet sur
le décodage) ; un type de bloc inconnu est ignoré et l'état poursuivi. Le format de l'en-tête commun
relève de `IND-I3-00`, pas de cet ADR.

#### 3.2 Ce qui n'est qu'informatif ou relève de l'implémentation

Ordonnancement et carrousels, allocation des ESI (dont la base `2²³` du rattrapage FF1 et la plage
`0x800000` prévue pour P1 par `DOSSIER.md` § 4.5), choix et disposition des programmes (G-A, G-C,
P-A, P-C), amorçage (balayage de ± 4,5 %, énumération des écrans), égaliseurs, décodeurs (IntMinSum,
nombre d'itérations, lots), limites internes du récepteur (états ouverts, mémoire de π), formats de
stockage et de reprise, journaux, API et ABI, réglages de laboratoire, rapports, et **toute
performance** (toujours étiquetée MESURE, REJEU, SIMULATION, CALCUL, TEST, HYPOTHÈSE ou NOT RUN, jamais
normative). Les comportements de produit utiles mais non nécessaires à l'interopérabilité (états du
récepteur, synchronisation sur disque) sont au plus DEVRAIT. Un récepteur est conforme par ses
**résultats** (octets reconstruits, refus attendus), quel que soit son algorithme.

#### 3.3 Ce qui fait foi aujourd'hui, format par format

| Format | Fait foi aujourd'hui | Tiers |
|---|---|---|
| Paquet V1, manifeste V1, record, Merkle, paramètres RaptorQ | `DOSSIER.md` § 5 à § 7 et `docs/spec/fixtures/v1.json` (le kit prime : `docs/ARCHITECTURE.md` l. 6 ; `RECHERCHE_V3.md` § 1) | oui (RaptorQ : aucune interopérabilité vérifiée avec une seconde implémentation, `IND-I5-05`) |
| Trame P0 | `DOSSIER.md` § 4.1 à § 4.3, complété par l'ADR 0006 ; vecteur `tools/sim/fixtures/p0_canvas.json` | oui |
| BulkV2, trame P1 | `DOSSIER.md` § 4.5 (« proposition normative P1 à tester avant gel », l. 92) ; ADR 0006 | partiel |
| E3 | `RECHERCHE_V2.md` § 4.3 et `docs/spec/fixtures/research_v2.json` | oui (labo) |
| `blob_id`, catalogue D1 (pas sur le fil) | `RECHERCHE_V3.md` § 3 et `docs/spec/fixtures/research_v3.json` | oui |
| FF1, FF1-H, codes 0 à 6 | **le code au commit cité par le registre ou la capture** (`crates/fast/src/ff1/`, `crates/softfec/`, implémentation de référence désignée par `FF1_L3_format.md` § 2, l. 47) ; puis, comme descriptions, `FF1_L3_format.md` § 2, l'ADR 0012 (D1 à D5, révision FF1-H), `research/lab/docs/FORMAT.md`, `crates/softfec/src/block.rs` l. 3-24 ; vecteurs `crates/fast/tests/vectors/ff1_golden_vectors.txt` et `crates/softfec/tests/vectors/` (empreintes seulement) | **non** : matrices dans le code seulement |

Pour un profil expérimental historique, c'est donc le comportement du code qui fait foi, pas un
texte : c'est ce qui rend les captures rejouables. Le statut de texte normatif ne s'acquiert que par
la voie normative.

#### 3.4 Mots DOIT, DEVRAIT, PEUT

Sens de BCP 14 (RFC 2119, RFC 8174), cohérent avec `DOSSIER.md` l. 7 (« Les termes DOIT, DEVRAIT et
PEUT distinguent obligation, préférence et option ») : **DOIT** / **NE DOIT PAS** = exigence de
conformité ; **DEVRAIT** / **NE DEVRAIT PAS** = recommandation dont on ne s'écarte qu'après en avoir
pesé les implications ; **PEUT** = option. Décision propre à cet ADR, au-delà de BCP 14 : dans la
future spécification et dans les documents du projet, tout écart à un DEVRAIT est justifié par
écrit. Ces mots n'ont de force normative qu'en capitales, et seulement
dans une partie déclarée normative. Dans les annexes des profils expérimentaux, ils décrivent le
comportement historique sans créer d'obligation de conformité. La spécification anglaise emploiera
MUST, SHOULD, MAY ; le choix de la langue qui fait foi reste au propriétaire (DEC-41).

### 4. Conséquences

**Interdit dès maintenant** :

- réutiliser un identifiant gelé du § 2.1 avec un autre sens, y compris donner d'autres paramètres
  aux codes 4 à 6 ;
- changer de façon incompatible un format sans identifiant neuf (G3) ;
- présenter P0, P1, FF1, FF1-H ou l'un de leurs codes comme un standard, un profil normatif,
  « universel » ou « compatible VORQALUX » ; tout texte public les dit **expérimentaux** ;
- présenter un débit d'émission (débit de diffusion, champs `emitted_*`, débit brut CALCUL) comme un
  débit de réception (débit utile vérifié par SHA-256), un décodage hors ligne comme du temps réel,
  ou un REJEU, une SIMULATION ou un TEST comme une MESURE (DEC-23, DEC-37) ;
- émettre en dehors d'un essai local une valeur d'usage privé (G5).

**Ne change pas** : aucun code, aucun format, aucun registre, aucun identifiant ; les binaires et le
registre de la séance G (`registre_G.json` est étiqueté par cet ADR, pas modifié) ; les vecteurs
figés ; le kit ; l'ADR 0012. Le commentaire de `crates/softfec/src/code.rs` l. 83-87, devenu
inexact, reste en l'état jusqu'à un commit dédié d'un lot qui touche `crates/softfec`.

**Travaux ouverts** (lignes de `docs/backlog.csv`) :

| Ligne | Ce que cet ADR lui apporte |
|---|---|
| `REC-A3-01` | nouveaux codes pris dans la plage 7 à 14, dans l'ordre, inscrits en « Attributions postérieures » |
| `IND-I1-14` | l'esquisse du manifeste V2 prototype avec des valeurs expérimentales (version de manifeste dans `0xF0` à `0xFE`) ; la version 2 et l'index `0xFFFFFFFE` restent réservés, non attribués, jusqu'à leur inscription par la voie normative |
| `IND-I3-00` | en-tête commun : plage `0x03` à `0xEF` de l'octet [0] si le codage du bandeau est repris ; principe critique / ignorable |
| `IND-I2-01` | expression de la durée d'état en temps (point (e) de la ligne 1 du premier lot), non tranchée ici |
| `IND-I5-01` | spécification `1.0-draft` : Partie I selon § 3.1, profils historiques en annexes non normatives, création de `spec/registries/` à partir du § 2.1 |
| `IND-I5-05` | interopérabilité RaptorQ avant que le § 7 du DOSSIER passe dans la voie normative |
| `IND-I5-04` | fuzzing des parseurs dont les refus sont listés au § 2.1 |
| `IND-I8-01`, `IND-I8-03` | identifiants publics du profil universel ; matrices LDPC publiées comme données |
| `REC-PU-01` | critères du profil universel (DEC-04), traités par l'ADR 0015 du même lot, hors de cet ADR |
| `IND-I1-00` (suite) | mettre à jour `INDUSTRIALIZATION_ROADMAP.md` § 4 (l. 195), § 5.1 (l. 216) et § 9.2 (l. 459), qui disent encore DEC-01 à DEC-03 ouvertes : elles sont tranchées par cet ADR |

### 5. Décisions qui restent OUVERTES

- **Réservées au propriétaire** : usage de la mention « compatible VORQALUX » et marque (DEC-43,
  IP12) ; bas d'échelle visé par le profil universel (critères DEC-04) ; second récepteur physique
  (DEC-09) ; langue qui fait foi pour la spécification (DEC-41) ; gouvernance des registres après
  publication (DEC-43).
- **Aux lots qui les portent** : format de l'en-tête commun, identifiant de profil distinct de la
  révision et format des drapeaux critiques ou ignorables (V2 et format de V3 de l'audit, dont cet
  ADR ne tranche que le principe, § 3.1 ; `IND-I3-00`) ; manifeste V2 (V5 ; `IND-I1-14`) ; unité de
  transport unique ; expression de la durée d'état en temps (point (e) de la ligne 1 du premier lot,
  non traité ici ; `IND-I2-01`, « durée d'état en temps »).

## Alternatives écartées

- **Promouvoir FF1 comme profil normatif** (DEC-01, option (b)) : non réimplémentable par un tiers
  (matrices), temps réel sur le téléphone NOT RUN, `0xF1` à double rôle, format déjà modifié sans
  changement d'identifiant.
- **Changer maintenant les identifiants de FF1-H** (par exemple `0xF2` pour les sessions mêlées) :
  casserait le rejeu des captures et les binaires de la séance G, et changerait un format (règle E2
  de la feuille de route).
- **Réserver dans FF1 une plage stabilisable (codes 0 à 7) et une plage expérimentale (codes 8 à
  15)** (exemple donné par l'audit en V4 : codes 8-15 « jamais stabilisés ») ou un espace unique
  avec une plage réservée (DEC-02, option (b)) : FF1 étant entièrement expérimental (G2), une plage
  stabilisable y serait une fausse promesse ; l'attribution expérimentale commence donc à 7, et la
  séparation passe par le futur en-tête commun (§ 2.2).
- **Tout rendre normatif, comme l'ordre P0 du `DOSSIER.md` § 7.1** (DEC-03, option (b)) : bride la
  recherche (carrousels, quotas par type) sans gain d'interopérabilité, puisque le récepteur ne
  dépend pas de l'ordre.
- **Créer dès maintenant un fichier de registre** : la spécification n'existe pas et ce lot ne crée
  aucun registre (critère d'acceptation de `IND-I1-00`) ; les tableaux de cet ADR en tiennent lieu.
- **Ne rien décider** (option (c) de DEC-01 à DEC-03) : le gel du registre de la séance G et le lot
  A3 feraient d'identifiants de recherche une norme de fait.

## Attributions postérieures

Aucune au 2026-12-06. Format d'une ligne : date ; espace ; valeur ; sens ; ADR et commit ; lot.

Première attribution le 2026-12-30, pour le profil universel **candidat** (ADR 0023, § 5 ; ni qualifié, ni gelé, ni normatif). Toutes
ces valeurs sont d'essai ou propres à ce candidat ; aucune valeur normative n'est attribuée, et `0x03` (octet 0) comme `0x01` (profil)
restent seulement proposées. Commit : celui qui ajoute ces lignes et `crates/vq-ff1/src/universal/`.

| Date | Espace | Valeur | Sens | ADR | Lot |
|---|---|---|---|---|---|
| 2026-12-30 | octet [0] du bandeau, plage expérimentale | `0xF2` | version de l'en-tête commun, valeur d'essai | 0023, § 5 | `IND-I3-00` |
| 2026-12-30 | identifiant de profil (octet [1] de l'en-tête commun ; espace nouveau, plage expérimentale `0xC0` à `0xDF`) | `0xC0` | profil universel, révision 1, candidat ; valeur d'essai | 0023, § 5 | `IND-I3-00` |
| 2026-12-30 | numéro de type du profil `0xC0` (espace nouveau) | `0x01`, `0x02`, `0x03`, `0x10`, `0x11`, `0x12` | `c2:3`, `c2:2`, `c4:3`, `c6:0`, `c4:0`, `c8:0` | 0023, § 5 | `IND-I3-00` |
| 2026-12-30 | sorte de bloc du profil `0xC0` (espace nouveau) | 0, 1, 2 | données ; manifeste et données ; bourrage | 0023, § 5 | `IND-I3-00` |
| 2026-12-30 | constantes de domaine | `UP01GEN1`, `UP01SCR1`, `UP01PRM1` (entiers de 64 bits) | générateur, brouillage des blocs, permutation du candidat | 0023, § 5 | `IND-I3-00` |

La constante `UP01GEN1` prend la place de la condition `0xF1` dans la clé du générateur, mais sur 64 bits : elle n'est pas une valeur de
l'espace « Condition du générateur (`u16`) », dont `0xF2` reste la plus petite valeur libre. Prochaines valeurs libres : `0xF3` à
l'octet [0], `0xC1` comme profil.

## Précision du 2026-12-20 : durée de lecture de FF1-H par les récepteurs

Décision du propriétaire du 2026-12-20, à la demande d'une application qui embarque VORQALUX. Les
décisions ci-dessus ne sont pas réécrites : FF1-H reste EXPÉRIMENTAL HISTORIQUE, gelé et rejouable
(§ 1), et le futur profil public aura ses propres identifiants.

- Engagement : les récepteurs VORQALUX (applications et bibliothèques de réception) liront encore
  FF1-H pendant douze mois après la sortie du profil public.
- Ce que l'engagement ne couvre pas : l'émission (rien n'est promis sur la durée pendant laquelle
  les émetteurs produiront FF1-H) ; la date de sortie du profil public, qui n'est pas fixée ; les
  autres profils du tableau du § 1, pour lesquels rien ne change.
- Identifiant du profil et de sa révision dans la sortie de `vqrx_engine_info_json` et de
  `vqtx_engine_info_json` (aujourd'hui `"profiles": ["FF1"]`, sans révision) : prévu avec l'ABI C
  3.1, pas fait. Fait le 2026-12-21 avec l'ABI C 3.1 (`IND-I1-35`, précision du 2026-12-21 de
  l'ADR 0018) : champ `profile_details`, `[{"id": "FF1", "revision": "H", "banner_version": 241}]`
  (241 = `0xF1`), à côté de `profiles`, inchangé ; aucun identifiant n'est changé ni attribué.
