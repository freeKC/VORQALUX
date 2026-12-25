# ADR 0022 : petits contenus reçus plus vite, bourrage connu du récepteur, sans changer le format émis

Date : 2026-12-22 ; révisé le même jour après relecture adverse ; accepté le 2026-12-23.

Statut : **accepté**, par décision du propriétaire du 2026-12-23 sur la question Q1 : le format ne change
pas, seuls les récepteurs s'améliorent (réponse « 1 ok », rapportée par le pilote). Les lots 1 et 2 sont
fusionnés dans `main` (`bf44e13`) ; publiés dans les applications Windows 0.3.2, Android 0.3.5 et iPhone 0.3.3. Le lot 3 (preuve physique) est **incomplet** : la séance du
2026-12-23 tient les seuils de durée pour le texte et 10 Kio, mais une erreur de montage la rend non concluante pour
100 Kio ; le soir, une prise de 100 Kio au bon montage tient le seuil et la condition de canal, sur les trois demandées
(section « Lot 3, preuve physique du 2026-12-23 »). La publication (lot 4) est **décidée par le propriétaire** le
2026-12-23 ; elle est faite le même jour pour Windows 0.3.2 et pour Android 0.3.5 (Google Play), et le 2026-12-24 pour l'iPhone 0.3.3 (App Store). Q2 et Q3 restent à revoir.

La relecture adverse de ce texte concluait « suivre la recommandation, avec réserves » (aucun constat
bloquant) ; ses constats sont traités ici. Répond à la décision du propriétaire du 2026-12-22 : « ok pour un format dont le nombre de
morceau varie en fonction de la taille du fichier, attention, il faut que le format permette d'etre
retro compatible. »

Portée, à la rédaction : un texte. **Aucun code, aucun format en service, aucun registre, aucun identifiant n'est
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
- **La question Q1 est tranchée** : garder le format actuel et n'améliorer que les applications qui
  reçoivent. Le propriétaire a dit oui le 2026-12-23.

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

## Décision : le récepteur remplit lui-même le bourrage

### 1. Deux voies, et une garantie simple

Pour un morceau dont une partie du bourrage est connue :

- **Voie courte, tant que le récepteur a moins de K symboles.** Dès u symboles utiles, il ajoute les
  zéros connus et tente le décodage. L'ancien récepteur, à ce stade, ne fait qu'attendre.
- **Voie ancienne, à partir de K symboles.** Les règles actuelles s'appliquent telles quelles, comme si
  la voie courte n'avait jamais existé : mêmes symboles, mêmes essais, même quarantaine, même purge.

**Garantie, qui découle de cette construction :** à suite de symboles égale, un récepteur nouveau ne
finit jamais après un ancien, **avec ou sans symbole corrompu**, à la durée près d'un travail de
décodage en cours. Un fichier faux ne peut pas être publié : Merkle et SHA-256 restent obligatoires.

*Précision du 2026-12-22, après relecture du lot 1 : cette garantie vaut symbole à symbole en décodage
synchrone. Avec des fils de décodage et plusieurs symboles faux, une réception peut finir plus tard ou
plus tôt que chez l'ancien (« Précisions du lot 1 »).*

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
Après la séance du 2026-12-23, l'estimation de 15 s pour 100 Kio **n'est pas confirmée** (22,8 à 44,9 s, canal
plus lent) ; les nombres de symboles sont confirmés pour 10 Kio (40) et 100 Kio (401 à 404), et compatibles pour le texte
(2 à 10 déjà arrivés, 1 nécessaire).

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

## Question au propriétaire (tranchée le 2026-12-23)

- **Q1. Garder le format actuel ?** Votre accord portait sur un nouveau format. L'étude montre qu'on
  obtient l'effet voulu pour les textes, les liens et les petits fichiers en ne modifiant que les
  applications qui **reçoivent**. Seuls ceux qui les mettent à jour en profitent, et rien ne change à partir
  de 256 Kio.
  Options : (a) réception seule, format inchangé ; (b) nouveau format, que les applications déjà
  installées ne liront pas. Recommandation : **(a)**.
  **Réponse du propriétaire, 2026-12-23 : (a)**, format inchangé.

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

## Précisions du lot 1 (2026-12-22, branche `lot/petits-contenus`, fusionnée le 2026-12-23)

Au moment de ce lot, l'ADR était encore « proposé » et la question Q1 posée ; il est accepté depuis le
2026-12-23. Ce lot réalise les règles 1 à 9 sur une branche, pour qu'elles puissent être relues. Le texte qui précède
n'est pas modifié ; ses numéros de ligne valent pour le commit `c2cd515`.

**Où cela vit.** `crates/rx/src/short.rs` porte tout l'état de la voie courte, en mémoire seulement ;
`session.rs` la lance après les blocs prêts des règles ordinaires ; `decode.rs` reçoit la zone connue
avec le travail (zone vide : mêmes calculs qu'avant). Une tentative qui échoue ne modifie ni l'état du
morceau, ni ses attentes, ni les compteurs existants, ni les caches, ni le magasin.

| Point | Précision ou écart | Preuve |
|---|---|---|
| Garantie, § 1 | **vaut symbole à symbole en décodage synchrone** : jamais plus tard, un symbole faux à chacun des 1 024 rangs, u = 1, 40, 400, 1 000 et 1 020, et 1 860 suites tirées au sort par la relecture contre le code de `main`. Avec des fils, « à la durée près d'un travail en cours » est inexact : voir plus bas | `tests_petits.rs`, `balayage_complet_des_rangs` (lancé à la main) |
| Pires cas, § 1 | nouveau : 5, 44, 450 et 1 153 symboles ; ancien : 1 153, et non 1 152 (un symbole de plus dans un cas de rang) | même essai |
| Contre-exemple, § 1 | confirmé en Rust : 1 088 pour les deux récepteurs avec le repli | `contre_exemple_de_la_relecture` |
| Règle 6, bourrage non nul | **limite** : un seul symbole faux tombé dans la zone de bourrage ferme la voie courte, qu'il vienne d'un émetteur fautif ou d'une corruption passée au travers du contrôle ; le fichier finit alors comme avant. Les calculs du § 1 ne le montraient pas : ils ne reçoivent que des réparations | cas « 100 Kio, 0,2 % » : 1 408 pour les deux |
| Purge | après une purge ordinaire, le morceau repart de zéro et la voie courte aussi : sa borne s'entend par cycle de purge | `la_purge_rearme_la_voie_courte` |
| Borne des essais face à une émission hostile, § 1 et « Points faibles » | **au plus 180 essais par bloc et par cycle de purge, par construction**, quel qu'en soit le déclencheur, en plus des 192 (16 tours de 12) des règles ordinaires. Au plafond, la voie se ferme jusqu'à la purge | `petits_contenus_hostiles.rs`, `plafond_tenu_pour_un_bloc_evince` |
| Règle 6, compteurs | tenus à part (`Receiver::short_path_counters`), absents de l'instantané et des interfaces C et JNI. Une réussite compte dans les compteurs ordinaires comme un décodage réussi du premier coup | `nouveau_jamais_plus_tard_et_sans_trace` |
| Écriture en échec | une panne du stockage pendant la voie courte abandonne la tentative sans suspendre la session ; les règles ordinaires la rencontrent à K symboles, comme avant | `panne_du_stockage_pendant_la_voie_courte` |
| Relecture du magasin | si le bloc n'est plus en mémoire, il est relu sans passer par les caches ; seul effet : le tampon d'écriture du segment est vidé plus tôt | `bloc_evince_relu_du_magasin` |
| Critère 1, `--release` | inutile : le profil d'essai du dépôt compile `raptorq` sans ses contrôles de débogage | `Cargo.toml` |
| Critère 6 | tables extraites du texte de la RFC 6330 (SHA-256 du texte contrôlé) ; l'oracle donne aussi le symbole exact où le récepteur doit finir | `crates/rx/tests/petits_contenus/` |
| Essais existants | cinq essais supposaient qu'un petit fichier attend 1 024 symboles : ils emploient maintenant un chunk plein (pause de `vq-ffi`, vidéo d'essai du récepteur Web, `apps/cli/tests/t05_optical.rs`, `crates/web-tx/tests/reception.rs`) ; `crates/wasm-smoke` reconstruit un chunk plein sur plusieurs états, puis le petit fichier d'avant en second cas. Un essai de plus tient le gain hors de `vq-rx` | `un_petit_fichier_finit_bien_avant_un_tour` |
| Règle 10 | hors du lot 1 ; réalisée au lot 2, section suivante | |

**Avec des fils de décodage** (MESURE de la relecture, 2026-12-22, un fil, 950 symboles utiles, deux
symboles faux, 1 000 symboles par seconde, dix graines, deux passages). Le premier essai ordinaire
attend la fin du travail court en cours, soit 12 à 33 symboles. Ce retard change ensuite l'instant et le
contenu des essais suivants : une réception qui compte plusieurs symboles faux peut finir plus tard ou
plus tôt que chez l'ancien récepteur. Pire cas vu : 267 symboles plus tard, soit 0,27 s. En moyenne, 71
symboles plus tôt au premier passage et 13 plus tard au second : pas de perte nette dans ces essais.

**Ce qui borne le travail face à une émission hostile.** Avant le plafond, la borne de 180 essais ne
valait que pour des symboles neufs. Une version précédente de cette section annonçait « 3 essais par
symbole reçu » : c'était faux, le pire cas est de 12. MESURES du 2026-12-22, en
nombre d'essais sauf unité écrite, texte de 55 octets sauf la dernière ligne :

| Suite reçue | Ancien récepteur | Sans plafond | Avec plafond |
|---|---:|---:|---:|
| 2 000 doublons de deux versions d'un symbole, 16 symboles stockés, racine fausse (relecture) | 0 essai | 24 000 essais, 62 à 83 s | 0,39 s (seconde passe) |
| même dispute, 403 symboles | 0 | 4 837 | 180 |
| dispute sans rang suffisant, 603 symboles | 0 | 608 | 180 |
| 1 000 réparations qui ne disent rien du symbole utile | 0 | 1 000 | 180 |
| symboles neufs, racine fausse, trois purges | 543 | 543 et 507 | 543 et 507 |
| réception honnête de 31 chunks sous dispute de votes, sans fil de décodage (relecture) | 189 ms | 12,1 s | 0,65 s (seconde passe) |

Les deux durées « seconde passe » viennent de la seconde passe de la relecture, sur le même poste de
développement ; rien n'a été mesuré sur un appareil.

- Le plafond compte aussi un travail interrompu par une panique (compté entier) et un lancement abandonné
  après relecture du magasin (compté un essai).
- Une émission hostile peut épuiser le plafond : le fichier finit alors comme avant. Aucun fichier faux
  n'en sort, la preuve Merkle reste exigée.
- **Aucune limite n'est écrite sur le nombre de cycles par unité de temps.** Un cycle demande au moins K
  symboles neufs stockés : seul le débit reçu le limite.
- Le compte est en mémoire : une réouverture de la session repart de zéro. Une émission ne peut pas la
  provoquer tant que la session active n'est ni complète ni suspendue (DÉDUIT).
- Un seul travail de la voie courte à la fois, lancé après ceux des règles ordinaires.

**Suppositions levées** : le décodeur Rust se comporte comme le calcul de rang (36 suites, dont 14 où
u réparations ne suffisent pas) ; un décodage où presque tout est connu coûte autant qu'un décodage
ordinaire (2,6 à 3,0 ms et 4,3 Mio de pic sur le poste de développement, contre 2,8 ms et 4,3 Mio) ; la
session vide se vérifie sans segment sur disque.

**NOT RUN** au lot 1 : téléphone, webcam.

## Précisions du lot 2 (2026-12-23, même branche, fusionnée le même jour)

L'ADR, encore « proposé » au moment de ce lot, est accepté depuis le même jour. Ce lot réalise la règle 10 : seul le calcul de la progression change, ni le
décodage, ni le magasin, ni l'émission.

| Point | Précision ou écart | Preuve |
|---|---|---|
| Besoin annoncé | K par morceau, u pour le dernier (preuve comprise), 1 pour un fichier vide ; fixé par le manifeste | `small_files_need_only_their_own_symbols` |
| Utiles | symboles complets stockés hors bourrage connu, bornés au besoin. **Écart avec la règle 3** : les deux versions d'un symbole en conflit comptent, comme avant, pour que la valeur ne recule pas quand un conflit apparaît | `both_versions_of_a_conflict_count` |
| Voie courte fermée ou épuisée | les deux valeurs ne changent pas. Les utiles atteignent le besoin et y restent pendant que les K symboles sont réunis : jusqu'à la fin du fichier si l'émission est bonne, sans fin si elle est incohérente. L'égalité ne veut donc pas dire « reçu » | `closed_short_path_keeps_the_announced_need`, `exhausted_short_path_drops_only_when_the_block_is_purged` |
| Recul | seulement quand des symboles sont abandonnés : purge ordinaire, ou morceau altéré sur le disque. Les quatre applications gardent le plus grand pourcentage déjà montré, au plus 99 % avant la fin | mêmes essais |
| Applications | Android et iPhone surveillent le signal jusqu'aux octets prouvés, et non plus jusqu'aux symboles réunis ; Windows n'annonce plus de temps restant quand tout est réuni ; le récepteur Web garde son pourcentage | essais de chaque application, iPhone NOT RUN |
| Critère 8 | durées annoncées à l'envoi inchangées : elles viennent de leur propre formule, non touchée | `small_file_with_all_symbols_but_no_proof` pour Windows |
| Interface C et JNI | changement de valeur sans changement de signature ; annoncé par l'ABI C 3.2 et l'interface JNI 2.7 ; mineure plutôt que majeure : confirmé par le propriétaire le 2026-12-23 | ADR 0018, précision du 2026-12-23 |
| Par quel chemin un fichier a fini | le bilan de l'application Windows le montre déjà sans champ nouveau : pour un contenu d'un seul morceau, avec `sessions_resumed` et `segment_records_recovered` à 0, `symbols_unique` + `symbol_conflicts` sous K = 1 024 prouve la voie courte, puisque les règles ordinaires demandent K symboles stockés par morceau. Au-delà, après une reprise ou à plusieurs morceaux, on ne conclut pas. Le nombre d'essais n'y est pas : IND-I1-39 reste ouverte | `small_file_progress_counts_only_what_the_file_needs` |

**NOT RUN** au lot 2 : iPhone (XCTest). Téléphone vers webcam : essayé au lot 3, ci-dessous. La suite Linux (gcc 15.2) est
passée sur `41729a3` (lot 1), puis sur `681052d` (lots 1 et 2) : relevés du pilote.

## Lot 3, preuve physique du 2026-12-23

**Première séance ; le lot reste ouvert.** Une seule séance, un téléphone tenu à la main (émetteur non modifié), une webcam. Tableaux complets, montage et
limites : [rapport de séance](../../research/reports/SEANCE_petits_contenus_2026-12-23.md). Seize prises, seize fichiers
identiques (SHA-256), aucune session reprise.

| Contenu | Récepteur | Prises | Durée après l'accord | Symboles stockés |
|---|---|---:|---|---:|
| texte de 55 octets | ancien (témoin) | 2 | 46,500 ; 52,859 s | 1 026 ; 1 024 |
| texte de 55 octets | nouveau | 5 | 0,051 ; 0,020 ; 0,036 ; 0,025 ; 0,035 s | 2 à 10 |
| 10 Kio | nouveau | 3 | 1,969 ; 2,448 ; 1,437 s | 40 |
| 10 Kio | ancien (témoin ajouté) | 1 | 61,701 s | 1 028 |
| 100 Kio | nouveau | 5 | 42,828 ; 22,797 ; 44,857 ; 43,501 ; 42,525 s | 401 à 404 |

| Seuil écrit avant la séance | Durée | Condition de canal (70 % des blocs c6:0 ; 20 symboles par seconde) |
|---|---|---|
| texte : 2 s au plus, médiane d'1 s au plus | **tenu**, 5 sur 5 | remplie par une prise sur cinq, sur très peu de blocs |
| 10 Kio : 3 s au plus | **tenu**, 3 sur 3 | non remplie (47,4 à 69,2 %) |
| 100 Kio : 20 s au plus | **non tenu**, 0 sur 5 ; non concluant | non remplie (29,7 à 56,3 %) |
| témoin texte : 25 s au moins | **tenu**, 2 sur 2 | non remplie (61,5 et 63,5 %) |

- **Ce que la séance montre.** Le nouveau récepteur finit avec le nombre de symboles prévu aux trois tailles, par la
  voie courte pour les treize prises (critère d'IND-I1-39). Pour le texte et 10 Kio, les seuils de durée sont tenus
  malgré un canal dégradé, avec la réserve de la condition de canal. Les liens n'ont pas été essayés ; ils voyagent comme un texte (DÉDUIT).
- **Ce qu'elle ne montre pas.** À 100 Kio, les prises ne sont pas concluantes, le montage n'étant pas celui prévu ; le gain mesuré est en symboles (environ 400 au lieu de 1 024), pas en
  secondes garanties. Le faible rendement du canal par rapport au 22 vient des réglages de la webcam (erreur de
  montage ci-dessous) ; le contenu n'est pas en cause (blocs brouillés avant modulation, analyse du même jour
  citée au rapport de séance). L'écart entre prises du 23 reste sans cause établie.
- **Erreur de montage du pilote.** La sous-commande `receive`, lancée sans options, a laissé la webcam en 1280 × 720,
  pose automatique et gain 64, au lieu des réglages recommandés du parcours simple.
- **Autres écarts avec le montage prévu** : accord automatique ; témoin fait avec l'exécutable d'essai `885416a` et non la
  0.3.1 publiée. Les durées ne se comparent donc pas aux 35,7 s du 2026-12-22.
- **Règle des prises écartées.** À la lettre, les prises hors condition de canal étaient à refaire ; deux prises de
  100 Kio l'ont été, sans atteindre la condition.

**À refaire, lot 3 ouvert.** Les prises sont à refaire avec les réglages recommandés
(`receive --size 1920x1080 --exposure -7 --gain 128`). Le propriétaire les a remises à plus tard le 2026-12-23
(« non pas maintenant »), sans date.

**NOT RUN à la fin de cette séance** : réception d'un petit contenu par le téléphone, iPhone, récepteur Web,
application Windows installée, 300 Kio, reprise d'une session entre versions sur appareil. Le complément
ci-dessous en couvre une partie.

### Complément du 2026-12-23 au soir

Application Windows 0.3.2 **signée et installée**, réglages recommandés relus dans chaque bilan (1920 × 1080, pose -7,
gain 128), téléphone tenu à la main, accord automatique. Détail : fin du
[rapport de séance](../../research/reports/SEANCE_petits_contenus_2026-12-23.md).

| Prise | Durée après l'accord | Symboles stockés | Blocs c6:0 décodés / montrés | `new_symbols_per_s` | Seuil de durée | Condition de canal |
|---|---:|---:|---:|---:|---|---|
| texte de 55 octets | 0,073 s | 5 | 4 / 6 (66,7 %) | sans objet | tenu | non remplie, sur six blocs |
| 100 Kio | 15,077 s | 403 | 169 / 200 (84,5 %) | 22,8 | **tenu** | **remplie** |

- **Ce qui manque au critère écrit avant la séance** : deux prises de 100 Kio sur trois ; les trois prises de 10 Kio et
  quatre des cinq textes sous la condition de canal ; le témoin avec la 0.3.1 publiée. L'émetteur du soir était un
  paquet de débogage plus récent (bibliothèque d'émission inchangée), et non le téléphone « non mis à jour » demandé.
- Une troisième prise, faite par erreur sur un fichier déjà reçu l'après-midi, a **repris** la session enregistrée par
  l'exécutable d'essai `681052d` et l'a finie aussitôt : une reprise entre versions fonctionne, dans ce cas où tous les
  octets étaient déjà prouvés. Ce n'est pas une mesure.
- **Téléphone, une prise chacun** : un texte de 55 octets et un fichier de 10 Kio reçus de l'émetteur Web 0.4.0,
  SHA-256 identiques. Cela prouve que la réception fonctionne sur l'appareil, pas un gain de temps.

**Lot 4, publication : décidée par le propriétaire le 2026-12-23** (réponse « ok » à la demande d'accord pour signer et
publier Windows 0.3.2 et soumettre Android 0.3.5, rapportée par le pilote). Windows 0.3.2 est publiée le même jour ;
Android 0.3.5 l'est aussi (Google Play, constaté le 2026-12-24). Le propriétaire demande d'aligner ensuite l'iPhone et le Web (IND-I2-38, IND-I3-11), sans date.
(Note du 2026-12-25 : l'iPhone 0.3.3, qui porte ces lots, est en ligne sur l'App Store depuis le 2026-12-24 ; aucune
durée n'a été mesurée sur un iPhone.)

**NOT RUN** : iPhone, récepteur Web, 300 Kio, reprise entre versions d'une réception interrompue en cours de route.
