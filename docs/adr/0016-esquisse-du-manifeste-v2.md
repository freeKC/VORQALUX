# ADR 0016 : esquisse du manifeste V2 (longueur variable, extensions critiques ou ignorables, identité à domaine séparé)

Date : 2026-12-06.

Statut : accepté **comme esquisse**, **décidé le 2026-12-06 par délégation du propriétaire,
révisable par lui** (consigne du 2026-12-06 : « pas besoin de mes validations, tu fais juste
attention, et tu poursuis en autonomie »). Lot I1-1 de la piste INDUSTRIALISATION, ligne
`IND-I1-14` de `docs/backlog.csv`. Tranche la première moitié de DEC-21 (esquisse du manifeste V2),
option (a) (« esquisse avant de figer l'API 0.x de `vorqalux-tx`, format définitif dans la
spécification », `docs/product/INDUSTRIALIZATION_ROADMAP.md` § 9.3) ; l'unité de transport unique,
seconde moitié de DEC-21, reste ouverte (§ 9). Pour les réservations, tranche DEC-31, option (a)
(« extensions réservées dans DEC-21, implémentation ensuite », § 9.4). Reprend la décision V5 et les
§ 4.2, § 5.2 et § 7 de l'audit de protocole du lot I0 (`work/i0/audit_protocole.md`, hors dépôt).
Respecte l'ADR 0014 (statut expérimental, espace d'identifiants, règles G1 à G5).

Révision du 2026-12-06 (lot ARB-1) : l'esquisse porte l'identification explicite de la famille de
reconstruction demandée par l'arbitrage du propriétaire (arbitrage § 6 et § 8,
`docs/DIRECTIVE_2026-12-06_arbitrage_profil_universel.md`) selon l'ADR 0017 § 3 ; parties
touchées : Contexte § 2, E1, E11, § 2.1 (octet 9), § 2.6, § 5 point 1, § 7, § 9 et travaux
ouverts. Ces ajouts sont précisés par délégation, révisables par le propriétaire. Dans l'exemple
du § 6, seul le libellé de l'octet 9 change ; ses octets et ses résultats sont inchangés
(recalculés en Python le 2026-12-06, CALCUL).

Révision du 2026-12-06 (lot ARB-2, contradiction résiduelle documentée dans
`docs/product/README.md` § 4.6) : « récepteurs V1 publiés » devient « récepteurs V1 existants »
(E6 et § 4), aucun binaire n'étant publié ; le sens technique (échec N4 attendu des récepteurs V1)
est inchangé.

Portée : un texte. **Aucun code, aucun format en service, aucun registre, aucun identifiant n'est
modifié ni attribué.** Le manifeste V1 reste le seul manifeste émis et reçu. Le critère
d'acceptation de `IND-I1-14` (« Esquisse relue ») demande une relecture qui n'a pas encore eu lieu.

## Contexte

Faits vérifiés dans le code au commit `6974fe6`, sauf mention contraire. Aucun des fichiers de code
cités n'est modifié dans l'arbre de travail à la rédaction ; les documents de `docs/product/`, en
cours de modification par d'autres tâches du lot, sont cités par identifiant (DEC, DEP, A, critère
N4) et sans numéro de ligne, sauf `PUBLIC_API_DESIGN.md`, inchangé.

### 1. Le manifeste V1 tel que le code le définit

1. **256 octets fixes**, disposition écrite en tête de `crates/wire/src/manifest.rs` (l. 3-17) :
   magie `"VORQALUX"` (0-7), version 1 (8), FEC 1 = RaptorQ (9), réservé nul (10-11), taille S
   (12-19), taille de chunk 262 144 (20-23), T = 256 (24-25), C = max(1, ceil(S/262 144)) (26-29),
   SHA-256 du fichier (30-61), racine Merkle VQ (62-93), longueur du nom N (94-95), nom NFC UTF-8
   complété de zéros (96-223), réservé nul (224-255). Constantes : l. 35-46 (`LEN = 256`,
   `MAX_NAME_LEN = 128`, `MAX_CHUNK_COUNT = 0xffff_fffe`).
2. **Parseur strict, tout inconnu est refusé** : magie (l. 123-125), version différente de 1
   (l. 126-131, `WireError::Version`), FEC différent de 1 (l. 132-134), réservés non nuls (l. 135-137
   et l. 165-167), taille de chunk et T (l. 139-146), C incohérent avec S (l. 147-154), nom trop long,
   bourrage non nul, nom non UTF-8 ou non NFC ou contenant NUL (l. 157-169, l. 246-257). Un manifeste
   accepté se resérialise octet pour octet (l. 120-121) : l'encodage est canonique.
3. **Identité** : `manifest_id = SHA-256` des 256 octets, sans préfixe de domaine (l. 188-194) ;
   `manifest_tag` = 8 premiers octets de `manifest_id` (l. 196-202 ; `DOSSIER.md` § 5, l. 105). Le
   manifeste ne dépend que de S, du SHA-256, de la racine Merkle et du nom
   (`crates/sched/src/session.rs` l. 365-370) : deux émetteurs du même fichier sous le même nom
   produisent le même identifiant, ce qui permet la reprise devant un autre écran (`DOSSIER.md` § 6,
   l. 121). L'identité sert aussi de graine à l'ordonnancement (`session.rs` l. 384-385) et, par
   l'étiquette, au bandeau FF1 (`crates/fast/src/ff1/banner.rs` l. 14 et l. 121).
4. **La taille de 256 octets est celle de l'unité de transport de chaque cadrage** :
   - paquets V1 de P0 : le manifeste voyage en 8 fragments de 32 octets
     (`crates/wire/src/v1.rs` l. 39-40 et l. 43-55 ; découpe à l'émission :
     `crates/sched/src/session.rs` l. 520-525) ; un paquet de type manifeste porte obligatoirement
     `block = 0xFFFFFFFF` et `ESI = 0` (`crates/wire/src/header.rs` l. 54-61) ;
   - BulkV2 de P1 : un paquet porte les 256 octets d'un coup (`crates/wire/src/bulk.rs` l. 27, champ
     `payload: [u8; 256]` l. 20, constructeur l. 34-41) ;
   - FF1 : la case 0 d'un bloc de type 1 porte le manifeste (`crates/fast/src/ff1/packet.rs`
     l. 10-11, l. 245-249 ; émission : `crates/sched/src/fast.rs` l. 1362-1380).
5. **Le type `[u8; 256]` est inscrit dans les interfaces** : `Receiver::ingest_manifest(tag, &[u8;
   256])` (`crates/rx/src/receiver.rs` l. 350), `Known.bytes: [u8; 256]` (l. 112),
   `TxSession.manifest_bytes: [u8; 256]` (`crates/sched/src/session.rs` l. 294), relecture de
   `manifest.bin` sur exactement 256 octets (`crates/ffi/src/session/store.rs` l. 137-149).

### 2. Ce qui le rend insuffisant pour un protocole public

- **Aucune extension possible sans changer de version** : tous les octets libres sont des réservés
  dont la valeur non nulle fait refuser (point 2). Par G3 (ADR 0014 § 2.2), tout champ ajouté est
  un changement incompatible.
- **Plafonds fixes** : nom de 128 octets au plus ; un seul fichier ; ni type, ni date ; aucune
  authenticité (« un manifeste n'est pas une preuve d'identité de l'émetteur ») ni confidentialité
  (« V1 données en clair ») : `DOSSIER.md` § 6, l. 121 ; audit § 7.1.
- **Taille dictée par le cadrage**, pas par le contenu (point 4 ; audit § 5.2) : un manifeste plus
  long ne passe dans aucun des trois cadrages sans règle de transport.
- **Identité sans séparation de domaine** : acceptable pour V1 seul, mais un successeur de longueur
  variable doit garantir qu'aucune de ses entrées de hachage ne peut se confondre avec celle d'un
  manifeste V1 ni avec une autre empreinte du projet.
- **Tout inconnu est critique** : il n'existe pas de champ facultatif qu'un ancien récepteur puisse
  ignorer (audit § 4.2, points 3 et 4 ; `docs/product/PUBLIC_API_DESIGN.md` l. 823-827).

Les besoins connus qui en dépendent : nom long, type, date, plusieurs fichiers (directive § 4 et
§ 10 ; DEC-17 impose une émission par fichier « jusqu'au manifeste V2 »), engagement du catalogue
D1 (`RECHERCHE_V3.md` l. 38 et l. 40), signature à clé connue d'avance (`RECHERCHE_V3.md` l. 66 ;
audit § 7.2), chiffrement à clé préétablie (audit § 7.3), fontaine de remplacement (DEC-28 : l'octet
FEC reste le point de bascule), identification explicite des familles de codes (arbitrage § 6).

## Décision

Ce qui suit est une **esquisse** : la structure et les règles sont décidées ; les valeurs
numériques marquées « proposé » ne sont ni attribuées ni normatives ; le format définitif relève de
la spécification (`IND-I5-01`). Les mots DOIT, DEVRAIT, PEUT ont le sens de l'ADR 0014 § 3.4 et ne
deviendront normatifs que dans la spécification.

### 1. Exigences

- **E1. Indépendance du transport et de la modulation.** Le manifeste ne contient aucun champ de
  cadrage ni de modulation (fragment, ESI de transport, profil, code correcteur de la trame,
  cellule, voie ; la famille de reconstruction n'en est pas un, elle est déclarée : E11). Ses octets et
  son identité sont les mêmes quel que soit le cadrage qui le porte. Seule la règle de découpe en
  segments (§ 3) dépend de l'unité de transport.
- **E2. Longueur variable bornée** : 96 ≤ L ≤ 16 384 octets (§ 2.1).
- **E3. Extensions critiques ou ignorables**, principe de l'ADR 0014 § 3.1 (DEC-27, option (a)) :
  inconnue critique, refus propre ; inconnue ignorable, ignorée sans effet sur la réception des
  octets.
- **E4. Identité** = SHA-256 avec séparation de domaine, sur les L octets exacts (§ 2.5).
- **E5. Transport au-delà de 256 octets** sur les trois cadrages existants sans changer leur format
  (§ 3).
- **E6. Coexistence avec V1** : un récepteur V1 refuse sans créer d'état ni rien écrire, mais avec
  un diagnostic trompeur, défaut connu des récepteurs V1 existants ; un récepteur futur reçoit V1 et
  V2 et nomme la cause d'un refus (§ 4).
- **E7. Données hostiles** : bornes connues avant toute allocation, encodage canonique unique,
  doublons et désordre refusés (§ 5).
- **E8. Déterminisme** : deux émetteurs du même contenu avec les mêmes options produisent les mêmes
  octets, donc la même identité (reprise devant un autre écran). Aucun champ ne dépend de l'instant
  d'émission, de l'écran ni de l'état local de la copie émise (date de modification, chemin). Un
  champ qui dépend du signataire (signature) n'est admis dans les octets couverts par l'identité que
  si la spécification tranche explicitement l'identité avec ou sans signature (§ 7).
- **E9. Invariants** : tout ce que le récepteur doit savoir est dans le manifeste ; aucune extension
  ne peut exiger une négociation, une réponse, un acquittement, un appairage ni un serveur.
- **E10. Respect de l'ADR 0014** : un prototype prend une version expérimentale du manifeste
  (`0xF0` à `0xFE`, dans l'ordre, ADR 0014 l. 192) ; la version 2 et l'index de chunk `0xFFFFFFFE`
  restent réservés, non attribués, jusqu'à leur inscription par la voie normative (l. 192 et
  l. 194) ; G1 à G5 s'appliquent à tout espace créé ici.
- **E11. Famille de reconstruction identifiée** (arbitrage § 6 : « Prévois un mécanisme
  d'identification explicite des familles de codes dans les futurs formats du protocole » ; ADR 0017
  § 3) : l'octet 9 identifie la famille principale et la version de sa définition ; ses paramètres
  sont fixés par sa définition ou portés par une extension critique ; un récepteur qui ne connaît
  pas la famille refuse proprement, sans essai à l'aveugle (§ 2.6).

### 2. Format esquissé

Entiers gros-boutistes, aucun champ de longueur variable hors des extensions.

#### 2.1 En-tête fixe (12 octets)

| Octets | Taille | Champ | Règle |
|---|---:|---|---|
| 0 | 8 | magie `"VORQALUX"` | identique à V1 |
| 8 | 1 | version | même position que V1 ; 1 = V1 ; prototypes `0xF0` à `0xFE` ; 2 réservée à la voie normative |
| 9 | 1 | famille de reconstruction (octet « algorithme FEC » de V1) | même registre et même position que V1 (1 = RaptorQ ; ADR 0014 l. 193) ; identifie la famille principale et la version de sa définition (§ 2.6) |
| 10 | 2 | L, longueur totale en octets, en-tête compris | 96 ≤ L ≤ 16 384 |

Garder la magie et la position de la version permet à tout lecteur d'aiguiller sur l'octet 8 après
avoir lu 9 octets. Aucun octet de drapeaux d'en-tête : une évolution de l'en-tête prend une version
neuve (G3), les évolutions ordinaires passent par les extensions.

#### 2.2 Cœur obligatoire (84 octets, octets 12 à 95)

| Octets | Taille | Champ | Règle |
|---|---:|---|---|
| 12 | 2 | T, taille de symbole | 256 seule admise tant que la spécification n'en admet pas d'autre |
| 14 | 2 | réservé | nul, sinon refus |
| 16 | 4 | taille de chunk | 262 144 seule admise (même règle) |
| 20 | 8 | S, taille de l'objet transporté | S ≤ limite du récepteur (limite produit, pas de protocole) |
| 28 | 4 | C, nombre de chunks | C = max(1, ceil(S / taille de chunk)) ≤ `0xFFFFFFFE`, comme V1 (`manifest.rs` l. 44-55) |
| 32 | 32 | SHA-256 de l'objet | comme V1 |
| 64 | 32 | racine Merkle VQ | comme V1 (`crates/content/src/merkle.rs` l. 3-5) |

Le cœur décrit **l'objet transporté** (une suite d'octets) et son codage ; il ne dit pas comment
l'interpréter. Les extensions qui changent l'interprétation (plusieurs fichiers, chiffrement) sont
critiques. Le record, K et la profondeur Merkle se déduisent du cœur exactement comme en V1
(`manifest.rs` l. 204-222).

#### 2.3 Extensions (octets 96 à L − 1)

Suite de zéro ou plusieurs enregistrements, sans bourrage :

| Taille | Champ |
|---:|---|
| 2 | type : bit 15 = **critique** (1) ou **ignorable** (0) ; bits 0 à 14 = numéro `n` |
| 2 | longueur `ℓ` de la valeur, en octets |
| `ℓ` | valeur, encodée selon la définition de l'extension |

- Un numéro `n` est défini une fois pour toutes avec sa classe (G1) ; un récepteur qui connaît `n`
  et le voit avec l'autre classe refuse.
- Plages proposées pour `n` sous la version normative, sur le modèle de l'ADR 0014 § 2.2 :
  `0x0000` interdit ; `0x0001` à `0x5FFF` réservés à la voie normative ; `0x6000` à `0x7EFF`
  expérimentaux, dans l'ordre ; `0x7F00` à `0x7FFE` usage privé (G5) ; `0x7FFF` interdit. Sous une
  version expérimentale du manifeste, la numérotation est celle de l'ADR du prototype ; un numéro
  expérimental qui réussit est réattribué sous une valeur neuve (ADR 0014 l. 200-202).
- Une extension n'est jamais une enveloppe d'autres extensions de ce registre (pas d'imbrication) ;
  une extension qui a besoin de sous-champs les définit à longueur fixe ou bornée.

#### 2.4 Ordre canonique

Les extensions sont rangées par `n` **strictement croissant**. Une seule règle refuse à la fois le
désordre et les doublons (même `n`, quelle que soit sa classe). La dernière extension se termine
exactement à l'octet L. Chaque extension définit un encodage unique de sa valeur (largeurs fixes,
gros-boutiste, texte UTF-8 NFC, aucun bourrage facultatif) : un manifeste accepté se resérialise
octet pour octet, comme V1 (`manifest.rs` l. 120-121). Les extensions ignorables inconnues sont
conservées telles quelles dans les octets du manifeste.

#### 2.5 Identité

- `manifest_id = SHA-256(D ‖ M)`, où M est la suite des **L octets exacts** du manifeste (sans le
  bourrage des segments, § 3) et D une chaîne ASCII de domaine **terminée par un octet nul**, propre
  à la version.
- Prototype : chaîne proposée `"VQ-MANIFEST-EXP-v1"` suivie d'un octet nul (19 octets), conforme à
  la plage expérimentale des chaînes de domaine (ADR 0014 l. 197) ; elle est attribuée par le lot du
  prototype, dans le commit de son code. Voie normative : préfixe choisi par la spécification,
  distinct de `VQ-` et de `VQ3-` (même ligne).
- `manifest_tag` = 8 premiers octets de `manifest_id`, même rôle qu'en V1 (paquets, bandeau FF1,
  graines).
- Séparation, argument vérifiable sur les octets. D ‖ M commence par `56 51 2d 4d` (« VQ-M ») et
  compte au moins 19 + 96 = 115 octets (CALCUL). Entrées **structurées** du projet relevées : une
  entrée V1 commence par `56 4f` (« VO », octets 0-1 de la magie) ; les entrées Merkle par `0x00`,
  `0x01` ou `0x02` (`merkle.rs` l. 16-18) ; `blob_id` et le catalogue D1 par `"VQ3-"`
  (`crates/content/src/lib.rs` l. 47, `d1.rs` l. 30) ; R2-Stripe par `"VQ-R2"`
  (`crates/wire/src/e3.rs` l. 105) ; R1-S hache `manifest_id` **puis** son domaine
  `"VQ-R1S-AFFINE-v1"`, un tour sur 8 octets et une voie sur 1 octet (`crates/sched/src/policy.rs`
  l. 659 et l. 738-742), soit une entrée de 57 octets (CALCUL), et son flux de mots hache une graine
  et un compteur, 40 octets (l. 667-669 et l. 686-688). D ‖ M ne peut donc égaler aucune de ces
  entrées (préfixe ou longueur différents).
- Limite de cet argument : les entrées **sans préfixe** peuvent porter n'importe quels octets et
  peuvent donc égaler D ‖ M : SHA-256 du fichier (contenu libre ; `lib.rs` l. 63-64,
  `crates/content/src/prepare.rs` l. 173 : un fichier dont le contenu vaut D ‖ M a pour SHA-256 le
  `manifest_id` de M), empreinte d'un symbole de 256 octets (`crates/rx/src/store.rs` l. 85-86 :
  égale au préfixe de `manifest_id` quand L = 237), empreintes de journaux de diagnostic
  (`crates/ffi/src/session/fast/ingest.rs` l. 90-92). Ces empreintes ne sont jamais comparées à un
  `manifest_id` ni à une étiquette ; la spécification DOIT garder cette propriété (ou préfixer le
  hachage du fichier dans une version future). Le relevé ci-dessus porte sur les sources des crates
  hors bancs d'essai et n'est pas une preuve d'exhaustivité.
- Deux identités V2 ne coïncident qu'au prix d'une collision de SHA-256.
- L'identité couvre **toutes** les extensions, ignorables comprises : même identité équivaut à mêmes
  octets, ce dont dépendent la reprise, la détection de collision d'étiquette
  (`receiver.rs` l. 509-523 et l. 525-530) et le refus des copies divergentes (`DOSSIER.md` § 5, l. 115).

#### 2.6 Famille de reconstruction

Précisé par délégation, révisable par le propriétaire, pour appliquer l'arbitrage § 6 et § 8 selon
l'ADR 0017 § 3 :

- **Identifiant** : l'octet 9 désigne la famille **principale**, celle qui suffit seule à
  reconstruire chaque chunk. Registre inchangé (ADR 0014 § 2.2, ligne « Algorithme FEC du
  manifeste », l. 193) : 1 = RaptorQ RFC 6330 avec les paramètres de `DOSSIER.md` § 7 (T = 256,
  Z = 1, N = 1, Al = 4, SBN = 0, ESI sur 24 bits ; `crates/fountain/src/lib.rs` l. 3-5), gelé ;
  `0xF0` à `0xFE` expérimentaux, dans l'ordre ; 2 à `0xEF` par la seule voie normative ; `0x00` et
  `0xFF` interdits. Cela reprend le rôle que V1 donnait déjà à l'octet (`manifest.rs` l. 40-41,
  refus de toute autre valeur l. 132-134) et le « point de bascule » de DEC-28. La plage 2 à
  `0xEF`, que l'ADR 0014 décrit comme « fontaine de remplacement (DEC-28) », est lue comme celle de
  toute famille principale de remplacement, fontaine ou non ; lecture précisée par délégation,
  révisable par le propriétaire, sans modifier l'ADR 0014 (valeurs inchangées).
- **Version** : un identifiant désigne une famille et une version de sa définition ; tout
  changement incompatible prend un identifiant neuf (G1, G3). Aucun champ de version séparé.
- **Paramètres** : ceux que la définition de la famille fixe ne voyagent pas (cas de la famille 1).
  Une famille qui a besoin de paramètres déclarés les porte dans l'extension critique « paramètres
  de la famille » (§ 7), de longueur bornée et d'encodage unique fixé par la définition de la
  famille. Pour la famille 1, cette extension est absente ; présente, le manifeste est refusé.
- **Familles complémentaires** (réparation entre chunks, par exemple) : déclarées par l'extension
  ignorable « famille complémentaire » (§ 7). Par définition (précisé par délégation, révisable par
  le propriétaire), une famille complémentaire n'est jamais indispensable : la famille principale
  suffit, ce qui respecte l'arbitrage § 1 (« Aucune partie indispensable du fichier ne doit être
  exclusivement accessible aux récepteurs haut de gamme ») ; une famille indispensable est une
  famille principale et prend l'octet 9. Inconnues, les familles complémentaires sont ignorées et
  la réception continue avec la famille principale.
- **Récepteur qui ne connaît pas la famille principale** : refus au point 1 du § 5, sans allocation
  dépendant de la famille, avec un diagnostic qui nomme l'identifiant ; aucun état, rien d'écrit ;
  les symboles de l'étiquette restent dans le tampon borné d'avant manifeste et expirent (§ 4,
  point 5). Il n'essaie jamais le décodeur d'une autre famille et ne suppose aucune famille par
  défaut. Paramètres de famille invalides : refus au point 7 du § 5.
- **Ce que le cœur garde** : T (§ 2.2) reste un champ du cœur, commun au transport et à la famille ;
  une famille déclare les valeurs de T qu'elle admet. Le manifeste ne dit rien du code correcteur de
  la trame optique (E1).

### 3. Transport sur les cadrages existants

Le manifeste est découpé en `n_seg = ceil(L / 256)` segments de 256 octets (1 à 64) ; le segment `i`
porte les octets `256·i` à `256·i + 255`, le dernier complété de zéros. 256 est la taille de l'unité
commune aux trois cadrages (§ 1, point 4), pas un paramètre du manifeste.

| Cadrage | Segment 0 | Segments 1 à `n_seg` − 1 (voie normative seulement) |
|---|---|---|
| V1 (P0) | à la place du manifeste V1 : 8 fragments de type 0, `block = 0xFFFFFFFF`, ESI 0, format inchangé | paquets de données (type 1), `block = 0xFFFFFFFE`, `ESI = i`, 8 fragments |
| BulkV2 (P1) | paquet de type manifeste, inchangé | paquet de données, `block = 0xFFFFFFFE`, `ESI = i` |
| FF1 | case 0 d'un bloc de type 1, inchangée | blocs de type 0 de chunk `0xFFFFFFFE`, ou bloc de type 1 de chunk `0xFFFFFFFE` qui porte le segment 0 en case 0 et les segments `first_esi` à `first_esi + m − 2` dans les cases suivantes ; ESI = indice du segment |

- Si L ≤ 256, tout tient dans le segment 0 et **aucun identifiant nouveau** n'est utilisé.
- L'index `0xFFFFFFFE` n'est jamais un chunk valide (C ≤ `0xFFFFFFFE`, `manifest.rs` l. 44 ;
  ADR 0014 l. 116) et l'ADR 0014 le réserve à cet usage possible (l. 194) : seule la voie normative
  peut l'inscrire. Comme aucun prototype n'a le droit de l'utiliser (§ 8), ce transport n'aura
  jamais été exécuté sous cette forme avant la spécification : son inscription y est donc
  subordonnée à une implémentation de référence et à des vecteurs positifs et négatifs sur les trois
  cadrages, dans une branche de la spécification (TEST, NOT RUN au 2026-12-06).
- Les segments sont émis tels quels, répétés par le carrousel ; leur ordre et leur fréquence sont une
  politique d'émetteur, non normative (ADR 0014 § 3.2). Coût, CALCUL : un manifeste de L octets
  occupe `ceil(L / 256)` unités par répétition, contre 1 aujourd'hui.
- Le récepteur lit L dans le segment 0, attend les segments 1 à `n_seg − 1` de la même étiquette,
  puis vérifie l'identité. Un segment faux (écran voisin, faussaire) n'est détecté qu'à cette
  vérification, sans désigner le segment fautif ; le récepteur garde alors la règle de V1 : copies
  divergentes en quarantaine, attente de répétition (`DOSSIER.md` § 5, l. 115). Protéger chaque
  segment séparément est laissé ouvert (§ 9).

### 4. Coexistence avec V1

**Un récepteur V1 actuel refuse un manifeste V2 sans créer d'état ni rien écrire, ce qui est sûr,
mais avec un diagnostic qui ne nomme pas la cause.** Au sens du critère N4 de
`docs/product/INTEROPERABILITY_PLAN.md` (« refus propre avec un diagnostic qui nomme la cause » ; un
« diagnostic trompeur » y compte comme un échec), ce cas est donc un **échec N4**, propre aux
récepteurs V1 existants et inévitable pour eux. « Existants », et non « publiés » : le code source
de ces récepteurs est public depuis le 2026-12-06, mais aucun binaire n'est publié ; ceux de
`releases/` sont archivés dans le dépôt de travail et exclus de l'instantané public
(`docs/product/OPEN_SOURCE_STRATEGY.md`, L14). Le code au commit `6974fe6` le garantit ainsi :

1. Le segment 0 arrive comme un manifeste de 256 octets par les trois chemins : assemblage des
   fragments V1 (`receiver.rs` l. 267-279), BulkV2 (l. 370 puis l. 350), case 0 FF1
   (`crates/rx/src/ff1.rs` l. 299-301).
2. `on_manifest` calcule SHA-256 des 256 octets et exige que l'étiquette en soit le préfixe sur
   64 bits (`receiver.rs` l. 437-443 ; `tag_check_bits = 64` l. 222, abaissé seulement par une
   fonction de test, l. 887-891). L'étiquette d'un manifeste V2 vient de SHA-256(D ‖ M) : refus
   `ManifestReject::TagMismatch` (l. 442), sauf égalité fortuite de 64 bits.
3. Seconde barrière, atteinte si la première est désactivée (fonction de test) ou en cas d'égalité
   fortuite de 64 bits (probabilité 2^-64 par manifeste, CALCUL) : `ManifestV1::parse`
   refuse toute version différente de 1 (`manifest.rs` l. 126-131), refus `Invalid`
   (`receiver.rs` l. 450-455).
4. Dans les deux cas : compteur `manifests_rejected`, message dans `last_rejection`, rien dans
   `seen`, aucune session en attente, aucune écriture sur disque. En FF1, l'étiquette n'est pas
   mémorisée (`ff1.rs` l. 306-310).
5. Les données d'une session V2 (et les segments à `0xFFFFFFFE`) passent les contrôles de format
   (`header.rs` l. 62-66 ; `ff1.rs` l. 290-296, puisque le nombre de chunks de l'étiquette est
   inconnu) et vont au tampon d'avant manifeste (`receiver.rs` l. 400-420), borné à 4 Mio et 30 s
   (`crates/rx/src/limits.rs` l. 67-68) ou 32 Mio en FF1 (`ff1.rs` l. 28), puis sont jetées.

Limites de cette garantie : le diagnostic dit « tag différent du préfixe de SHA-256(manifeste) »
(l. 441) et non « version de manifeste inconnue » (échec N4 ci-dessus) ; les données V2 occupent le
tampon d'avant manifeste jusqu'à expiration (effet sur une session V1 visible en même temps :
NOT RUN) ; **aucun test n'envoie aujourd'hui un manifeste V2 à un récepteur V1** (TEST à écrire,
§ 9). La garantie est vérifiée sur le code au commit `6974fe6`, **pas sur les binaires archivés**
(`releases/tx-windows` et `releases/rx-android`, versions 0.1.0, 0.2.0 et 0.2.1), qui sont les
anciens récepteurs du critère N4 : qu'ils se comportent de même est une HYPOTHÈSE, fondée sur la
présence de `tag_matches` depuis le commit `05aa3b1`, non vérifiée.

Résultat écrit d'avance pour la matrice N4 (`IND-I5-08`), cas « manifeste V2 présenté à un
récepteur V1 » : refus `TagMismatch`, aucun état créé, rien d'écrit, diagnostic connu pour être
trompeur (échec N4 attendu et accepté pour les récepteurs V1 existants).

Règles de coexistence décidées :

- Un récepteur futur aiguille sur l'octet 8 (version) après la magie, DOIT continuer à recevoir V1
  (format gelé et rejouable, ADR 0014 § 1) et DEVRAIT lire magie et version **avant** le contrôle
  d'étiquette, pour dire « version de manifeste inconnue ».
- Une session porte un seul manifeste. Le même fichier émis en V1 et en V2 donne deux identités et
  deux étiquettes (§ 6), donc deux sessions sans reprise croisée ; les données étant liées à
  l'étiquette (paquets V1 et BulkV2 ; graines du brouillage FF1), émettre les deux doublerait le
  coût. Tant que la version 2 n'est pas inscrite, la configuration par défaut d'un émetteur publié
  émet toujours le manifeste V1. La feature `experimental` ne suffit pas à le garantir, puisqu'elle
  est active par défaut en 0.x (DEC-19) : un prototype V2 est compilé derrière `experimental`
  (règle DEP-6 de `docs/product/SDK_ARCHITECTURE.md`) **et** refusé à l'exécution sans l'option
  `allow_experimental` (refus `EXPERIMENTAL_DISABLED`, même document, § 6).

### 5. Règles de refus d'un récepteur (données hostiles)

Un récepteur DOIT, dans cet ordre :

1. Lire au plus les 12 octets de l'en-tête avant toute décision : magie, version connue, FEC connu
   (famille de reconstruction connue, § 2.6 : diagnostic qui nomme l'identifiant, jamais d'essai
   d'une autre famille), 96 ≤ L ≤ 16 384 ; sinon refus, **sans allocation** dépendant de L.
2. N'allouer l'assemblage qu'après le point 1 : au plus `ceil(L/256)·256` ≤ 16 384 octets par
   manifeste en cours ; borner le nombre de manifestes en cours d'assemblage (limite
   d'implémentation, comme le LRU d'assemblage actuel).
3. Refuser pour cette étiquette tout segment d'indice ≥ `n_seg`, et tout segment dont une copie
   diffère d'une copie déjà reçue (quarantaine, comme V1). Un segment d'indice ≥ 64 est refusé sans
   attendre le segment 0 ; un segment d'indice 1 à 63 reçu **avant** le segment 0 (L et `n_seg`
   encore inconnus) va au tampon borné d'avant manifeste, comme les données (§ 4, point 5), ou est
   jeté ; aucune allocation d'assemblage n'est faite pour lui avant le point 1.
4. Exiger que les octets L à `256·n_seg − 1` du dernier segment soient nuls.
5. Vérifier l'identité, SHA-256(D ‖ M), contre l'étiquette **avant** d'interpréter le cœur et les
   extensions.
6. Valider le cœur : réservé nul, T et taille de chunk admis, C cohérent avec S et ≤ `0xFFFFFFFE`.
7. Parcourir les extensions en vérifiant à chaque pas que les 4 octets d'en-tête puis les `ℓ`
   octets tiennent avant L ; exiger que la dernière finisse exactement à L ; refuser `n = 0` et
   `n = 0x7FFF`, tout `n` non strictement croissant, un `n` connu de mauvaise classe ou de contenu
   invalide, et toute extension critique inconnue, avec un diagnostic qui nomme `n`.
8. Ne jamais allouer selon un champ interne d'extension non borné par L ; parcours linéaire en L,
   sans récursion (au plus `(16 384 − 96) / 4 = 4 072` extensions, CALCUL).
9. Traiter les métadonnées comme des **déclarations de l'émetteur** : le nom n'est jamais un chemin,
   rien n'est exécuté ni ouvert automatiquement (ADR 0014 § 3.1), et un fichier n'est publié
   qu'après vérification de son SHA-256.

### 6. Exemple chiffré octet par octet (CALCUL)

Exemple **illustratif** : la version `0xF0`, le numéro `n = 1` de l'extension « nom » et la chaîne
de domaine ne sont pas attribués par cet ADR. Fichier : celui du vecteur V1 du kit
(`docs/spec/fixtures/v1.json`, `small_file_hex`), 17 octets `"VORQALUX fixture\n"`, nom `fixture.bin`.

| Octets | Hexadécimal | Champ |
|---|---|---|
| 0-7 | `56 4f 52 51 41 4c 55 58` | magie « VORQALUX » |
| 8 | `f0` | version (prototype, illustrative) |
| 9 | `01` | famille 1 = RaptorQ |
| 10-11 | `00 6f` | L = 111 |
| 12-13 | `01 00` | T = 256 |
| 14-15 | `00 00` | réservé |
| 16-19 | `00 04 00 00` | taille de chunk = 262 144 |
| 20-27 | `00 00 00 00 00 00 00 11` | S = 17 |
| 28-31 | `00 00 00 01` | C = 1 |
| 32-63 | `9219cd76 00e957d7 1d91cf4b ee1e3ca5 2a2b3dee fcb3f8eb cb0d3a86 c93af613` | SHA-256 du fichier (égal aux octets 30-61 du manifeste V1 du vecteur) |
| 64-95 | `952dba00 9177a38d a67b6cce 5d219400 900d3361 ea5644ec 8db3d759 db3b37a9` | racine Merkle, ici la feuille 0 puisque C = 1 (égale aux octets 62-93 du manifeste V1) |
| 96-97 | `00 01` | type : ignorable, `n = 1` (nom) |
| 98-99 | `00 0b` | `ℓ` = 11 |
| 100-110 | `66 69 78 74 75 72 65 2e 62 69 6e` | `fixture.bin` |

M (111 octets) :

```
564f5251414c5558f001006f01000000000400000000000000000011000000019219cd7600e957d7
1d91cf4bee1e3ca52a2b3deefcb3f8ebcb0d3a86c93af613952dba009177a38da67b6cce5d219400
900d3361ea5644ec8db3d759db3b37a90001000b666978747572652e62696e
```

Résultats (CALCUL du 2026-12-06) :

| Grandeur | Valeur |
|---|---|
| `manifest_id` = SHA-256(D ‖ M), 130 octets hachés | `ec9c7f1899cba45cb2f7c24e1731a6c0584250886cd776eee310cdf89ba2132f` |
| `manifest_tag` | `ec9c7f1899cba45c` |
| SHA-256(M) sans domaine (pour montrer l'effet de D) | `84cb1b8bd3b71fd98ac209add1afcc2b0e3b8d2bcd1a9362c26a9efff9a140f2` |
| SHA-256 du segment 0 (256 octets), ce que calcule un récepteur V1 | `402d473d0e67304e40505b2f6aa57b75031e59ff32cd4799d214443801ad2d3e` : préfixe différent de l'étiquette, refus `TagMismatch` au diagnostic trompeur (§ 4) |
| `manifest_id` V1 du même fichier sous le même nom (`docs/spec/fixtures/v1.json`, `manifest_id_hex`) | `3cae81ac4aa005396ab48a50b2d184a8e259e112f043cf42209842071190e238` |

Calcul, à lancer depuis la racine du dépôt (Python 3, bibliothèque standard) ; il vérifie aussi
que SHA-256 et racine Merkle recalculés égalent ceux du manifeste V1 du vecteur :

```python
import hashlib, json, struct
fx = json.load(open("docs/spec/fixtures/v1.json"))
data = bytes.fromhex(fx["small_file_hex"]); v1 = bytes.fromhex(fx["manifest_hex"])
H = lambda b: hashlib.sha256(b).digest()
root = H(b"\x00" + struct.pack(">II", 0, len(data)) + data)  # C = 1 : racine = feuille 0
assert v1[30:62] == H(data) and v1[62:94] == root
name = b"fixture.bin"
ext = struct.pack(">HH", 0x0001, len(name)) + name
L = 96 + len(ext)
m = (b"VORQALUX" + struct.pack(">BBHHHIQI", 0xF0, 1, L, 256, 0, 262144, len(data), 1)
     + H(data) + root + ext)
assert len(m) == L == 111
mid = H(b"VQ-MANIFEST-EXP-v1\x00" + m)
print(m.hex())
print(mid.hex(), mid[:8].hex())
```

Le script a été exécuté le 2026-12-06 (sorties ci-dessus) ; `manifest_id` a été recoupé par
`sha256sum` sur les 130 octets D ‖ M écrits dans un fichier, avec le même résultat.

### 7. Extensions réservées, non spécifiées

« Réservé » veut dire : le besoin, la classe, les contraintes ci-dessous et, sauf pour la
signature, un numéro proposé pour la voie normative sont posés maintenant ; **aucun numéro n'est attribué**, aucun format de valeur n'est
spécifié. Aucune de ces extensions ne suppose une négociation, une réponse ni un serveur (E9).

| Extension | `n` proposé, classe | Réservé maintenant | À décider |
|---|---|---|---|
| Nom | `0x0001`, ignorable | règles du nom V1 : UTF-8, NFC, sans NUL (`manifest.rs` l. 242-257) ; jamais un chemin ; absent ou inconnu, le récepteur choisit un nom neutre | borne (V1 : 128 octets) ; caractères refusés en plus de NUL ; obligatoire ou non |
| Type de contenu | `0x0002`, ignorable | déclaration de l'émetteur, jamais un motif d'ouverture ou d'exécution automatique | syntaxe (type de média ?) et borne |
| Date | `0x0003`, ignorable | date **du fichier**, jamais de l'émission (une date d'émission changerait l'identité d'un écran à l'autre, contraire à E8) | format, précision ; exposition d'une donnée personnelle par défaut ; la date de modification diffère d'une copie à l'autre, donc l'inclure par défaut casse la reprise devant un autre écran (E8) : absente par défaut, ou facultative sur demande explicite de l'émetteur |
| Engagement du catalogue D1 | `0x0004`, ignorable | 32 octets de `catalog_id` (`RECHERCHE_V3.md` l. 40) ; le catalogue lui-même voyage hors du manifeste | transport du catalogue, pagination |
| Plusieurs fichiers | `0x0010`, critique | l'objet du cœur reste une seule suite d'octets (S, SHA-256, Merkle inchangés) ; l'extension la découpe en entrées (décalage, longueur, nom relatif) ; noms relatifs sans `..` ni racine ; au-delà de la borne L, table dans un objet annexe engagé par son empreinte | format de la table, répertoires vides, borne du nombre d'entrées, objet annexe ; choix produit « dossier » (DEC-17, A11 de `SDK_ARCHITECTURE.md`) |
| Chiffrement à clé préétablie | `0x0020`, critique | le cœur décrit le **chiffré** (vérifiable et stockable sans la clé, audit § 7.3) ; l'extension porte l'algorithme, un sel, un identifiant de clé (empreinte courte, jamais la clé), une valeur de contrôle de clé, et chiffrés : nom, taille et SHA-256 du clair ; aucune métadonnée en clair à côté ; clé hors bande ; même sel pour toute réémission du même chiffré (E8) | algorithmes (AEAD, dérivation de clé, phrase de passe), nonce par chunk, format ; bibliothèques auditées seulement ; **contrôle des exportations : propriétaire avec un conseil (DEC-31)** |
| Paramètres de la famille de reconstruction | `0x0030`, critique | paramètres propres à la famille de l'octet 9, encodage unique fixé par la définition de la famille ; absente pour la famille 1 (§ 2.6 ; ADR 0017 § 3.2) | format par famille ; borne de longueur |
| Famille complémentaire | `0x0031`, ignorable | identifiant et paramètres d'une famille qui n'est jamais indispensable (réparation entre chunks, par exemple) ; ses symboles voyagent dans des unités de transport d'un type propre (§ 2.6 ; ADR 0017 § 3.2) | registre des identifiants de famille complémentaire, ou partage de celui de l'octet 9 ; types d'unités de transport ; une ou plusieurs familles complémentaires |
| Signature à clé connue d'avance | aucun numéro proposé (dépend de la place), ignorable | la signature voyage dans le flux ; clé publique connue d'avance ou empreinte comparée par l'utilisateur ; aucun certificat cherché en ligne ; sans clé connue, l'interface dit « non authentifié » ; l'intégrité reste relative au manifeste reçu (audit § 7.1) | place : (i) objet annexe qui signe `manifest_id`, identité indépendante du signataire, conforme à E8 sans exception ; (ii) extension dans M, ce qui rend l'identité dépendante du signataire (deux signataires du même fichier : deux sessions) et n'est admis par E8 que si la spécification le tranche ; l'ordre par `n` croissant (§ 2.4) empêchant de garantir qu'elle soit la dernière dès qu'une extension de numéro plus grand (expérimentale, `0x6000` et au-delà) est présente, l'option (ii) exige une règle propre (signature calculée sur M privé de son propre enregistrement) plutôt qu'une règle de position ; algorithmes (Ed25519, `RECHERCHE_V3.md` l. 66 ; post-quantique) ; taille : d'après les tailles publiées par FIPS 204 et FIPS 205 (non recoupées sur le texte des normes dans ce lot, NON VÉRIFIÉ), une signature ML-DSA (environ 2 420 à 4 627 octets) tient dans la borne de 16 384 octets, certains jeux SLH-DSA non (environ 17 088 octets pour 128f ; 16 224 pour 192s, plus la clé et les autres champs) ; l'option (i) lève cette contrainte |

### 8. Prototypes et attribution

- Un prototype prend la plus petite version libre de `0xF0` à `0xFE` (`0xF0` au 2026-12-06) et sa
  chaîne de domaine, et les inscrit dans la section « Attributions postérieures » de l'ADR 0014 dans
  le commit de son code (ADR 0014 § 2.3). Il DEVRAIT reprendre la disposition de cet ADR : l'exemple
  du § 6 devient alors son premier vecteur.
- Un prototype se limite à L ≤ 256. S'il lui faut plus, en FF1 il prend un type de bloc expérimental
  (plage 3 à `0xEF`, dans l'ordre, ADR 0014 l. 189 ; un ancien récepteur refuse le bloc, le compte et
  poursuit l'état, l. 142) ; il n'utilise jamais `0xFFFFFFFE` ni la version 2. Sur les cadrages V1 et
  BulkV2, il faudrait une version de paquet expérimentale (l. 190) : déconseillé.

### 9. Décidé, ouvert

**Décidé le 2026-12-06 par délégation du propriétaire, révisable par lui** : E1 à E10 ; la structure
en-tête fixe de 12 octets, cœur fixe de 84 octets, extensions type/longueur/valeur à bit critique ;
l'ordre canonique par `n` strictement croissant ; l'identité SHA-256(D ‖ M) sur les L octets exacts,
D terminé par un octet nul, étiquette de 8 octets ; la borne 96 ≤ L ≤ 16 384 ; le transport par
segments de 256 octets, segment 0 à la place du manifeste V1, segments suivants à l'index
`0xFFFFFFFE` (voie normative seulement, inscription subordonnée à une implémentation de référence et
à des vecteurs sur les trois cadrages, § 3) ; les règles de coexistence et de refus (§ 4 et § 5) ; la
classe et les contraintes des extensions du § 7 ; les règles des prototypes (§ 8).

**Précisé par délégation le 2026-12-06, révisable par le propriétaire** (révision du lot ARB-1,
pour appliquer l'arbitrage § 6 et § 8 selon l'ADR 0017 § 3) : E11 ; l'octet 9 comme identifiant de
la famille principale et de la version de sa définition ; paramètres par l'extension critique
`0x0030` proposée, familles complémentaires par l'extension ignorable `0x0031` proposée ; refus
propre d'une famille inconnue, sans essai à l'aveugle ; lecture de la plage 2 à `0xEF` comme celle
de toute famille principale de remplacement ; définition des familles complémentaires (§ 2.6).
L'exigence d'une identification
explicite est **tranchée par le propriétaire le 2026-12-06 (arbitrage § 6)**.

**OUVERT, au propriétaire seul** : contrôle des exportations et avis d'un conseil pour le
chiffrement (DEC-31) ; choix produit « dossier » (DEC-17, A11) ; format de fichier propre et son
extension (DEC-47) ; langue qui fait foi de la spécification (DEC-41).

**OUVERT, à la spécification et aux lots qui la préparent** : valeurs des plages de `n` et numéros
des extensions ; préfixe normatif de D ; confirmation de la borne de 16 384 après le choix des
algorithmes de signature ; formats de toutes les extensions du § 7 ; place de la signature ;
protection des segments (empreintes par segment, ou codage RaptorQ du manifeste si des mesures
montrent un temps d'acquisition excessif) ; T et taille de chunk autres que 256 et 262 144 ;
**unité de transport unique** (seconde moitié de DEC-21, non traitée ici, `IND-I1-24`) ;
format des extensions `0x0030` et `0x0031` ; code obligatoire du profil public, **décision après
mesures** qui « devra tenir compte des performances, de l'interopérabilité et de la situation
juridique » (arbitrage § 6 ; étude des familles à venir, NOT RUN).

## Alternatives écartées

- **Champ fixe agrandi** (manifeste de 512 ou 1 024 octets) : chaque champ nouveau reste un
  changement incompatible (G3), un plafond demeure, et le manifeste, répété en continu, coûte sa
  taille entière même vide ; le transport au-delà de 256 octets reste à résoudre.
- **CBOR** : le mode déterministe existe, mais le format général admet plusieurs encodages d'une même
  valeur, de l'imbrication, des longueurs indéfinies, des étiquettes et des flottants ; il faudrait
  refuser tout ce qui n'est pas déterministe, donc écrire un parseur restreint plus gros qu'une
  suite type/longueur/valeur plate, pour une dizaine de champs.
- **Protocol Buffers** : aucun encodage canonique garanti (ordre des champs, champs inconnus, entiers
  à longueur variable non minimaux), donc une identité par hachage fragile ; pas de notion de champ
  critique ; dépendance à un compilateur de schéma dans chaque langage.
- **JSON** : texte sans forme canonique sans règles supplémentaires, entiers de 64 bits mal
  représentés dans certains langages, échappements Unicode, taille ; surface d'analyse plus grande
  pour un récepteur exposé.
- **Manifeste court qui engage un manifeste étendu transporté comme un fichier annexe** (piste de
  l'audit § 4.2, point 5) : deux identités, deux étapes, un état de plus pour tout récepteur ; les
  segments obtiennent le même résultat avec une seule identité. L'objet annexe n'est gardé que pour
  les grandes tables (plusieurs fichiers, catalogue D1).
- **Segments chaînés dans le type manifeste** (ESI non nul sur un paquet de type manifeste) :
  contraire à `header.rs` l. 54-61, donc un changement de format des paquets V1 et BulkV2 (G3).
- **Entiers à longueur variable** pour `ℓ` et L : encodages non minimaux possibles, règle de
  canonicité de plus pour un gain de 1 à 2 octets.
- **Identité sur les segments bourrés, ou hors extensions ignorables** : la première ferait dépendre
  l'identité de l'unité de transport (contraire à E1), la seconde donnerait la même identité à des
  manifestes différents (contraire au § 2.5).
- **Manifeste V1 seul jusqu'à I8** (DEC-21, option (b)) : l'API 0.x figerait `[u8; 256]`, un fichier
  unique et l'absence d'authenticité ; refonte après publication.

## Conséquences

**Ne change pas** : aucun code, aucun format en service, aucun identifiant ; le manifeste V1, ses
vecteurs (`docs/spec/fixtures/v1.json`) et le kit ; l'ADR 0014, dont les plages ne sont ni modifiées ni
complétées par cet ADR (l'espace des numéros `n` n'existera qu'avec un prototype ou la
spécification).

**Pour l'API 0.x** (`IND-I1-15`, `IND-I1-04`, `IND-I1-10`) : ne pas exposer `[u8; 256]` comme type
public du manifeste (tranche d'octets de longueur bornée) ; garder `manifest_id` de 32 octets comme
identifiant de session (`PUBLIC_API_DESIGN.md` l. 474) ; prévoir dans `ObjectInfo` (l. 175) un nom
facultatif, des métadonnées facultatives, une liste d'entrées et un état d'authenticité, sans les
remplir avant la spécification.

**Travaux ouverts** (lignes de `docs/backlog.csv`) :

| Ligne | Ce que cet ADR lui apporte |
|---|---|
| `IND-I1-14` | esquisse écrite ; à marquer faite après relecture (critère « Esquisse relue ») |
| `IND-I5-01` | chapitre du manifeste : § 2 à § 5 comme base, extensions du § 7 à spécifier, vecteurs positifs et négatifs ; avant toute inscription de `0xFFFFFFFE`, implémentation de référence et vecteurs positifs et négatifs des segments sur les trois cadrages, dans une branche de la spécification (TEST, NOT RUN au 2026-12-06) ; relevé sur le texte de FIPS 204 et FIPS 205 des tailles de signature et de clé avant de confirmer la borne de 16 384 octets |
| `IND-I5-04` | parseur V2 et assemblage des segments comme cibles de fuzzing ; vecteurs négatifs : L hors bornes, `ℓ` débordant, désordre, doublon, classe fausse, critique inconnue, bourrage non nul, segment d'indice trop grand, segments reçus avant le segment 0 |
| `IND-I5-01`, `IND-I8-01` | vecteurs N5 (audit § 10.2, point 5) : ignorable inconnue, transfert réussi ; critique inconnue, refus propre avec un diagnostic qui nomme `n` |
| `IND-I5-08` | matrice N4 (Q-N4-02), cas « manifeste V2 présenté à un récepteur V1 » sur les binaires de `releases/` : résultat écrit d'avance au § 4 (refus `TagMismatch`, aucun état, diagnostic connu pour être trompeur) ; vérifie l'HYPOTHÈSE sur les binaires archivés |
| `IND-I5-05` | octet FEC conservé à l'octet 9 comme point de bascule (DEC-28) ; il identifie la famille de reconstruction principale (§ 2.6, ADR 0017 § 3.2) |
| `IND-I1-27` | dans le prototype de `IND-I1-23` : contrôle de la famille de l'octet 9 avant toute allocation, diagnostic qui nomme l'identifiant ; vecteurs « famille inconnue » et « extension `0x0030` présente pour la famille 1 » |
| `REC-CODES-01`, `IND-I1-26`, à venir (arbitrage § 6) | comparaison des familles de codes et abstraction du moteur de reconstruction : frontière de l'ADR 0017 § 3.3 ; NOT RUN |
| `IND-I3-00` | même principe critique / ignorable pour l'en-tête commun ; aucun lien de format imposé |
| `IND-I1-23` | prototype du manifeste V2 compilé derrière `experimental` et refusé à l'exécution sans `allow_experimental` (`EXPERIMENTAL_DISABLED`), la configuration par défaut émettant toujours V1 : parseur et sérialiseur dans `vq-wire`, généralisation de `ingest_manifest`, `Known.bytes`, `TxSession.manifest_bytes` et `manifest.bin` (§ 1, point 5), contrôle de la version avant l'étiquette, test « manifeste V2 présenté à un récepteur V1 » |
| `IND-I1-24` | unité de transport unique (DEC-21, seconde moitié) |
