# ADR 0017 : principe général de normalisation (huit domaines, familles de reconstruction, classes de capacités, paliers de qualification)

Date : 2026-12-06.

Statut : accepté. Le principe, la liste des huit domaines, les cinq paliers de qualification,
l'identification explicite des familles de codes et le versionnement des extensions sont
**tranchés par le propriétaire le 2026-12-06** (texte reproduit dans
`docs/DIRECTIVE_2026-12-06_arbitrage_profil_universel.md`, cité « arbitrage § n » : § 3, § 6 et
§ 8). Le gel des identifiants historiques et la séparation des capacités d'émission et de
réception, décidés par délégation le 2026-12-06, sont validés par le propriétaire le même jour
(arbitrage, préambule) et rappelés par l'arbitrage § 8 et § 2. Leur mise en forme (numérotation DN-1 à DN-8 et QP-1 à QP-5, contenu de chaque domaine,
table des dépendances, descripteurs, règles d'entrée dans les paliers, frontière du moteur de
reconstruction) est **précisée par délégation, révisable par le propriétaire** ; elle ne fait pas
dire à l'arbitrage plus qu'il ne dit, et chaque précision est marquée comme telle au § 7. Lot
ARB-1. Respecte l'ADR 0014 (identifiants, plages, règles G1 à G5, frontière normative) ; renvoie à
l'ADR 0015 (critères du profil universel, révisé dans le même lot) et à l'ADR 0016 (esquisse du
manifeste V2, révisée dans le même lot pour porter le § 3 ci-dessous). Complément du propriétaire
reçu le même jour, avant le gel (même fichier, dernière section, cité « complément du
2026-12-06 ») : porté au § 4.1 (descripteurs physiques et optiques de l'émetteur), à DN-5 et au
§ 4.3 (émetteur minimal défini par sa surface physique effective d'émission), et au § 7 (deux
lectures confirmées).

Portée : un texte. **Aucun code, aucun format en service, aucun registre, aucun identifiant n'est
modifié ni attribué.** Aucune publication de binaire n'est décidée ni préparée (arbitrage § 9).

**Lecture rapide.** Le protocole public n'est pas un profil optique : il se découpe en huit
domaines qui se versionnent séparément (§ 2). Les familles de codes de reconstruction s'identifient
explicitement dans le manifeste ; un récepteur qui ne connaît pas la famille refuse proprement,
sans jamais essayer à l'aveugle (§ 3). Les capacités d'un émetteur et celles d'un récepteur se
décrivent séparément, par des descripteurs déclarés, mesurés ou nominaux, sans plafond
architectural inutile (§ 4). Cinq
paliers disent ce que le projet a le droit d'affirmer publiquement ; il est aujourd'hui au palier
QP-1, prototype de recherche (§ 5).

Étiquettes : **MESURE**, **REJEU**, **SIMULATION**, **CALCUL**, **TEST**, **HYPOTHÈSE**,
**NOT RUN**. Statuts (arbitrage § 9) : **EXIGENCE FERME**, **OBJECTIF EXPÉRIMENTAL**, **DÉCISION
APRÈS MESURES**.

## Contexte

### 1. Ce que dit l'arbitrage

- § 8 : « Ne confonds pas le protocole public avec un profil optique particulier. » ; « Le protocole
  doit survivre aux changements de modulation, aux évolutions des codes de reconstruction et aux
  nouvelles générations matérielles. » Il demande de distinguer « Le protocole de transport. Le
  format des contenus et manifestes. Les familles de reconstruction. Les profils physiques
  optiques. Les classes de capacités TX. Les classes de capacités RX. Les optimisations internes
  des implémentations. Les niveaux de qualification produit. » ; « Le profil universel public devra
  constituer un contrat d'interopérabilité précis. » ; « Les identifiants des profils historiques
  restent gelés. » ; « Les nouvelles extensions devront être versionnées et documentées. » ; « Les
  profils expérimentaux doivent rester possibles sans compromettre l'interopérabilité du profil
  public. »
- § 2 : « Distingue les capacités de l'émetteur des capacités du récepteur. » ; « sans imposer de
  plafond architectural inutile » ; « Prends en compte les écrans de smartphones en portrait et
  paysage, les fenêtres de navigateur, les vidéoprojecteurs et les écrans de dimensions
  inhabituelles. » ; « Les applications et bibliothèques doivent pouvoir s'adapter à la surface
  disponible et à la fréquence réellement exploitable. »
- § 1 : « La résolution nominale ne suffit pas à caractériser un récepteur. Documente également la
  surface effective capturée, la résolution optique réelle, le bruit, la cadence utile, la
  compression, le mouvement et les capacités de calcul. » ; « Aucune partie indispensable du
  fichier ne doit être exclusivement accessible aux récepteurs haut de gamme. »
- § 3 : la qualification distingue « Prototype de recherche. Première version publique
  expérimentale. Produit utilisable. Profil universel qualifié. Profil haute performance
  qualifié. » ; « ne bloque pas une première publication expérimentale uniquement parce que ces
  objectifs ne sont pas encore atteints » ; « Prévois des essais de transferts complets, de reprise
  persistante, d'endurance et de consommation thermique. »
- § 6 : RaptorQ conservé « pour le développement et les benchmarks actuels », sans devenir « une
  dépendance architecturale irréversible » ; « Crée une abstraction propre du moteur de codage et de
  reconstruction permettant de substituer plusieurs familles algorithmiques. » ; « Prévois un
  mécanisme d'identification explicite des familles de codes dans les futurs formats du
  protocole. » ; le choix normatif d'un code obligatoire « devra tenir compte des performances, de
  l'interopérabilité et de la situation juridique ».
- § 5 : « Aucun profil ne doit être présenté comme qualifié pour le grand public sans évaluation
  appropriée. »
- § 4 : le futur profil public « ne devra pas inutilement empêcher l'introduction ultérieure de
  profils plus efficaces » ; « Le flux universel doit rester identique pour tous les récepteurs
  présents. Il ne doit exister aucune négociation avec eux. »
- Préambule : le gel des identifiants historiques, la séparation émission et réception, la
  migration des applications et la définition préalable des critères expérimentaux, décidés par
  délégation le 2026-12-06, sont validés par le propriétaire le même jour.

### 2. Ce que le dépôt a déjà, et quatre échelles à ne pas confondre

- ADR 0014 : statut expérimental historique de P0, P1, FF1, FF1-H et des codes 4 à 6 (§ 1),
  inventaire et plages d'identifiants (§ 2), frontière entre normatif et non normatif (§ 3).
- ADR 0015 : critères du profil universel (CU-1 à CU-13), classes de récepteurs et d'émetteurs
  (§ U3), conditions matérielles (§ U6), règle de gel (§ U9) ; sa révision du même lot ferme OU-1 à
  OU-7 selon l'arbitrage.
- ADR 0016 : esquisse du manifeste V2 (extensions critiques ou ignorables, identité à domaine
  séparé, transport par segments).
- Audit de protocole du lot I0 (`work/i0/audit_protocole.md`, hors dépôt), § 4 et § 5 : défauts
  de versionnement et fuites entre transport et modulation, repris ci-dessous et revérifiés dans le
  code.

Quatre échelles existent déjà ou naissent ici ; elles ne se confondent pas :

| Échelle | Ce qu'elle classe | Où |
|---|---|---|
| N1 à N8 | niveaux d'essai d'interopérabilité (vecteurs, bindings, versions, extensions, reprise, physique) | `docs/product/INTEROPERABILITY_PLAN.md` § 2 et § 5 |
| Couches 0 à 4 | découpage des crates du SDK | `docs/product/SDK_ARCHITECTURE.md` § 3 |
| Niveaux 0 à 7 | statut d'un artefact et d'une version (0 NON CONSTRUIT à 7 PUBLIÉ ; « 6 QUALIFIÉ » y désigne un artefact) | `docs/product/DISTRIBUTION_PLAN.md` § 2.1 |
| QP-1 à QP-5 | ce que le projet a le droit d'affirmer publiquement d'une version ou d'un profil | cet ADR, § 5 |

Un artefact au niveau « 6 QUALIFIÉ » de `DISTRIBUTION_PLAN.md` n'est pas pour autant au palier
QP-4 ou QP-5 ; un niveau N atteint est une preuve qu'un palier QP peut exiger, jamais un palier.

## Décision

### 1. Principe

1. **Le protocole public n'est pas un profil optique** (arbitrage § 8, tranché par le propriétaire
   le 2026-12-06). Conséquences, précisées par délégation, révisables par le propriétaire : il est
   fait de huit domaines (§ 2) dont chacun a son texte, ses identifiants et sa version. Un
   changement de modulation ne touche que DN-4 ; un changement de code de
   reconstruction ne touche que DN-3 et l'identifiant qui le désigne dans DN-2 ; une nouvelle
   génération de matériel ne touche que les descripteurs de DN-5 et DN-6 et, au besoin, ajoute un
   profil dans DN-4. Aucun de ces changements n'oblige à changer de version le transport ni le
   format des contenus, tant qu'il reste dans les bornes que ces domaines déclarent (§ 3.3).
2. **Le profil universel public est un contrat d'interopérabilité précis** (arbitrage § 8) : il
   désigne, par leurs identifiants et leurs versions, un choix dans chacun des domaines DN-1 à DN-4,
   les classes de DN-5 et DN-6 qui le jugent, et les vecteurs qui le prouvent (précisé par
   délégation, révisable par le propriétaire). Ses critères de choix sont ceux de l'ADR 0015.
3. **Aucun domaine ne peut exiger un canal de retour, une négociation, un appairage, un
   acquittement ni un serveur** (ADR 0014 § 3.1, invariants ; arbitrage § 4 : « Il ne doit exister
   aucune négociation avec eux. »).

### 2. Les huit domaines

Pour chaque domaine : ce qu'il couvre, ce qu'il ne couvre pas, ce qui y est normatif, ce qui en
tient lieu aujourd'hui, comment il se versionne. La découpe en huit est celle de l'arbitrage § 8 ;
le contenu de chaque ligne est précisé par délégation, révisable par le propriétaire.

**DN-1. Protocole de transport.**
- Couvre : l'unité de transport (cadrage, types, champs), l'identité d'un symbole sur le fil
  (étiquette de session, chunk, identifiant de symbole), les règles de réception qui ne dépendent
  ni du contenu ni de l'optique (tampon d'avant manifeste, quarantaine des copies divergentes,
  doublons), le transport du manifeste par segments (ADR 0016 § 3).
- Ne couvre pas : la signification d'un symbole (DN-3), le contenu du manifeste (DN-2), la façon
  de placer une unité dans une image (DN-4), l'ordonnancement et l'allocation des identifiants de
  symbole (DN-7 : politique d'émetteur, ADR 0014 § 3.2).
- Normatif : format des unités, bornes des champs, refus obligatoires.
- Fait foi aujourd'hui : paquet V1 (`DOSSIER.md` § 5, `docs/spec/fixtures/v1.json`), BulkV2 (`DOSSIER.md`
  § 4.5), en-tête de bloc FF1 (`crates/fast/src/ff1/packet.rs` l. 1-15 ; `FF1_L3_format.md`
  § 2.6) ; trois cadrages, aucun texte commun (ADR 0014 § 3.3).
- Version : version des paquets « VQ » (ADR 0014 § 2.2, plages) ; l'unité de transport unique
  (seconde moitié de DEC-21, ouverte) aura la sienne.

**DN-2. Format des contenus et manifestes.**
- Couvre : manifeste (cœur et extensions), record, arbre Merkle, SHA-256 final, identité des
  contenus (`manifest_id`, `blob_id`, catalogue D1), déclaration de la famille de reconstruction
  par son identifiant (§ 3).
- Ne couvre pas : le cadrage qui porte le manifeste (ADR 0016 E1), la modulation, la définition
  interne d'une famille de reconstruction (DN-3).
- Normatif : disposition des octets, encodage canonique, identité, extensions critiques ou
  ignorables, refus obligatoires.
- Fait foi aujourd'hui : `DOSSIER.md` § 6, `docs/spec/fixtures/v1.json`, `crates/wire/src/manifest.rs`
  (disposition l. 3-17), `crates/content/src/merkle.rs` (domaines l. 16-18), `RECHERCHE_V3.md`
  § 3 ; pour la suite, ADR 0016 (esquisse).
- Version : octet 8 du manifeste (ADR 0014 § 2.2) ; évolutions ordinaires par extensions
  (ADR 0016 § 2.3).

**DN-3. Familles de reconstruction.**
- Couvre : les codes qui opèrent sur les symboles du transport pour reconstruire un record ou un
  chunk à partir d'un sous-ensemble suffisant (aujourd'hui la fontaine RaptorQ), et les codes qui
  combinent des symboles de plusieurs chunks (réparation entre chunks) ; leurs paramètres ; la
  fonction « identifiant de symbole → symbole ».
- Ne couvre pas : les codes correcteurs d'une trame optique (Reed-Solomon des paquets et du
  bandeau, LDPC de FF1), qui appartiennent à DN-4 ; les algorithmes de décodage et le choix des
  symboles émis (DN-7).
- Normatif : identifiant de famille, définition complète de la fonction « identifiant →
  symbole », paramètres, règles de refus (§ 3).
- Fait foi aujourd'hui : `DOSSIER.md` § 7, RFC 6330 et l'adaptateur `crates/fountain` sur la crate
  `raptorq` 2.0.2 (aucune interopérabilité vérifiée avec une seconde implémentation, `IND-I5-05`).
- Version : un identifiant par famille et par version de sa définition (§ 3.2).

**DN-4. Profils physiques optiques.**
- Couvre : géométrie, marqueurs, en-tête à l'écran, cellule, modulation, codes correcteurs de la
  trame, brouillage, pilotes, placement des unités de transport dans les emplacements d'un état,
  mécanismes de partage entre voies robustes et rapides (arbitrage § 4).
- Ne couvre pas : le contenu du manifeste, la famille de reconstruction, la classe des appareils
  (un profil déclare au plus ses exigences en termes de descripteurs de DN-5 et DN-6).
- Normatif, pour un profil public : tout ce qu'un tiers doit écrire pour émettre ou recevoir ; les
  algorithmes de réception restent non normatifs (ADR 0015 § U1, point 3 ; ADR 0014 § 3.2).
- Fait foi aujourd'hui : P0, `DOSSIER.md` § 4.1 à § 4.3 et ADR 0006 ; FF1 et FF1-H, le code au
  commit cité (ADR 0014 § 3.3) ; ADR 0012 et ADR 0013 pour la recherche.
- Version : identifiant de profil distinct de sa révision, dans l'en-tête commun à l'écran
  (`IND-I3-00`, DEC-27) ; identifiants historiques gelés (ADR 0014 § 1).

**DN-5. Classes de capacités d'émission.**
- Couvre : les descripteurs d'un émetteur (§ 4.1) et les classes nommées qui en sont des
  valeurs ou des plages.
- Ne couvre pas : le récepteur (DN-6) ; aucune capacité transmise par le récepteur ni négociée
  (transmission par l'émetteur de ses propres descripteurs : OUVERT, § 7).
- Normatif : les descripteurs à déclarer dans une déclaration de conformité ou une fiche publiée,
  et l'émetteur minimal du profil universel, 1280 × 720 à 60 Hz, EXIGENCE FERME, défini par sa
  surface physique effective d'émission et ses caractéristiques optiques, écran natif ou fenêtre de
  1280 × 720 pixels physiques sur un écran plus grand, chaque configuration qualifiée séparément
  (complément du 2026-12-06 ; ADR 0015 révisé, § U3, CU-6 et § U8.2 OU-2, qui fait foi) ; la compatibilité avec des écrans inférieurs,
  dont 640 × 480, est un OBJECTIF EXPÉRIMENTAL (même OU-2), non une exigence.
- Fait foi aujourd'hui : ADR 0015 révisé § U3 (EU-REF, EU-N, EU-T, EU-V) ; fiche de
  `INTEROPERABILITY_PLAN.md` § 7.1 (résolution de l'écran, fréquence mesurée, caractérisation de
  l'émetteur : configuration, surface d'émission réellement utilisée et descripteurs physiques et
  optiques du § 4.1).
- Version : liste des descripteurs versionnée avec le chapitre de la spécification qui la reprend.

**DN-6. Classes de capacités de réception.**
- Couvre : les descripteurs d'un récepteur (§ 4.2) et les classes nommées.
- Ne couvre pas : l'émetteur (DN-5) ; aucune capacité transmise par le récepteur ni négociée.
- Normatif : comme DN-5, les descripteurs à déclarer. Le bas d'échelle visé (capture effective
  640 × 360 à 15 images par seconde) est un OBJECTIF EXPÉRIMENTAL de l'ADR 0015 révisé (§ U3 bis
  et § U8.2 OU-1, qui fait foi), et non une exigence normative ; les classes de réception
  obligatoires sont une DÉCISION APRÈS MESURES (même OU-1).
- Fait foi aujourd'hui : ADR 0015 révisé § U3 (RU-REF, RU-W, RU-N, RU-T, RU-A, RU-I, RU-X) ; fiche
  § 7.1 (résolution et cadence demandées et obtenues, distance, tenue) ; « Limites déclarées » de
  `INTEROPERABILITY_PLAN.md` § 6.2.
- Version : comme DN-5.

**DN-7. Optimisations internes des implémentations (non normatives).**
- Couvre : ordonnancement, carrousels, allocation des identifiants de symbole, amorçage,
  égaliseurs, décodeurs, fils, accélérations, formats de stockage et de reprise, adaptation locale
  du récepteur, choix de la bibliothèque qui réalise une famille.
- Ne couvre pas : tout résultat observable exigé par un domaine normatif (octets émis, fichier
  reconstruit, refus obligatoires et leurs diagnostics).
- Normatif : rien (ADR 0014 § 3.2) ; un récepteur est conforme par ses résultats.
- Fait foi aujourd'hui : ADR 0014 § 3.2 (ce qui n'est pas normatif) ;
  `docs/product/SDK_ARCHITECTURE.md` (découpage des crates, frontières proposées).
- Version : versions des crates et de l'API, jamais du protocole.

**DN-8. Niveaux de qualification produit.**
- Couvre : les paliers QP-1 à QP-5 (§ 5), ce qu'ils permettent de dire et les preuves qu'ils
  exigent.
- Ne couvre pas : aucun format ; aucun domaine technique ne dépend d'un palier.
- Normatif : rien dans la spécification ; règles de communication du projet (§ 5).
- Fait foi aujourd'hui : cet ADR ; preuves par renvoi à l'ADR 0015 et à `INTEROPERABILITY_PLAN.md`.
- Version : révision datée de cet ADR.

#### 2.1 Dépendances permises et interdites

« A dépend de B » : le texte normatif de A cite un élément de B, ou l'implémentation de A a besoin
de B. Précisé par délégation, révisable par le propriétaire.

| Domaine | Dépendance permise | Dépendance interdite |
|---|---|---|
| DN-1 | l'étiquette de session dérivée de l'identité du manifeste (DN-2), comme index ; un identifiant de symbole opaque dont DN-3 donne le sens | DN-4 (aucune géométrie, voie, cellule), DN-3 au-delà des bornes déclarées du champ, DN-5, DN-6, DN-7 |
| DN-2 | DN-3 **par identifiant et paramètres seulement** | DN-1 (taille ou découpe dictée par un cadrage : ADR 0016 E1), DN-4, DN-5, DN-6, DN-7 |
| DN-3 | DN-2 (taille de l'objet, record, taille de symbole déclarée) | DN-1 (cadrage), DN-4, DN-5, DN-6, DN-7 |
| DN-4 | DN-1 (porte des unités de transport comme octets opaques) ; l'étiquette reçue du transport, dans un seul sens (`SDK_ARCHITECTURE.md` § 6.2, règle 2) ; ses exigences exprimées en descripteurs de DN-5 et DN-6 | DN-2 au-delà de l'étiquette, DN-3 (aucun alignement sur une famille), DN-7 |
| DN-5, DN-6 | aucune ; chacun se décrit sans l'autre (arbitrage § 2) | l'un de l'autre ; tout domaine qui rendrait des capacités transmises par le récepteur ou négociées |
| DN-7 | tous, sauf dans le code des bibliothèques publiques indépendantes du profil (§ 2.3) | aucun domaine normatif ne dépend de DN-7 |
| DN-8 | lit les résultats de tous | aucun domaine technique ne dépend de DN-8 |

#### 2.2 Couplages actuels contraires à cette indépendance

Relevé dans le code de l'arbre de travail au 2026-12-06, au commit `105fa5a` (fichiers de code
cités non modifiés dans l'arbre de travail, ni par ce lot), et dans
l'audit de protocole § 5.2. Ces couplages sont **tolérés pour les profils expérimentaux
historiques**, dont le format est gelé (ADR 0014 § 1) ; ils sont à lever avant le profil public,
dans le domaine indiqué. Aucun n'est corrigé ici.

| Couplage | Preuve | Domaines | Qui le lève |
|---|---|---|---|
| Taille du manifeste dictée par l'unité de transport : 8 fragments de 32 octets en V1, `payload: [u8; 256]` en BulkV2, case 0 d'un bloc FF1 | audit § 5.2 ; `crates/wire/src/bulk.rs` l. 20 ; `crates/fast/src/ff1/packet.rs` l. 11 ; `crates/sched/src/fast.rs` l. 1362-1380 ; détail : ADR 0016 § 1, point 4 | DN-2 dicté par DN-1 et DN-4 | ADR 0016 (segments) ; unité de transport unique (DEC-21, seconde moitié) |
| Unité de transport de FF1 définie dans la crate de la modulation | `crates/fast/src/ff1/packet.rs` l. 1-15 ; audit § 5.2 | DN-1 inclus dans DN-4 | unité de transport unique |
| `vq-wire` mêle manifeste et Reed-Solomon de la trame P0 | `crates/wire/src/lib.rs` l. 21-22 et l. 30-31 ; RS(96, 60) : `crates/wire/src/rs.rs` l. 381-384 | DN-1 et DN-2 avec DN-4 | `SDK_ARCHITECTURE.md` § 4 (`vq-p0`) |
| Codes LDPC de FF1 alignés sur des symboles de 256 octets : `k = 96 + 2 048·m` | `crates/softfec/src/code.rs` l. 47 ; audit § 5.2 | DN-4 aligné sur la taille de symbole de DN-3 et DN-2 | profil public : taille de symbole tenue hors de la matrice |
| Champ d'identifiant de symbole de 24 bits sur le fil, taille de l'espace d'ESI de RaptorQ | `crates/wire/src/header.rs` l. 12 ; `crates/fast/src/ff1/packet.rs` l. 6 et l. 29 ; `crates/fountain/src/lib.rs` l. 48 | DN-1 dimensionné par DN-3 | borne déclarée du transport (§ 3.3) |
| Carrousel P0 normatif exprimé en voies Haar | `DOSSIER.md` § 7.1 ; audit § 5.2 | DN-1 lié à DN-4 | levé en principe par l'ADR 0014 § 3.2 (ordonnancement non normatif) ; texte à reprendre dans la spécification |

Couplage admis, à écrire dans un seul sens : l'étiquette du manifeste sert de graine au brouillage,
aux pilotes et au bourrage de FF1 (`FF1_L3_format.md` § 2.4 et § 2.5) ; le profil la reçoit du
transport, jamais l'inverse.

#### 2.3 Couplages d'implémentation (DN-7)

DN-7 peut dépendre de tous les domaines, sauf dans le code des bibliothèques publiques qui doivent
rester indépendantes du profil (§ 2.1) : les couplages ci-dessous ne sont pas des dépendances
interdites entre domaines normatifs. Ce sont des couplages d'implémentation qui empêchent ces
bibliothèques (`SDK_ARCHITECTURE.md` § 6.2) ou l'abstraction du moteur de reconstruction demandée
par l'arbitrage § 6 (`SDK_ARCHITECTURE.md` § 6.4, étape MIG-2 bis proposée). Même relevé que le
§ 2.2 ; aucun n'est corrigé ici.

| Couplage | Preuve | Ce qu'il empêche | Qui le lève |
|---|---|---|---|
| L'ordonnanceur connaît la trame P0 et le format FF1 | `crates/sched/src/broadcast.rs` l. 24-25 ; `crates/sched/src/fast.rs` l. 80-82 | une bibliothèque d'émission indépendante du profil | `SDK_ARCHITECTURE.md` § 6.2 (emplacements abstraits) |
| Le récepteur logique embarque le format FF1 | `crates/rx/src/ff1.rs` l. 20-21 | une bibliothèque de réception indépendante du profil | MIG-7 (`SDK_ARCHITECTURE.md` § 4) |
| RaptorQ appelé directement, sans abstraction : types concrets de `vq-fountain`, qui réexporte des types de `raptorq` ; marge K + 2 codée en dur | `crates/rx/src/decode.rs` l. 22 et l. 26-27 ; `crates/sched/src/session.rs` l. 8 ; `crates/fountain/src/lib.rs` l. 36 | la substitution d'une autre famille de DN-3 (arbitrage § 6) | abstraction du moteur, à venir (§ 3.3 et § 3.4 ; MIG-2 bis, `SDK_ARCHITECTURE.md` § 6.4) |

### 3. DN-3 : familles de reconstruction et leur identification

#### 3.1 Ce qui existe aujourd'hui (vérifié dans le code)

| Élément | Fait | Où |
|---|---|---|
| Champ FEC du manifeste V1 | octet 9, une seule valeur admise : 1 = RaptorQ RFC 6330 ; toute autre valeur est refusée (`WireError::Fec`) | `crates/wire/src/manifest.rs` l. 7, l. 40-41, l. 94, l. 132-134 |
| Registre de ce champ | 1 gelé ; `0xF0` à `0xFE` expérimentaux, dans l'ordre ; 2 à `0xEF` réservés à la voie normative (fontaine de remplacement, DEC-28) ; `0x00` et `0xFF` interdits | ADR 0014 § 2.2, ligne « Algorithme FEC du manifeste » |
| Crate `vq-fountain` | adaptateur de la crate `raptorq` épinglée à 2.0.2 ; paramètres fixés et non négociés : T = 256, Z = 1, N = 1, Al = 4, SBN = 0, ESI sur 24 bits ; un décodage réussi n'est « jamais vérifié ici », seule la preuve Merkle authentifie | `crates/fountain/Cargo.toml` ; `crates/fountain/src/lib.rs` l. 3-5 et l. 17-18 ; `DOSSIER.md` § 7 |
| Usage | `vq-rx` et `vq-sched` appellent directement `BlockDecoder` et `BlockEncoder` ; aucune interface de famille, aucun aiguillage sur l'octet 9 hors du refus du parseur | `crates/rx/src/decode.rs` l. 22 ; `crates/sched/src/session.rs` l. 8 |
| Réparation entre chunks | proposition R2-Stripe (XOR de symboles systématiques de même position dans plusieurs chunks) ; format de laboratoire E3 et tirage déterministe des équations dans `vq-wire`, avec vecteurs ; « E3 n'est pas émis » ; aucun solveur dans `crates/rx`, aucune émission dans `crates/sched` (recherche dans les sources des crates et de `apps/`) ; marquée « REPORTÉ » par l'ADR 0012, D5 ; identifiée par la version 3 des paquets « VQ », pas par l'octet FEC | `RECHERCHE_V2.md` § 4.2 et § 4.3 ; `crates/wire/src/e3.rs` l. 1-9, l. 87-90, l. 150-184 ; `docs/spec/fixtures/research_v2.json` |
| Codes par blocs | RS(96, 60) des paquets V1 ; RS(192, 144) de BulkV2 ; RS(32, 24) du bandeau FF1 ; LDPC de FF1, codes 0 à 3 et 4 à 6, identifiés par le quartet faible de l'octet [7] du bandeau | `crates/wire/src/rs.rs` l. 381-384 ; `DOSSIER.md` § 4.5 ; `crates/fast/src/ff1/banner.rs` l. 1 ; `crates/softfec/src/code.rs` l. 64-69 et l. 91-92 |

Classement (précisé par délégation, révisable par le propriétaire) : les codes par blocs
ci-dessus corrigent une trame optique ; ils relèvent de DN-4 et de l'identifiant du profil, pas de
l'identification des familles de reconstruction. Un code de la liste de l'arbitrage § 6 qui opère
sur des symboles du transport (par exemple un code produit entre chunks) relève de DN-3 ; un code
qui opère à l'intérieur d'un état optique relève de DN-4. Un mécanisme qui ferait les deux se
décompose en deux identifiants.

#### 3.2 Mécanisme d'identification dans les futurs formats

Exigence (arbitrage § 6, tranché par le propriétaire le 2026-12-06) : « un mécanisme
d'identification explicite des familles de codes dans les futurs formats du protocole ». Forme
retenue, précisée par délégation, révisable par le propriétaire ; son application au manifeste V2
est écrite dans l'ADR 0016 (§ 2.6 et § 7) :

1. **Identifiant de famille.** L'octet 9 du manifeste (« algorithme FEC » en V1) identifie la
   famille de reconstruction **principale**, celle qui suffit seule à reconstruire chaque chunk.
   Même position, même registre (ADR 0014 § 2.2) ; 1 garde pour toujours le sens « RaptorQ RFC 6330
   avec les paramètres de `DOSSIER.md` § 7 ». La plage 2 à `0xEF`, que l'ADR 0014 décrit comme
   « fontaine de remplacement, DEC-28 », est lue comme celle de toute famille principale de
   remplacement, fontaine ou non : lecture précisée par délégation, révisable par le propriétaire,
   sans modifier l'ADR 0014 (valeurs et plages inchangées).
2. **Version.** Un identifiant désigne une famille **et** une version de sa définition. Tout
   changement incompatible (fonction « identifiant de symbole → symbole », paramètres implicites,
   taille de symbole admise) prend un identifiant neuf (G1, G3) ; aucun champ de version séparé.
3. **Paramètres propres à la famille.** Ceux que la définition fixe ne voyagent pas. Une famille
   qui a besoin de paramètres déclarés les porte dans une extension **critique** du manifeste, de
   longueur bornée, dont la définition de la famille fixe l'encodage unique. Pour la famille 1,
   cette extension est absente.
4. **Familles complémentaires** (par exemple une réparation entre chunks). Elles se déclarent par
   une extension du manifeste et voyagent dans des unités de transport d'un type propre. Par
   définition (précisé par délégation, révisable par le propriétaire), une famille complémentaire
   n'est jamais indispensable : la famille principale suffit, ce qui respecte l'arbitrage § 1
   (« Aucune partie indispensable du fichier ne doit être exclusivement accessible aux récepteurs
   haut de gamme »), et l'extension est **ignorable**. Une famille indispensable est une famille
   principale et prend l'octet 9.
5. **Récepteur qui ne connaît pas la famille principale, ou ses paramètres** : refus propre, avant
   toute allocation qui dépend de la famille, avec un diagnostic qui nomme l'identifiant (niveaux
   N4 et N5 de `INTEROPERABILITY_PLAN.md`) ; aucun état de session créé, rien d'écrit ; les
   symboles de cette étiquette restent dans le tampon borné d'avant manifeste et expirent (ADR 0016
   § 4, point 5). **Jamais d'essai à l'aveugle** : un récepteur n'essaie aucun décodeur d'une autre
   famille sur ces symboles et ne suppose aucune famille par défaut. Famille complémentaire
   inconnue : ignorée, la réception continue avec la famille principale.
6. **Plages.** Aucun identifiant n'est attribué ici. Un prototype prend la plus petite valeur
   libre de `0xF0` à `0xFE` et l'inscrit en « Attributions postérieures » de l'ADR 0014 dans le
   commit de son code ; les valeurs 2 à `0xEF` ne s'attribuent que par la voie normative (ADR 0014
   § 2.3). Un identifiant expérimental qui réussit est réattribué sous une valeur neuve.
7. **Un seul endroit.** La famille se lit dans le manifeste, jamais déduite du profil optique ni
   du cadrage : un même manifeste garde sa famille sur P0, FF1 ou un profil futur.

#### 3.3 Frontière entre format et implémentation

L'abstraction du moteur de codage et de reconstruction dans le code est un **travail à venir**
(arbitrage § 6) ; elle n'est pas écrite ici. Elle devra respecter cette frontière (précisé par
délégation, révisable par le propriétaire) :

| Ce que le format voit (normatif) | Ce que l'implémentation cache (DN-7) |
|---|---|
| identifiant de famille et ses paramètres déclarés | bibliothèque utilisée (aujourd'hui `raptorq` 2.0.2), sa version, ses options de compilation |
| fonction « identifiant de symbole → symbole » pour chaque record, entièrement définie par la famille et le manifeste | algorithme de décodage (élimination, inactivation, effeuillage), nombre de tentatives, marge au-delà de K (aujourd'hui K + 2, `crates/rx/src/decode.rs` l. 26-27) |
| taille de symbole déclarée et bornes de l'identifiant de symbole que le transport admet (24 bits aujourd'hui) | choix et ordre des symboles émis (politique d'émetteur, ADR 0014 § 3.2) |
| vérification du résultat par Merkle et SHA-256, quelle que soit la famille | mémoire, accès disque, parallélisme, reprise |
| refus propre d'une famille inconnue (§ 3.2, point 5) | instrumentation et diagnostics internes |

Une famille dont l'espace d'identifiants de symbole dépasse la borne d'un cadrage ne peut pas être
portée par ce cadrage ; la spécification l'écrit pour chaque couple (cadrage, famille). Les
grandeurs propres à RaptorQ (K + 2, ESI, K') n'apparaissent dans aucun texte normatif de DN-1,
DN-2 ou DN-4 ; un critère qui les emploie (par exemple CU-9 de l'ADR 0015, qui compte `K + 2`) le
fait pour la famille 1 et se relit pour toute autre famille.

#### 3.4 RaptorQ et les familles à étudier

- **RaptorQ est conservé pour le développement et les bancs** (tranché par le propriétaire le
  2026-12-06, arbitrage § 6). Il ne devient pas une dépendance irréversible : l'identifiant 1 reste
  gelé avec son sens, aucun domaine normatif autre que DN-3 ne le suppose (§ 3.3), et l'abstraction
  à venir permettra d'en substituer d'autres.
- **Familles à étudier** (arbitrage § 6) : RaptorQ, codes LT, Sparse RLNC, codes à réparation
  locale, codes produits, notre architecture de réparation entre chunks, d'autres alternatives
  documentées ; comparaison « en débit utile, taux de redondance, complexité, mémoire, accès disque
  et comportement de fin de transfert ». Étude **à venir, NOT RUN** ; cet ADR ne conclut rien sur
  leurs performances.
- **Choix du code obligatoire du profil public** : DÉCISION APRÈS MESURES, qui « devra tenir
  compte des performances, de l'interopérabilité et de la situation juridique » (arbitrage § 6) ;
  condition préalable CU-13 de l'ADR 0015 ; conclusions documentaires (jamais une expertise
  juridique) dans `research/reports/PI_codes_de_reconstruction.md`.

### 4. DN-5 et DN-6 : classes de capacités

Règles (arbitrage § 2, tranché par le propriétaire le 2026-12-06) : les capacités d'émission et de
réception se décrivent **séparément** ; le profil évolue vers des écrans plus grands et plus
rapides « sans imposer de plafond architectural inutile » ; applications et bibliothèques
s'adaptent « à la surface disponible et à la fréquence réellement exploitable ». Précisions par
délégation, révisables par le propriétaire :

- une capacité n'est **jamais transmise par le récepteur ni négociée** ; l'émetteur connaît la
  sienne, le récepteur la sienne, et chacun s'adapte seul ;
- aucune borne d'un format ne plafonne inutilement la surface, la définition ou la cadence
  (arbitrage § 2) ; toute borne liée à l'afficheur se justifie par écrit dans le domaine qui la
  pose, et les bornes de sécurité de la réception sont connues avant allocation (ADR 0016 E7) ;
- un descripteur se déclare **mesuré** (avec sa méthode) ou **nominal** (annoncé par le système) ;
  seule une valeur mesurée sert à juger un critère ; la méthode de mesure de chaque descripteur
  reste à écrire (NOT RUN).

#### 4.1 Descripteurs obligatoires d'un émetteur

| Descripteur | Définition |
|---|---|
| Surface réellement disponible | pixels où l'émetteur peut dessiner, après barres du système, cadre de fenêtre, zones réservées ; largeur et hauteur |
| Définition | pixels physiques de l'afficheur et échelle d'affichage du système |
| Cadence réellement exploitable | états distincts effectivement présentés par seconde, mesurée (par exemple 74,973 Hz et non « 75 Hz », `INTEROPERABILITY_PLAN.md` § 7.1), avec états sautés ou déchirés comptés (ADR 0015, CU-6) |
| Orientation | portrait ou paysage, et changement d'orientation possible pendant l'émission |
| Type d'afficheur | écran fixe, écran de smartphone, fenêtre de navigateur, vidéoprojecteur, écran de dimensions inhabituelles (arbitrage § 2) |
| Dimensions physiques de la surface émettrice | largeur et hauteur, en millimètres, de la surface réellement disponible (fenêtre comprise), mesurées ou déduites des dimensions de l'afficheur |
| Pas de pixel | distance entre centres de deux pixels physiques voisins, en millimètres, horizontale et verticale |
| Luminance | luminance du blanc et du noir émis sur la surface, en candelas par mètre carré, et réglage de luminosité en cours |
| Comportement optique | technologie de l'afficheur (par exemple LCD, OLED, projection), revêtement brillant ou mat, mode HDR ou SDR, réglage automatique de la luminosité, modulation du rétroéclairage quand elle est connue |

Les quatre dernières lignes sont ajoutées après le complément du propriétaire du 2026-12-06
(`docs/DIRECTIVE_2026-12-06_arbitrage_profil_universel.md`, dernière section, cité « complément du
2026-12-06 » : « L'émetteur minimal doit être défini par sa surface physique effective d'émission et
ses caractéristiques optiques, pas uniquement par la résolution native de l'écran. ») ; leur liste
et leurs définitions sont précisées par délégation, révisables par le propriétaire, et leurs
méthodes de mesure restent à écrire (NOT RUN, `QUAL-I2-05`). Une fenêtre de 1280 × 720 pixels
physiques ouverte sur un écran plus grand se décrit par ces mêmes descripteurs : sa surface
réellement disponible et ses dimensions physiques sont celles de la fenêtre, sa définition, son pas
de pixel, sa luminance et son comportement optique ceux de l'écran qui la porte.

#### 4.2 Descripteurs obligatoires d'un récepteur

| Descripteur | Définition |
|---|---|
| Résolution nominale | définition et cadence demandées et obtenues ; jamais suffisante seule (arbitrage § 1) |
| Surface effective capturée | pixels du capteur occupés par la surface utile de l'émetteur, et échelle s en pixels de mode par pixel d'écran (ADR 0015 § U3) |
| Résolution optique réelle | plus petit détail de l'écran effectivement résolu, après optique, mise au point, dématriçage et traitement de l'image |
| Bruit | bruit de la capture sur les niveaux émis, dans les conditions déclarées |
| Cadence utile | images par seconde réellement livrées au décodeur |
| Compression | codec et débit binaire quand la source est compressée (MJPEG, flux vidéo, lunettes) |
| Mouvement | tenue (main, support, porté), flou de bougé, obturateur déroulant |
| Capacités de calcul | coût de la chaîne de réception rapporté à la cadence (grandeur R_calc de CU-4, ADR 0015) |

#### 4.3 Rattachement des classes nommées

Les classes nommées de l'ADR 0015 révisé (§ U3 : RU-REF, RU-W, RU-N, RU-T, RU-A, RU-I, RU-X ;
EU-REF, EU-N, EU-T, EU-V, et celles qu'ajoutera une révision ultérieure) sont des valeurs ou des plages de ces descripteurs. L'ADR 0015
révisé fait foi, avec le statut qu'il donne à chacun (§ U8.2) : bas d'échelle visé, capture
effective 640 × 360 à 15 images par seconde, OBJECTIF EXPÉRIMENTAL (§ U3 bis, OU-1) ; émetteur
minimal, 1280 × 720 à 60 Hz, défini par sa surface physique effective d'émission et ses
caractéristiques optiques (écran natif ou fenêtre sur un écran plus grand, configurations
qualifiées séparément, complément du 2026-12-06), EXIGENCE FERME (§ U3, CU-6, OU-2) ; compatibilité expérimentale
avec des écrans inférieurs, dont 640 × 480, OBJECTIF EXPÉRIMENTAL (OU-2) ; aucun plafond
architectural inutile, EXIGENCE FERME (OU-2) ; tableau des cibles indicatives de débit utile par
mode de capture (§ U3 bis), cibles de recherche et de qualification et non des seuils ; classes de
réception obligatoires, DÉCISION APRÈS MESURES (OU-1). Cet ADR n'en fixe ni n'en modifie aucun.

### 5. DN-8 : paliers de qualification produit

Les cinq paliers sont nommés par le propriétaire (arbitrage § 3, tranché le 2026-12-06). Leurs
définitions, ce qu'ils autorisent à dire et les preuves d'entrée sont précisés par délégation,
révisables par le propriétaire, sauf les mentions rattachées à un paragraphe de l'arbitrage. QP-1
à QP-3 qualifient une version ; QP-4 et QP-5 qualifient un profil, revendiqué par une version.
Règles communes :

- toute performance publiée garde son étiquette et sa catégorie (`INTEROPERABILITY_PLAN.md`
  § 7.2) ; un débit d'émission n'est jamais présenté comme un débit de réception, un rejeu ou une
  rafale jamais comme une réception temps réel (ADR 0014 § 4) ;
- **la première publication expérimentale n'attend pas les objectifs de débit** (arbitrage § 3,
  EXIGENCE FERME) ;
- **aucun profil n'est dit qualifié pour le grand public sans évaluation du confort visuel**
  (arbitrage § 5, EXIGENCE FERME) ; les démonstrations Web exigent une action volontaire avant le
  signal et un arrêt immédiatement accessible (même paragraphe) ;
- **aucun binaire n'est publié avant validation des dépendances, de la sécurité et des conditions
  de distribution** (arbitrage § 9, EXIGENCE FERME).

| Palier | Définition | Autorise à dire | Interdit de dire | Preuves pour y entrer (par renvoi) |
|---|---|---|---|---|
| QP-1 Prototype de recherche | code et documents publics ou non, profils expérimentaux historiques ou de recherche | « prototype de recherche », « profil expérimental », résultats étiquetés | « standard », « universel », « compatible VORQALUX », « qualifié », « produit utilisable » ; tout débit sans étiquette ni catégorie | règles d'honnêteté de l'ADR 0014 § 4 |
| QP-2 Première version publique expérimentale | première version numérotée publiée pour être essayée par des tiers (binaire, paquet ou bibliothèque sur un registre), présentée comme expérimentale | « version expérimentale », profils et limites listés, NOT RUN listés | « qualifié », « grand public », « universel », « compatible VORQALUX » | validations de l'arbitrage § 9 ; N1 et N2 sur chaque profil livré ; fiche § 7.1 pour toute performance annoncée ; aucun seuil de débit |
| QP-3 Produit utilisable | version dont l'usage annoncé (classes d'émetteurs et de récepteurs, tailles de fichiers) est tenu de bout en bout | « utilisable pour » cet usage, sur ces classes, avec ses fiches | « universel », « compatible VORQALUX », « qualifié pour le grand public » sans l'évaluation du confort visuel | essais de transferts complets, de reprise persistante, d'endurance et de consommation thermique (arbitrage § 3) ; N6 sur l'appareil ; N7 pour chaque couple annoncé ; N4 contre les versions publiées ; pour toute qualification grand public, évaluation du confort visuel (arbitrage § 5 : « Aucun profil ne doit être présenté comme qualifié pour le grand public sans évaluation appropriée. ») |
| QP-4 Profil universel qualifié | profil désigné comme profil universel par l'ADR séparé de l'ADR 0015 § U9, point 7 | « profil universel qualifié » ; « compatible VORQALUX » selon la gouvernance de DEC-43, encore ouverte | toute qualification d'un autre profil par ricochet | critères de l'ADR 0015 (révisé) tenus, OU fermés, CU-13 levée, deux récepteurs physiques et N8 (§ U6) ; spécification et implémentation indépendante (CU-10) ; N1 à N8 ; évaluation du confort visuel (CU-12 et § U8.2 OU-5 de l'ADR 0015 révisé) |
| QP-5 Profil haute performance qualifié | profil rapide qualifié, émis à côté du type universel dans un flux public conforme (ADR 0015 § U1, point 2) | « profil haute performance qualifié », avec ses débits publiés dans leur catégorie | un débit hors de la réception temps réel réelle ; une qualification sans profil universel qualifié dans le même flux | critères écrits avant les mesures (arbitrage, préambule) et non encore rédigés ; débit de produit (ADR 0015 révisé, § U8.2 OU-3, qui fait foi : OBJECTIF EXPÉRIMENTAL, atteinte déclarée par DÉCISION APRÈS MESURES sur un couple écran-caméra grand public performant nommé) ; rattachement de ce débit à QP-5 précisé par délégation, révisable par le propriétaire (voir OUVERT, § 7) ; essais du § 3 de l'arbitrage ; confort visuel (CU-12) ; condition de propriété intellectuelle (CU-13) |

**Où se situe le projet au 2026-12-06 : QP-1.** Justification :

- le dépôt source est public depuis le 2026-12-06 sous la mention « prototype de recherche »,
  profils expérimentaux (`docs/product/OPEN_SOURCE_STRATEGY.md` § 4.2) ; **aucun binaire ni paquet
  n'est publié** (`docs/product/DISTRIBUTION_PLAN.md` l. 5) : QP-2 n'est pas atteint ;
- tous les profils sont expérimentaux historiques (ADR 0014 § 1) ; aucun candidat au profil
  universel n'est démontré (ADR 0015, « Candidats connus ») ;
- les seules réceptions temps réel sur un appareil sont deux transferts P0 sur un Galaxy S24+
  tenu à la main, une exécution chacun (MESURE) : 1 Mio (`research/reports/M3_physique_essai1.md`)
  et 4 Mio avec arrêt forcé et reprise, 11,3 Kio/s (`research/reports/M3_physique_essai2.md`) ; les
  transferts FF1 de la séance B sont des MESURES physiques décodées hors ligne sur PC, et leur
  temps réel sur le téléphone est NOT RUN (`INTEROPERABILITY_PLAN.md`, Q-N7-01 et Q-N7-02) ;
- second récepteur physique, réception simultanée, évaluation du confort visuel, examen juridique
  de RaptorQ : NOT RUN.

### 6. Extensions, profils expérimentaux, identifiants historiques

- **Les nouvelles extensions sont versionnées et documentées** (arbitrage § 8, tranché par le
  propriétaire le 2026-12-06). Précisé par délégation, révisable par le propriétaire : chaque
  extension a un identifiant pris dans une plage de l'ADR 0014 § 2.2 (ou, pour le manifeste, dans
  les plages proposées par l'ADR 0016 § 2.3, à fixer par la spécification), une classe
  critique ou ignorable déclarée une fois pour toutes (ADR 0014 § 3.1), une définition écrite avec
  un encodage unique, des vecteurs positifs et négatifs ; une extension expérimentale est inscrite
  dans l'ADR du lot qui l'emploie et en « Attributions postérieures » de l'ADR 0014.
- **Les profils expérimentaux restent possibles sans compromettre l'interopérabilité du profil
  public** (arbitrage § 8). Moyens déjà décidés, rappelés par renvoi : plages expérimentales et
  d'usage privé (ADR 0014 § 2.2), interdiction d'emprunter l'espace d'un profil expérimental (G2),
  type universel toujours présent dans un flux public conforme (ADR 0015 § U1, point 2), prototype
  compilé derrière `experimental` et refusé sans `allow_experimental` (ADR 0016 § 4). Le profil
  public ne doit pas « inutilement empêcher l'introduction ultérieure de profils plus efficaces »
  (arbitrage § 4) : c'est l'objet de l'identifiant de profil de DN-4 et des classes critique ou
  ignorable.
- **Les identifiants historiques restent gelés** (arbitrage § 8) : gel décidé par délégation le
  2026-12-06, validé par le propriétaire le même jour (arbitrage, préambule) ; règles et inventaire
  dans l'ADR 0014 § 1 et § 2, non recopiés.

### 7. Tranché, précisé, ouvert

| Point | Origine | Statut |
|---|---|---|
| Le protocole public n'est pas un profil optique ; il survit aux changements de modulation, de codes et de matériel | tranché par le propriétaire le 2026-12-06 (arbitrage § 8) | EXIGENCE FERME |
| Huit domaines distincts | tranché par le propriétaire le 2026-12-06 (arbitrage § 8) | EXIGENCE FERME |
| Numérotation DN-1 à DN-8, contenu des domaines, table des dépendances (§ 2) | précisé par délégation, révisable par le propriétaire | EXIGENCE FERME pour la suite des documents, révisable |
| Levée des couplages du § 2.2 | précisé par délégation, révisable par le propriétaire | EXIGENCE FERME avant le profil public ; aucune pour les profils historiques |
| Levée des couplages d'implémentation du § 2.3 | précisé par délégation, révisable par le propriétaire ; pour RaptorQ, abstraction exigée par l'arbitrage § 6 | EXIGENCE FERME avant des bibliothèques publiques indépendantes du profil ; abstraction : travail à venir |
| Identification explicite des familles de codes dans les futurs formats | tranché par le propriétaire le 2026-12-06 (arbitrage § 6) | EXIGENCE FERME |
| Forme du mécanisme (octet 9, version par identifiant, extension critique de paramètres, familles complémentaires ignorables, refus sans essai à l'aveugle, § 3.2) | précisé par délégation, révisable par le propriétaire | EXIGENCE FERME pour les prototypes et la spécification, révisable |
| RaptorQ conservé pour le développement et les bancs, sans dépendance irréversible ; abstraction du moteur | tranché par le propriétaire le 2026-12-06 (arbitrage § 6) | EXIGENCE FERME ; abstraction : travail à venir |
| Code obligatoire du profil public | arbitrage § 6 | DÉCISION APRÈS MESURES (étude à venir et rapport de propriété intellectuelle) |
| Performances des familles à étudier | arbitrage § 6 | conduite de l'étude : EXIGENCE FERME de travail (ADR 0015 révisé § U8, « Consignes de travail », classement confirmé par le propriétaire le 2026-12-06 (complément) ; abandon justifié d'une piste démontrée inefficace : même paragraphe) ; résultats : OBJECTIF EXPÉRIMENTAL de l'étude à venir, NOT RUN |
| Capacités d'émission et de réception décrites séparément ; pas de plafond architectural inutile | tranché par le propriétaire le 2026-12-06 (arbitrage § 2) ; séparation émission et réception : décidée par délégation le 2026-12-06, validée par le propriétaire le même jour (arbitrage, préambule) | EXIGENCE FERME |
| Descripteurs du § 4.1 et du § 4.2 | énumérés par l'arbitrage § 1 et § 2 ; émetteur défini par sa surface physique effective d'émission et ses caractéristiques optiques (complément du 2026-12-06) ; définitions, descripteur « résolution nominale » et descripteurs physiques et optiques de l'émetteur (dimensions physiques, pas de pixel, luminance, comportement optique) précisés par délégation, révisables par le propriétaire | EXIGENCE FERME pour les déclarations ; méthodes de mesure à écrire |
| Les cinq paliers | tranché par le propriétaire le 2026-12-06 (arbitrage § 3) | EXIGENCE FERME |
| Définitions, discours permis et interdits, preuves d'entrée (§ 5) | précisé par délégation, révisable par le propriétaire | EXIGENCE FERME, révisable |
| Débit de produit (1 Mio/s utile soutenu sur un couple écran-caméra grand public performant) parmi les preuves d'entrée de QP-5 | objectif : arbitrage § 3, statut dans l'ADR 0015 révisé (§ U8.2 OU-3), qui fait foi ; premier objectif de produit et non exigence bloquante : confirmé par le propriétaire le 2026-12-06 (complément) ; rattachement à QP-5 : précisé par délégation, révisable par le propriétaire | OBJECTIF EXPÉRIMENTAL ; atteinte : DÉCISION APRÈS MESURES ; rattachement au palier : OUVERT (ci-dessous) |
| Première publication expérimentale sans attendre les objectifs de débit | tranché par le propriétaire le 2026-12-06 (arbitrage § 3) | EXIGENCE FERME |
| Aucun profil qualifié pour le grand public sans évaluation du confort visuel | tranché par le propriétaire le 2026-12-06 (arbitrage § 5) | EXIGENCE FERME |
| Extensions versionnées et documentées ; profils expérimentaux possibles | tranché par le propriétaire le 2026-12-06 (arbitrage § 8) | EXIGENCE FERME |
| Identifiants historiques gelés | décidé par délégation le 2026-12-06, validé par le propriétaire le même jour (arbitrage, préambule) | EXIGENCE FERME |

**OUVERT, au propriétaire** : rattachement du débit de produit (1 Mio/s utile soutenu) au palier
QP-3, ou seulement au palier QP-5 (cet ADR ne l'attache qu'à QP-5, par l'ADR 0015 révisé) ; usage de
la mention « compatible VORQALUX » (DEC-43) ; forme d'une mise en garde de photosensibilité dans
une version expérimentale, avant l'évaluation du confort visuel ; transmission éventuelle, par
l'émetteur et dans le flux, de ses propres descripteurs à titre d'information ignorable (jamais par
le récepteur ni par négociation, § 4).

**OUVERT, à la spécification et aux lots qui la préparent** : méthodes de mesure des descripteurs
du § 4 ; critères du palier QP-5, à écrire avant toute mesure ; numéros des extensions de famille
(ADR 0016 § 7) ; bornes de l'identifiant de symbole de l'unité de transport unique ; règle, pour
chaque couple (cadrage, famille), de compatibilité des bornes (§ 3.3).

## Alternatives écartées

- **Spécifier le protocole profil par profil**, chaque profil optique portant son transport, son
  manifeste et son code : contraire à l'arbitrage § 8 ; c'est l'état actuel de FF1, que le § 2.2
  relève comme un couplage.
- **Déduire la famille de reconstruction du profil optique ou du cadrage** : un même manifeste
  changerait de sens selon l'écran qui l'émet, et un nouveau code imposerait un nouveau profil.
- **Essayer les décodeurs connus jusqu'à ce que l'un réussisse** : résultat non déterministe,
  coût de calcul sans borne, faux succès possibles avant la vérification Merkle, diagnostic
  impossible (N4, N5).
- **Un champ de version de famille séparé de son identifiant** : deux octets pour une
  information que la règle G3 donne déjà (changement incompatible, identifiant neuf).
- **Paramètres de famille dans l'en-tête fixe du manifeste** : place payée par toutes les
  familles, même celles qui n'en ont pas, et changement d'en-tête à chaque famille nouvelle.
- **Classes de capacités par couple émetteur et récepteur** : contraire à l'arbitrage § 2 ; le
  nombre de couples croît comme le produit des classes.
- **Capacités annoncées par le récepteur** : canal de retour, exclu par les invariants.
- **Aligner les paliers QP sur les niveaux N** : un niveau N est un essai technique ; un palier dit
  ce qu'on peut affirmer et combine plusieurs niveaux avec des conditions non techniques
  (dépendances, sécurité, distribution, confort, propriété intellectuelle).

## Conséquences

**Ne change pas** : aucun code, aucun format, aucun registre, aucun identifiant ; les ADR 0012,
0013 et 0014 ; les binaires et le registre de la séance G ; aucune publication de binaire.

**Change dans les textes** : l'ADR 0016 porte l'identification de la famille de reconstruction
(son § 2.6 et son § 7, révisés dans le même lot) ; la spécification `1.0-draft` (`IND-I5-01`) se
découpe selon DN-1 à DN-6, DN-7 en annexe informative, DN-8 hors spécification ; la déclaration de
conformité (`INTEROPERABILITY_PLAN.md` § 6.2) et la fiche publiée (§ 7.1) emploient les
descripteurs du § 4.

**Travaux ouverts** :

| Travail | Ce que cet ADR lui apporte | État |
|---|---|---|
| Comparaison des familles de codes (arbitrage § 6 ; `REC-CODES-01`) | liste et grandeurs de comparaison du § 3.4 ; aucun résultat attendu d'avance | à venir, NOT RUN |
| Abstraction du moteur de reconstruction dans le code (arbitrage § 6 ; `IND-I1-26`) | frontière du § 3.3 ; couplages du § 2.3 | à venir, NOT RUN |
| Rapport de propriété intellectuelle | `research/reports/PI_codes_de_reconstruction.md` (même lot) ; conclusions documentaires seulement | condition CU-13 de l'ADR 0015 |
| `IND-I5-05` | interopérabilité RaptorQ avec une seconde implémentation ; l'octet 9 devient l'identifiant de famille | TODO |
| Prototype du manifeste V2 (`IND-I1-23`) et identifiant explicite de famille (`IND-I1-27`) | contrôle de la famille avant toute allocation, diagnostic qui nomme l'identifiant, vecteur « famille inconnue » | TODO |
| `IND-I3-00` | identifiant de profil de DN-4, distinct de sa révision | TODO |
| Unité de transport unique (DEC-21, seconde moitié ; `IND-I1-24`) | levée des couplages DN-1 et DN-4 du § 2.2 ; bornes de l'identifiant de symbole | TODO |
| Outils de caractérisation du confort visuel (arbitrage § 5) | condition des paliers QP-3 à QP-5 pour le grand public | à venir, NOT RUN |
| Plan d'évaluation du partage robuste et rapide, frontière de Pareto (arbitrage § 4) | mécanismes de partage rangés dans DN-4 | à venir, NOT RUN |
| Réception sur ordinateur par webcam (arbitrage § 7) | descripteurs du § 4.2 à renseigner pour la classe RU-W | à venir, NOT RUN |
| Expérience à deux récepteurs | `research/reports/DEUX_RECEPTEURS_protocole.md` (même lot) ; descripteurs du § 4.2 pour chaque récepteur | NOT RUN |
| Méthodes de mesure des descripteurs (`QUAL-I2-05`) | § 4 | à écrire |
| Critères du palier QP-5 | § 5 ; à écrire avant toute mesure | à écrire |
