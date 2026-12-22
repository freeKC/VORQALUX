# ADR 0022 : petits contenus reçus plus vite, bourrage connu du récepteur, sans changer le format émis

Date : 2026-12-22 ; révisé le même jour après relecture adverse.

Statut : **proposé**. La relecture adverse conclut « suivre la recommandation, avec réserves » (aucun
constat bloquant) ; ses constats sont traités ici. Une seule question est à trancher avant de coder
(Q1). Répond à la décision du propriétaire du 2026-12-22 : « ok pour un format dont le nombre de
morceau varie en fonction de la taille du fichier, attention, il faut que le format permette d'etre
retro compatible. »

Portée : un texte. **Aucun code, aucun format en service, aucun registre, aucun identifiant n'est
modifié ni attribué.** Rien n'a été compilé ni exécuté dans le dépôt pour ce texte.

## À lire d'abord

- **Cette proposition ne change PAS le format.** Ce n'est donc pas, à la lettre, « un format dont le
  nombre de morceaux varie » : l'émetteur montre toujours les symboles d'un bloc de 256 Kio.
- **Elle obtient l'effet demandé pour les contenus de moins de 256 Kio** : le récepteur nouveau attend
  un nombre de symboles proportionnel à la taille, 1 au lieu de 1 024 pour un texte de 55 octets.
- **La compatibilité est gardée dans les deux sens** : un récepteur nouveau lit les émetteurs déjà
  installés, avec le gain ; un récepteur ancien lit les émissions comme aujourd'hui.
- **Ce qu'elle ne résout pas** : les fichiers de 256 Kio et plus ; les récepteurs non mis à jour, qui
  garderont la durée actuelle ; la lenteur du canal lui-même.
- **La question à trancher avant de coder** : garder le format actuel et n'améliorer que les
  applications qui reçoivent (Q1) ? Recommandation : oui.

## Contexte

Faits lus dans le code au commit `c2cd515`. Les fichiers de réception, le manifeste et l'ordonnanceur
cités sont identiques, fins de ligne ignorées, dans les instantanés publics `windows-v0.3.1` et
`ios-v0.3.2-3`. Android 0.3.4 n'a pas d'étiquette : l'instantané public du 2026-12-20 est identique
aussi. Aucun binaire publié n'a été examiné.

### 1. La mesure

MESURE du 2026-12-22, bilan de l'application Windows : texte de 55 octets, téléphone vers webcam
1920 × 1080 à 30 images par seconde.

| Champ du bilan | Valeur | Lecture |
|---|---:|---|
| `time.attach_ms`, `time.complete_ms` | 13 600 ; 49 346 | 35,7 s entre l'accord et la fin |
| `progress.symbols_needed` | 1 024 | un bloc entier pour 55 octets |
| `ingest.symbols_buffered` | 75 | déjà reçus au moment de l'accord |
| `ingest.symbols_stored` | 953 | reçus ensuite, soit 26,7 par seconde |
| `rx_counters.symbols_unique` | 1 028 | 75 + 953 ; décodage réussi au premier essai |
| `throughput.window.new_symbols_per_s` | 24,4 | sur les 5 dernières secondes |
| `rx_counters.symbol_conflicts`, `quarantines` | 0 ; 0 | aucun symbole corrompu constaté |

**D'où viennent les blocs perdus.** `blocks.shown` = 2 145 et `blocks.decoded` = 421, soit 80,4 % de
perte (`loss_decoded_states`). Par type (`sources[0].types`) :

| Type | États | Blocs montrés | Blocs décodés |
|---|---:|---:|---:|
| c6:0 | 246 | 492 | 421 (85,6 %) |
| c4:3 | 29 | 174 | 0 |
| c2:3 | 33 | 858 | 0 |
| c2:2 | 23 | 621 | 0 |

La webcam lit donc bien le type c6:0 et aucun des trois autres : 96 % des blocs perdus sont des types
qu'elle ne sait pas lire. Le dénominateur ne compte que les états vus ; avec les 460 états jamais vus,
la perte est de 97,1 % (`loss_with_lost_states`).

**D'où vient le débit.** Un état c6:0 portait ici 2 blocs, soit 5 symboles et le manifeste. Le
téléphone émet 5 états c6:0 sur 16 (`TxSettings.kt` l. 105) à 20 états par seconde : 31,25 symboles
lisibles par seconde, dont 85,6 % lus, soit 26,7. Le calcul retrouve la mesure.

### 2. Ce que porte un bloc

1. Tout morceau de fichier (chunk) occupe un record de 262 144 octets, plus une preuve Merkle s'il y a
   plusieurs morceaux (`crates/wire/src/manifest.rs` l. 213 à 222). De 0 à 256 Kio : K = 1 024 symboles.
2. Le record est fait des données, de zéros jusqu'à 262 144, puis de la preuve, sans en-tête ni
   longueur (`crates/content/src/prepare.rs` l. 420 à 434 ; `docs/spec/DOSSIER.md` § 6, l. 141).
3. Les récepteurs publiés refusent déjà un bourrage non nul (`crates/content/src/merkle.rs` l. 121 à
   127).
4. Le manifeste donne la taille, donc la longueur de chaque morceau (`manifest.rs` l. 225 à 239).

### 3. Ce que montre l'émetteur

1. Le bloc 0 de chaque état porte le manifeste **et** m - 1 symboles (`crates/sched/src/fast.rs` l. 851
   et l. 880), soit 2 en c6:0.
2. En session à types mêlés (téléphones, Windows, Web « standard » et « rapide »), le tour de départ est
   tiré au hasard (l. 464 à 468) : presque toujours des symboles de réparation dès le premier état.
3. En session à **un** type (Web « webcam », `c6:0x16`, non proposée par le site), les symboles source
   passent d'abord, dans l'ordre.
4. Les morceaux d'une même fenêtre sont servis à égalité (l. 752 à 788).

### 4. Ce que fait le récepteur

1. Il garde les symboles reçus avant l'accord, puis les verse dans la session
   (`crates/rx/src/receiver.rs` l. 462 à 471 et l. 712 à 728).
2. Il ne tente rien avant K symboles (`crates/rx/src/session.rs` l. 1233 et l. 1636 ;
   `crates/rx/src/decode.rs` l. 190).
3. Il vérifie la preuve Merkle (`decode.rs` l. 88 à 96), puis le SHA-256 du fichier entier avant de
   publier (`session.rs` l. 1897 à 1910).
4. Le décodeur `raptorq` 2.0.2 ne distingue pas l'origine des symboles : il en exige K distincts
   (`src/decoder.rs` de la crate, l. 311 à 338).

### 5. Combien de symboles faut-il vraiment

Soit **u** le nombre de symboles qui ne sont pas entièrement faits de bourrage : ⌈longueur / 256⌉, plus
les K - 1 024 symboles de preuve s'il y a plusieurs morceaux. CALCUL de rang sur les matrices de la
RFC 6330, avec des symboles de réparation seulement :

| u | Exemple | Résultat |
|---:|---|---|
| 1 | 55 octets | 1 réparation suffit ; il en faut une autre dans 25 cas sur 6 000 (0,42 %) |
| 40 | 10 Kio | échec à 40 symboles exactement : moins de 1 % des cas |
| 400 | 100 Kio | 1 cas sur 500 au hasard, 0 sur 500 dans l'ordre réel d'émission |

Ces valeurs sont celles recalculées par la relecture ; elles remplacent celles de la première version.
Les tables viennent de la crate elle-même : ce n'est pas encore une preuve indépendante.

## Décision proposée : le récepteur remplit lui-même le bourrage

### 1. Deux voies, et une garantie simple

Pour un morceau dont une partie du bourrage est connue :

- **Voie courte, tant que le récepteur a moins de K symboles.** Dès u symboles utiles, il ajoute les
  zéros connus et tente le décodage. L'ancien récepteur, à ce stade, ne fait qu'attendre.
- **Voie ancienne, à partir de K symboles.** Les règles actuelles s'appliquent telles quelles, comme si
  la voie courte n'avait jamais existé : mêmes symboles, mêmes essais, même quarantaine, même purge.

**Garantie, qui découle de cette construction :** à suite de symboles égale, un récepteur nouveau ne
finit jamais après un ancien, **avec ou sans symbole corrompu**, à la durée près d'un travail de
décodage en cours. Un fichier faux ne peut pas être publié : Merkle et SHA-256 restent obligatoires.

**Pourquoi ce repli est nécessaire.** Sans lui, la promesse n'est vraie qu'en l'absence de corruption.
Contre-exemple de la relecture (CALCUL) : fichier de 256 000 octets (u = 1 000), un seul symbole
corrompu, le 683e reçu ; l'ancien finit au 1 088e symbole, le nouveau au 1 124e. Pire cas trouvé :
1 146 contre 1 088, soit 58 symboles ou 2,2 s au débit mesuré.

CALCUL avec le repli, même modèle, un symbole corrompu à chacun des 1 024 rangs possibles :

| u | Pire cas, ancien | Pire cas, sans repli | Pire cas, avec repli | Nouveau plus tardif |
|---:|---:|---:|---:|---:|
| 1 | 1 152 | 5 | 5 | jamais |
| 40 | 1 152 | 44 | 44 | jamais |
| 400 | 1 152 | 450 | 450 | jamais |
| 1 000 | 1 152 | 1 124 | 1 152 | jamais |

**Ce que coûte le repli** : près de 256 Kio, une réception avec corruption peut finir un peu plus tard
qu'elle ne le ferait sans lui (28 symboles au pire à u = 1 000), sans dépasser l'ancien. En calcul :
au plus 15 lancements de la voie courte par morceau, de 12 essais chacun, soit environ 0,5 s de
processeur au total à 2,75 ms par essai (temps mesuré sur téléphone, `research/reports/M3_ffi_arm.md`
l. 138). Abandonner la voie courte dès le premier échec serait plus simple encore, mais un seul symbole
corrompu ramènerait alors un texte de 55 octets à 38 s.

### 2. Ce qui est normatif

Deux règles sont à porter dans la spécification à venir (`IND-I5-01`). Le kit d'origine
(`docs/spec/DOSSIER.md`), qui prime pour les formats filaires, n'est pas retouché.

- **Émetteur (règle existante, rendue explicite).** Il DOIT remplir de zéros le record entre la fin des
  données et l'octet 262 144, et compléter de zéros le dernier symbole. C'est la définition du record du
  DOSSIER § 6 (l. 141). Les récepteurs publiés la vérifient déjà (`merkle.rs` l. 121 à 127) : un émetteur
  qui l'enfreint n'est lu par aucun d'eux.
- **Récepteur (droit nouveau).** Une fois le manifeste validé, il PEUT tenir ces zéros pour reçus. Il
  DOIT toujours vérifier la preuve Merkle et le SHA-256 avant de publier.

Deux phrases du DOSSIER sont ainsi précisées, sans changement de format :

- § 6, l. 141, « Le RX vérifie preuve, longueur et zéros avant commit » : par la voie courte, seuls les
  zéros réellement reçus sont contrôlés ;
- § 8, l. 161, « Planifier decodeur lorsque >=K symboles complets » : règle interne au récepteur, non
  normative au sens de l'ADR 0014 § 3.2.

**Émetteur non conforme.** Dès qu'un symbole reçu dans la zone de bourrage n'est pas nul, la voie courte
est fermée pour ce morceau et le cas est compté ; la voie ancienne refuse alors, comme
aujourd'hui. Un récepteur qui n'a vu que des réparations refuse aussi. Seule différence : celui qui reçoit
les symboles source utiles avant tout symbole de bourrage livre le fichier, dont les octets sont exacts.

### 3. Règles de réalisation

1. **Zone connue** : symboles ⌈longueur / 256⌉ à 1 023 du dernier morceau (les autres sont pleins). Un
   symbole à moitié rempli et les symboles de preuve sont inconnus.
2. **Magasin inchangé.** Tout symbole reçu est stocké et compté comme aujourd'hui, zone connue comprise.
   La voie ancienne en a besoin, et les sept emplois du compte d'enregistrements (`session.rs` l. 708,
   733, 787, 1285 à 1289, 1799, 1992) restent justes sans être touchés.
3. **Compte des utiles, à part.** Un second compte ne retient que les symboles utilisables hors de la zone
   connue. Lui seul ouvre la voie courte.
4. **Symboles donnés au décodeur.** Voie courte : les utiles, plus les zéros fabriqués. Le plafond du
   décodeur DOIT compter les deux : il vaut aujourd'hui le nombre de symboles passés (`decode.rs` l. 123),
   et un plafond trop bas ferait refuser le second symbole utile, sans fin.
5. **Recherche du symbole corrompu** : la voie courte n'écarte que des symboles reçus, jamais les zéros
   fabriqués, sinon ses 12 essais (`crates/rx/src/limits.rs` l. 80) s'épuiseraient sur eux.
6. **Nouvel essai.** Si le rang manque : au symbole utile suivant. Si la vérification échoue : après
   max(4, u / 16) symboles, puis en doublant cette attente à partir du huitième échec. Ces échecs ont
   leurs propres compteurs et ne déclenchent ni quarantaine ni purge.
7. **Magasin écrit par une ancienne version.** Le compte des utiles se refait aux deux relectures
   (`session.rs` l. 1143 à 1156 et l. 1195 à 1207). À l'ouverture, si le dernier morceau n'est pas vérifié,
   il est relu et la voie courte tentée. Dans l'autre sens, une ancienne version rouvre une session
   nouvelle sans différence, puisque le contenu est le même.
8. **Profil P0.** Ses symboles complets passent par le même chemin et profitent de la voie courte. Ses
   fragments restent écrits et relus comme aujourd'hui (l. 1373 à 1381) et ne comptent pas comme utiles.
9. **Fichier vide.** u = 0 : la voie courte part à la création de la session, donc à l'accord (rien n'est
   écrit avant), et vérifie le morceau sans aucun symbole. Aujourd'hui rien ne lance de décodage sans
   arrivée de symbole ; il faut l'ajouter.
10. **Progression.** `symbols_needed` devient la somme des besoins (u pour le dernier morceau, K pour les
    autres) ; `symbols_useful` compte les utiles, bornés au besoin. Pour un fichier vide, `symbols_needed`
    vaut 1, car 0 signifie « sans session active » (`crates/rx/src/progress.rs` l. 270 à 272) et un hôte
    pourrait diviser par zéro. Si la voie courte échoue, la valeur ne change pas : la barre attend près de
    la fin.

### 4. La durée annoncée par les émetteurs ne change pas

Un émetteur ignore qui le regarde, et un récepteur ancien aura toujours besoin de 1 024 symboles. Les
durées affichées à l'envoi restent donc calculées comme aujourd'hui. En réception, les trois applications
lisent les nombres du cœur et ne gardent leur propre formule qu'en secours : elle peut rester.

Copies de la formule C·K, **pour un lot ultérieur, non lancé ici** :

| Application | Formule | Emploi à l'envoi | Emploi de secours en réception |
|---|---|---|---|
| Windows | `apps/desktop/src/progress.rs` l. 40 à 55 | l. 164 à 167 ; `gui.rs` l. 777, 919 et 1140 | l. 68 et l. 126 |
| Android | `core/VqFormat.kt` l. 27 à 36 | `tx/AutoStart.kt` l. 113 | `ui/ReceiveMeter.kt` l. 106, 107 et 127 à 130 |
| iPhone | `Logic/SendLogic.swift` l. 67 à 75 | même fichier, l. 78 à 84 | aucun trouvé |
| Web | autre calcul : `min_seconds` divise la taille du fichier par le débit (`crates/web-tx/src/moteur.rs` l. 410) | `vorqalux-sender.js` l. 1222 | sans objet |

La valeur Web est déjà trop basse pour un petit fichier, puisqu'elle ignore les 1 024 symboles. Défaut
existant, à traiter dans ce lot ultérieur.

## Gain attendu

ESTIMATION, rien n'est construit : comptage de symboles au débit de l'essai du 2026-12-22, émetteur
inchangé. Les durées partent de l'accord et supposent qu'**aucun** symbole n'était déjà en réserve.

| Contenu | Symboles, ancien | Symboles, nouveau | Durée, ancien | Durée, nouveau |
|---|---:|---:|---:|---|
| jusqu'à 512 octets | 1 024 | 1 ou 2 | 38 s | dès que le manifeste et 1 ou 2 symboles utiles sont reçus |
| 10 Kio | 1 024 | 40 | 38 s | 1,5 s |
| 50 Kio | 1 024 | 200 | 38 s | 7,5 s |
| 100 Kio | 1 024 | 400 | 38 s | 15 s |
| 200 Kio | 1 024 | 800 | 38 s | 30 s |
| 256 Kio | 1 024 | 1 024 | 38 s | 38 s |
| 300 Kio (2 morceaux) | 2 050 | 1 202 | 78 s | **77 s** |

- **Textes et liens.** Le bloc qui apporte le manifeste apporte aussi 2 symboles : le plus souvent, tout
  est déjà là quand l'utilisateur accepte, et la fin suit l'accord. Restent la recherche du signal et
  l'accord lui-même, 13,6 s dans l'essai, que cette proposition ne raccourcit pas.
- **Réserve.** Dans l'essai, 75 symboles étaient arrivés avant l'accord : de quoi finir aussitôt un
  contenu d'environ 18 Kio.
- **Au-delà de 256 Kio.** Le dernier morceau finit tôt, mais le premier garde ses 1 025 symboles et n'en
  reçoit qu'un sur deux.
- **Session à un type** (Web « webcam ») : un récepteur qui manque les premiers symboles attend la fin des
  symboles source, de 6 à 26 s selon la taille de la zone (CALCUL, 8 à 2 symboles par état).

## Autres options examinées

« N lit A » : un récepteur nouveau lit un émetteur ancien. « A lit N » : l'inverse.

| Option | N lit A | A lit N | Gain | Risque | Ampleur |
|---|---|---|---|---|---|
| **A. Bourrage connu (retenue)** | oui, avec le gain | oui, émission identique | fort sous 100 Kio, nul dès 256 Kio | moyen, borné par la voie ancienne | `vq-rx` ; applications et bibliothèque C de réception |
| **B1. Répéter les symboles source utiles** | oui | oui, plus lent | aucun : une réparation neuve sert autant | faible | sans objet |
| **B2. Sessions à un type : commencer par des réparations** | oui | oui | supprime l'attente de 6 à 26 s | faible | `vq-sched`, module Web, empreintes d'émission |
| **B3. Servir moins le dernier morceau** | oui | oui, plus lent | 300 Kio seulement | fort pour les anciens | tous les émetteurs |
| **C. Vrais petits blocs** | oui | **non** | rien de plus que A sous 256 Kio ; 45 s au lieu de 77 à 300 Kio | fort : applications incompatibles entre elles | toutes les crates de transport, ABI C, module Web, toutes les applications |
| **D. Petits contenus dans le seul type c6:0** | oui | oui, plus rapide face à une webcam | ancien récepteur : 7 à 12 s au lieu de 38 s | ralentit les anciens téléphones | réglage d'émission |

| Option | Pour le prouver | Devient normatif |
|---|---|---|
| **A** | critères ci-dessous | bourrage nul exigé de l'émetteur, supposé par le récepteur (décision § 2) |
| **B2, B3, D** | mesures avant et après, essais avec les versions publiées | rien |
| **C** | nouvelle spécification, vecteurs, essais de refus des versions publiées | formule du record et de K, identifiant neuf (ADR 0014, G3) |

Précisions :

- **B3.** Aucun ordre d'émission n'est robuste aux pertes. CALCUL de la relecture pour 300 Kio, dernier
  morceau servi en moins puis rattrapé : sans perte, l'ancien n'y perd rien (2 051 symboles au lieu de
  2 050) ; dès 10 % de pertes il passe de 2 290 à 2 817, et le gain du nouveau disparaît presque pour une
  arrivée en cours d'émission.
- **C, comportement d'un ancien récepteur.** Manifeste V1 aux champs changés : refus `Invalid`
  (`manifest.rs` l. 135 à 146 ; `receiver.rs` l. 497 à 503), aucun fichier proposé. Manifeste V2 : refus
  `TagMismatch` (`receiver.rs` l. 486 à 489). Nouvel octet de bandeau : émission ignorée (ADR 0014 § 2.1).
  Nouveau type de bloc : seul ce bloc est refusé (`crates/rx/src/ff1.rs` l. 335 à 337), mais il faut
  toujours montrer les blocs anciens, donc aucun gain.
- **C, à interdire** : garder le manifeste V1 et réduire K en silence. L'ancien accepterait le fichier,
  puis ne finirait jamais (DÉDUIT du code).
- **C, transitions.** Montrer les deux formes en alternance double à peu près la durée des anciens ; basculer à une
  date les exclut. L'engagement de lecture de FF1-H court douze mois après la sortie du profil public,
  dont la date n'est pas fixée (ADR 0014, précision du 2026-12-20).
- **D.** Sept secondes correspondent à 3 blocs par état et 96 % lus, comme à l'étape 5 de la séance du
  2026-12-13 ; douze, à la zone et au taux de lecture de l'essai du 2026-12-22. Un ancien téléphone
  attendrait au moins 6,4 à 10,2 s, au lieu d'une fraction de seconde. D demande B2.

La proposition ne touche ni au manifeste ni au record : elle ne gêne pas les ADR 0020 et 0021, mis de
côté, et n'en dépend pas.

## Lots, dans l'ordre

1. **Lot 1, cœur de réception** : règles 1 à 9, avec leurs essais et l'oracle indépendant (critère 6), qui
   conditionne la fin du lot.
2. **Lot 2, progression en réception** : règle 10. Textes à corriger : `crates/rx/src/progress.rs` l. 270 à
   278, `crates/capi/include/vorqalux.h` l. 239, les deux `NativeCore.kt` (l. 216 et 596),
   `docs/sdk/fr/web.md` l. 169 et `docs/sdk/en/web.md` l. 159. Essais à adapter :
   `crates/rx/tests/progress_symbols.rs` et `crates/ffi/tests/progress_symbols_e2e.rs`. Entrée nouvelle
   dans `CHANGELOG.md`, sans réécrire celle de la version 0.4.0. Les signatures de l'ABI C ne changent pas.
3. **Lot 3, preuve physique**, selon le seuil ci-dessous.
4. **Lot 4, publication** : Windows, puis Android et iPhone à leur prochaine version. Le récepteur Web,
   prototype non publié (`crates/web-rx`, `web/receiver`), suit à sa prochaine construction.

Non lancés : B2, D, la durée annoncée à l'envoi, et l'inscription de petits blocs dans les exigences du
futur manifeste (ADR 0016).

## Critères d'acceptation

### Lots 1 et 2

1. Tailles 0, 1, 55, 255, 256, 257, 10 Kio, 100 Kio, 262 143, 262 144, 262 145 et 300 Kio ; réparations
   seules, sources seules, mélange : fichier identique, au plus u + 2 symboles utiles dans les tirages à
   graine fixe. Essais en `--release` : en profil `test`, un décodage à K = 1 026 prend environ 3 s
   (`crates/fountain/tests/statistics.rs`).
2. **Jamais plus tard que l'ancien** : mêmes suites de symboles données aux deux règles, sans corruption
   puis avec 0,05 %, 0,2 % et 1 % de symboles corrompus, dont le contre-exemple de la décision § 1. Le
   nouveau finit au même symbole ou avant, dans tous les cas.
3. À partir de K symboles, mêmes essais, mêmes quarantaines et mêmes purges que l'ancien.
4. Vecteur négatif : bourrage non nul. Symbole fautif vu : voie courte fermée, puis refus comme l'ancien.
5. Première réparation inutile à u = 1 (cas de 0,4 %) : fin au symbole suivant. Fichier vide : fin à
   l'accord, sans symbole. Session commencée par une version et finie par l'autre, dans les deux sens.
6. **Condition du lot 1** : oracle Python dont les tables viennent du texte de la RFC 6330 et non de la
   crate ; ses symboles de réparation, pour 55 octets et 10 Kio, sont égaux à ceux du Rust.
7. Empreintes d'émission inchangées (`tools/empreintes_reference.py`). En réception, seuls changent les
   champs de progression et l'instant du décodage, écarts documentés.
8. Durées affichées à l'envoi inchangées dans les trois applications.

### Lot 3, preuve physique

Même montage que l'essai du 2026-12-22 : le même téléphone, **non mis à jour**, même programme d'émission,
webcam du même portable, plein écran. Durée retenue : `time.complete_ms` - `time.attach_ms`. Contenu
**neuf** à chaque prise, pour qu'aucune session ne soit reprise.

| Contenu | Prises | Seuil de réussite | Référence |
|---|---:|---|---|
| texte de 55 octets | 5 | 2 s au plus à **chaque** prise, médiane d'1 s au plus | 35,7 s mesurées |
| 10 Kio | 3 | 3 s au plus à chaque prise | 38 s estimées |
| 100 Kio | 3 | 20 s au plus à chaque prise | 38 s estimées |
| témoin : texte de 55 octets, Windows 0.3.1 publié | 2 | 25 s au moins | 35,7 s mesurées |

- Une prise compte si le fichier est livré avec un SHA-256 conforme et si le canal vaut celui de l'essai :
  au moins 70 % des blocs c6:0 montrés sont décodés et `new_symbols_per_s` atteint 20 pour les deux
  grandes tailles. Une prise écartée est refaite et notée.
- Un seul dépassement sur le texte fait échouer la preuve : on cherche la cause avant toute publication.
- Le témoin montre que le montage n'a pas changé. S'il passe sous 25 s, les seuils sont à revoir.
- Le temps entre la première image et l'accord est noté, sans seuil.

## Question au propriétaire, avant de coder

- **Q1. Garder le format actuel ?** Votre accord portait sur un nouveau format. L'étude montre qu'on
  obtient l'effet voulu pour les textes, les liens et les petits fichiers en ne modifiant que les
  applications qui **reçoivent**. Seuls ceux qui les mettent à jour en profitent, et rien ne change à partir
  de 256 Kio.
  Options : (a) réception seule, format inchangé ; (b) nouveau format, que les applications déjà
  installées ne liront pas. Recommandation : **(a)**.

## À revoir après mesure

Aucune réponse n'est attendue maintenant.

- **Q2. Envoyer les petits contenus sous une forme que les webcams lisent mieux ?** Cela aiderait aussi les
  ordinateurs non mis à jour (7 à 12 s au lieu de 38 s, estimation) mais ferait attendre les anciens
  téléphones 6 à 10 s. À reprendre quand on saura combien d'anciennes versions restent en service.
- **Q3. Accélérer les fichiers de plus de 256 Kio ?** Cela demande un nouveau format ou l'affichage de Q2.
  Proposition : attendre le futur format public, sauf si l'usage visé devient la photo partagée.

## Conséquences

**Ne change pas** : ce qui est affiché à l'écran, le manifeste, le record, les identifiants, le SHA-256
final (contrôle d'intégrité), le magasin sur disque, les signatures de l'ABI C, les durées annoncées à
l'envoi, et tout le comportement du récepteur à partir de K symboles.

**Points faibles connus** :

- Le gain décroît avec la taille et s'annule à 256 Kio.
- Un seul essai physique sert de référence ; les durées en sont déduites.
- Face à un manifeste mensonger, la voie courte ajoute au plus 180 décodages par morceau ; la réception
  tourne ensuite sans finir ni message, comme aujourd'hui.

**Suppositions à lever au lot 1** : le décodeur Rust se comporte comme le calcul de rang ; un décodage dont
presque tous les symboles sont connus coûte le temps déjà mesuré ; la session vide se vérifie sans segment
sur disque ; le modèle de corruption (un essai échoue dès qu'il contient un symbole corrompu) est réaliste.
La garantie de la décision § 1 ne dépend pas de ce modèle, seulement de la construction en deux voies.
