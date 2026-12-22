# ADR 0020 : envoi de plusieurs fichiers en une fois, par une archive ZIP canonique au-dessus du transport

Date : 2026-12-18 ; révisé le même jour après relecture adverse.

Statut : **proposé, à relire**. Rien n'est décidé tant que le propriétaire n'a pas répondu aux
questions de la section « Questions au propriétaire ». Ligne `IND-I2-21` de `docs/backlog.csv`
(demande du propriétaire du 2026-12-16 : « solution à choisir par une étude écrite » ; critère :
« une seule question d'accord qui liste les fichiers et la taille totale »). Étude menée avec les
ADR 0019 (textes et liens) et 0021 (chiffrement optionnel), qui partagent le même mécanisme ; le
conteneur défini ici sert d'enveloppe intérieure à l'ADR 0021.

Révision du 2026-12-18, après relecture adverse : la question d'accord liste désormais les
fichiers, d'après un index servi tôt par l'émetteur et vérifié avant l'accord (« Décision
proposée », § 3) ; la forme canonique devient une grammaire octet par octet (§ 1) ; ajouts sur les
archives marquées par un tiers, les types que Windows interprète, Android 8 et 9 et l'échec en
cours d'extraction ; DEC-17 est révisée en retenant son option (b), et non « dans sa lettre ».

Portée : un texte. **Aucun code, aucun format en service, aucun registre, aucun identifiant n'est
modifié ni attribué.** Les valeurs dites « proposées » ne sont attribuées que par le lot qui les
code, dans le commit de son code (ADR 0014 § 2.3).

## Contexte

Faits vérifiés dans le code et les documents au commit `846b75f` (lecture seule, rien compilé),
sauf mention « supposition ». Les commits suivants de cette branche ne touchent que des textes. La
relecture adverse a vérifié qu'entre le code des versions publiées et `846b75f`, les sources de
réception ne diffèrent que par des commentaires.

### 1. Le protocole ne connaît qu'un fichier

1. Manifeste V1 : un objet, une taille, un SHA-256, une racine Merkle, un nom de 128 octets au
   plus (`crates/wire/src/manifest.rs` l. 1-17, l. 42) ; parseur strict (l. 122-169).
2. Chaque chunk de 256 Kio voyage dans un « record » qui porte sa preuve Merkle : un chunk se
   vérifie seul contre la racine du manifeste (`docs/spec/DOSSIER.md` l. 141). La fonction
   `verify_record` le fait sans aucun état de session : profondeur, index, longueur, bourrage nul,
   preuve jusqu'à la racine (`crates/content/src/merkle.rs` l. 90-110). Aucun fichier n'est
   publié avant la vérification du SHA-256 complet (`DOSSIER.md` l. 17).
3. L'accord de l'utilisateur est demandé au manifeste, avant toute écriture massive
   (`crates/rx/src/receiver.rs` l. 548-553, l. 613-615).
4. Avant l'accord, les symboles d'une étiquette non confirmée vont dans un tampon borné, en
   mémoire, jamais attaché à une session (`receiver.rs` l. 462-470). Ce tampon est une file FIFO
   bornée en octets et en âge ; chaque symbole y coûte 352 octets ; à plein, le plus ancien sort
   (`crates/rx/src/assembly.rs` l. 392, l. 401-489). Bornes : 4 Mio et 30 s par défaut
   (`crates/rx/src/limits.rs` l. 67-68) ; 32 Mio en FF1, l'âge restant de 30 s
   (`crates/rx/src/ff1.rs` l. 29, l. 38-49), soit 95 325 symboles. Au débit FF1 du point 8
   (5 283 symboles par seconde), la borne en octets agit avant la borne d'âge : le tampon garde
   les **18 dernières secondes** d'émission, pas 30 (CALCUL : 95 325 / 5 283 = 18,0 s).
5. La reconstruction d'un chunk est une **fonction pure** d'un travail de décodage (symboles
   copiés, aucun état partagé) : RaptorQ puis preuve Merkle (`crates/rx/src/decode.rs` l. 1-16,
   l. 32).
6. Les applications reçoivent par le profil FF1 ; leurs récepteurs logiques sont ouverts avec
   `ff1_limits(128)` (`crates/vorqalux-rx/src/lib.rs` l. 177-189). Un bloc FF1 d'un chunk
   inférieur au nombre de chunks du manifeste est accepté quel que soit son rang
   (`crates/rx/src/ff1.rs` l. 13).
7. Le carrousel FF1 sert les chunks par **fenêtres** de 64 chunks par défaut (16 Mio), en
   tourniquet dans une fenêtre, les fenêtres se suivant (`crates/sched/src/fast.rs` l. 6-15 et
   l. 89). L'ordonnancement, les carrousels et l'allocation des ESI sont une **politique
   d'émetteur, non normative** (ADR 0014 § 3.2).
8. Ordre de grandeur du débit FF1 (CALCUL d'après `fast.rs` l. 33-36 : code 3, E = 1 140 symboles
   par chunk et par tour, 387 états par tour pour 30 Mio soit 120 chunks, 14,946 états par
   seconde) : environ 353 symboles par état, 5 283 symboles par seconde ; un chunk entier
   (1 140 symboles) passe en 3,2 états, soit 0,22 s.
9. L'ADR 0016 réserve une extension critique « plusieurs fichiers » (`0x0010`) d'un futur
   manifeste V2, où « l'objet du cœur reste une seule suite d'octets » que l'extension découpe en
   entrées (ADR 0016 § 7). Ce manifeste n'est pas émissible par défaut avant la spécification ; un
   prototype est borné à L ≤ 256 octets (ADR 0016 § 4 et § 8). Un récepteur V1 refuse tout
   manifeste V2 (`TagMismatch`, `receiver.rs` l. 484-489).

### 2. Décisions déjà écrites sur ce sujet

- DEC-17 : options (a) « dossier ou sélection multiple = une émission par fichier jusqu'au
  manifeste V2 », (b) « archive produite par le SDK », (c) ne rien décider ; retenue (a), « aucun
  format d'archive inventé » ; choix produit « dossier » réservé au propriétaire
  (`docs/product/INDUSTRIALIZATION_ROADMAP.md` l. 559 ; critère de sortie de I4, l. 318).
- A11 : « ne pas inventer de format d'archive avant la décision sur le manifeste V2 ; en attendant,
  une émission par fichier », décision **propriétaire** (`docs/product/SDK_ARCHITECTURE.md`
  l. 1161 ; l. 671).
- La demande du 2026-12-16 (`IND-I2-21`) rouvre le sujet. **La recommandation de cet ADR révise
  DEC-17 en retenant son option (b)**, écartée jusqu'ici, et révise A11 : l'archive produite par le
  SDK est un ZIP (format existant), mais la marque, la forme canonique et l'index servi tôt forment
  un **profil de ZIP propre au projet**, à geler comme un format. C'est la question Q1.

### 3. Ce que font les applications publiées

Versions publiées, d'après `site/data/targets.json` et `CHANGELOG.md` (« Status on
2026-12-18 ») : Android 0.3.2 sur Google Play ; Windows 0.3.0 (installateur de la version
GitHub `windows-v0.3.0`) ; archive de l'émetteur Web 0.3.0. L'iPhone 0.3.2 est soumis à Apple et
non approuvé : il n'est pas publié, mais son code est celui que la publication figera, il est donc
examiné avec les autres. Le récepteur Web est un prototype non publié. Dans la suite, « récepteurs
publiés » désigne Android 0.3.2 et Windows 0.3.0, et « émetteurs publiés » Android 0.3.2,
Windows 0.3.0 et Web 0.3.0.
Les chemins Android abrégés (`tx/…`, `ui/…`, `engine/…`, `.../receiver/…`) sont relatifs à
`apps/android/app/src/main/java/com/vorqalux/receiver/`.

**Émission : un seul fichier partout.**

- Android : `ACTION_SEND` seul, `ACTION_SEND_MULTIPLE` non déclaré
  (`apps/android/app/src/main/AndroidManifest.xml` l. 60-78) ; sélecteur `OpenDocument` à un
  fichier (`tx/SendActivity.kt` l. 185-187).
- iOS : `allowsMultipleSelection = false`, seul `urls.first` est pris
  (`apps/ios/VORQALUX/Send/SendView.swift` l. 171, l. 186).
- Windows : « Envoyer vers » passe plusieurs fichiers, mais « seul le premier est pris »
  (`apps/desktop/src/main.rs` l. 312-333) ; sélecteur à un fichier (`apps/desktop/src/app.rs`
  l. 705-707).
- Web : `<input type="file">` sans `multiple`, seul `files[0]` est lu
  (`web/sender/vorqalux-sender.js` l. 497, l. 529, l. 539) ; 32 Mio au plus
  (`crates/web-tx/src/moteur.rs` l. 37).

**Réception : un fichier, nommé par `sanitize_name`** (`crates/content/src/name.rs` l. 87-151 :
séparateurs `/`, `\`, `:` retirés, `..` supprimé, noms réservés Windows préfixés de `_`, 128 octets
au plus, l. 8, nom par défaut l. 11), puis :

- Android 10 et plus : copie vérifiée dans Téléchargements, doublon renommé « nom (1).ext » par le
  système (`engine/DownloadsSave.kt` l. 23-61) ; « Ouvrir avec » sur un geste, type déduit de
  l'extension (`ui/SimpleReceiveScreen.kt` l. 480-497). **Android 8 et 9** (l'application est
  publiée pour Android 8.0 et plus, `site/data/targets.json`) : pas de copie automatique, bouton
  « Enregistrer » et sélecteur de documents (`ui/ReceivedSave.kt` l. 13-18, l. 45). La session
  privée est supprimée après une copie vérifiée (l. 19-22).
- iOS : documents de l'application, doublon « nom (n).ext »
  (`apps/ios/VORQALUX/Logic/ReceiveLogic.swift` l. 415-424).
- Windows : `Téléchargements\VORQALUX` (`apps/desktop/src/recv.rs` l. 235) ; **doublon nommé
  `photo.jpg.1`**, ce qui casse l'extension (`apps/webcam-rx/src/rx.rs` l. 445-456) : défaut
  existant, à corriger avec ce lot (corrigé à part le 2026-12-22, `IND-I2-31` :
  `photo (1).jpg`). Aucun récepteur ne pose la marque Internet de Windows
  (`Zone.Identifier` : aucune occurrence dans `apps` ni `crates`).
- Web (prototype) : 32 Mio au plus, tout en mémoire (`crates/web-rx/src/moteur.rs` l. 50).

### 4. Suppositions

- S1 : Android (application Fichiers de Google), iPhone (application Fichiers) et l'Explorateur
  de Windows ouvrent ou extraient une archive ZIP « stockée » (sans compression) à noms UTF-8,
  d'hôte MS-DOS et de version 2.0. Comportement connu des systèmes, **non essayé** dans ce lot.
- S2 : les outils d'extraction courants ignorent un commentaire d'archive court. Non essayé.
- S3 : l'Explorateur de Windows interprète certains fichiers à la simple ouverture d'un dossier
  (`desktop.ini`, `.lnk`, `.url`, `.scf`, `.library-ms`, `.searchConnector-ms`,
  `.settingcontent-ms`). Comportement connu, non essayé ici.

## Options

### Option A : archive ZIP canonique, index servi tôt, liste vérifiée avant l'accord

L'émetteur assemble les fichiers choisis dans une archive ZIP « stockée » (méthode 0), de forme
canonique (« Décision proposée », § 1), marquée par un commentaire, émise comme un fichier V1. Le
répertoire central, à la fin de l'archive, tient dans le dernier chunk ou dans les deux derniers.
L'émetteur sert ces chunks **dès le début puis à intervalle régulier** (politique d'émetteur). Le
récepteur nouveau les reconstruit en mémoire **avant l'accord**, les vérifie seuls contre la racine
Merkle, lit le répertoire central et pose **une seule question qui liste les fichiers et la taille
totale**, tirés du contenu vérifié et non d'un texte libre de l'émetteur. Après l'accord et la
vérification du SHA-256, il extrait les fichiers.

- Récepteurs publiés (Android 0.3.2, Windows 0.3.0) et iPhone 0.3.2 face à un émetteur nouveau :
  le même flux leur donne une question ordinaire (nom du lot, taille), puis un fichier `.zip` livré
  comme tout fichier, ouvrable avec les outils du système (S1). Les chunks de l'index servis tôt
  ne sont pour eux que des symboles d'un chunk du fichier, reçus plus tôt (contexte § 1, point 6).
- Récepteur nouveau face aux émetteurs publiés : rien ne change (un fichier à la fois). Une archive
  ZIP envoyée sans la marque est livrée telle quelle.
- Identité et reprise : un seul objet V1 ; reprise inchangée. L'archive est déterministe (ordre,
  dates et champs fixes) : deux émetteurs des mêmes fichiers sous les mêmes noms, dans la même
  langue d'interface, produisent le même manifeste. Le service de l'index ne change pas l'objet.
- Empreintes de référence : inchangées. Un fichier seul n'est **jamais** mis en archive et la
  politique de service de l'index ne s'applique qu'aux lots.
- Coût : écriture et lecture stricte du profil ZIP dans le cœur ; décodage d'un ou deux chunks
  avant l'accord dans `vq-rx` ; politique de service de l'index dans le carrousel FF1 ; sélection
  multiple dans quatre émetteurs ; écrans de question et de résultat à plusieurs fichiers. Débit :
  2,7 % par chunk d'index servi toutes les 8 s (§ 3).
- Risques : analyse d'un format riche (réduite à une grammaire figée) ; comportement des outils
  des systèmes pour les récepteurs publiés (S1) ; temps d'apparition de la question (§ 3, à
  mesurer).

### Option A' : la même archive, sans index servi tôt

Variante de la première rédaction : la question ne montre que le nom du lot, texte libre de
l'émetteur jamais rapproché du contenu, et la liste n'apparaît qu'à l'arrivée. **Écartée** : elle
ne remplit pas le critère de la demande, et un émetteur hostile pourrait annoncer deux photos et
livrer mille fichiers.

### Option B : une émission par fichier dans une même séance (DEC-17 (a))

- Récepteurs publiés : chaque fichier tel quel, avec **N questions d'accord**.
- Récepteur nouveau : pour poser une seule question, il lui faut un descripteur de lot (émission
  d'index ou convention de nom), donc un format à inventer.
- Temps : sans canal retour, l'émetteur boucle sur tous les fichiers ; un récepteur qui a manqué
  une partie du fichier k attend le retour de k. Un récepteur ne suit qu'une session active à la
  fois (`receiver.rs`, session `active` unique ; les autres étiquettes vont au tampon borné,
  l. 462-470).
- Identité et reprise : par fichier, inchangées.
- Coût : ordonnanceur de plusieurs sessions dans l'émetteur, file de sessions dans le récepteur ;
  le plus lourd.

### Option C : extension « plusieurs fichiers » du manifeste V2 (ADR 0016 § 7, `0x0010`)

La table voyage dans le manifeste et la question liste tout dès sa lecture. Mais un récepteur
publié refuse tout et ne reçoit rien (contexte § 1, point 9), et le manifeste V2 n'est pas
émissible par défaut avant la spécification. Identité : propre au V2.

### Option D : hybride, A maintenant, C plus tard

Le **même objet** (l'archive canonique) pourra voyager sous un manifeste V2 dont l'extension
`0x0010` décrit les entrées par décalage et longueur dans l'objet, ce que l'ADR 0016 § 7 prévoit ;
le service de l'index deviendra alors inutile.

## Décision proposée

**Option A, avec la suite D en perspective.** Raisons : elle remplit le critère de la demande (une
seule question, liste et taille totale vérifiées) ; elle donne un `.zip` ouvrable aux récepteurs
publiés ; elle ne touche ni le manifeste, ni le transport, ni la reprise ; elle s'appuie sur des
fonctions qui existent déjà (tampon d'avant accord, décodage pur d'un chunk, vérification Merkle
d'un record isolé).

### 1. Profil ZIP canonique (grammaire)

Entiers petit-boutistes, comme tout ZIP. Une archive n'est un lot que si **chaque** champ a la
valeur exigée ; sinon elle est livrée telle quelle, comme aujourd'hui. La lecture n'emploie aucune
bibliothèque ZIP : c'est une vérification de forme fixe, doublée d'un oracle Python indépendant.

**Structure** : entrée 1 (en-tête local puis données), …, entrée n, puis n entrées centrales dans
le même ordre, puis la fin d'archive et son commentaire. Rien avant la première entrée (une
archive commence par `50 4b 03 04`), rien entre les parties. 1 ≤ n ≤ 1 000.

**En-tête local (30 octets, puis le nom)**

| Octets | Champ | Valeur exigée |
|---|---|---|
| 0-3 | signature | `0x04034b50` |
| 4-5 | version nécessaire | `0x0014` |
| 6-7 | drapeaux | `0x0800` (nom en UTF-8) |
| 8-9 | méthode | 0 |
| 10-11 | heure | `0x0000` |
| 12-13 | date | `0x0021` (1980-01-01) |
| 14-17 | CRC-32 | CRC-32 des données |
| 18-21 | taille compressée | taille des données, inférieure à `0xFFFFFFFF` |
| 22-25 | taille | égale à la taille compressée |
| 26-27 | longueur du nom | 1 à 128 |
| 28-29 | longueur des champs supplémentaires | 0 |
| 30- | nom | voir « Noms » |

**Entrée centrale (46 octets, puis le nom)**

| Octets | Champ | Valeur exigée |
|---|---|---|
| 0-3 | signature | `0x02014b50` |
| 4-5 | version « créé par » | `0x0014` (hôte MS-DOS, version 2.0) |
| 6-7 | version nécessaire | `0x0014` |
| 8-27 | drapeaux, méthode, heure, date, CRC-32, deux tailles | égaux, champ par champ, à ceux de l'en-tête local de même rang |
| 28-29 | longueur du nom | égale à celle de l'en-tête local |
| 30-31 | longueur des champs supplémentaires | 0 |
| 32-33 | longueur du commentaire d'entrée | 0 |
| 34-35 | disque de début | 0 |
| 36-37 | attributs internes | 0 |
| 38-41 | attributs externes | 0 (fichier ordinaire, ni droits, ni lien symbolique, ni dossier) |
| 42-45 | décalage de l'en-tête local | position réelle de l'en-tête local de même rang |
| 46- | nom | identique octet pour octet au nom de l'en-tête local |

**Fin d'archive (22 octets, puis le commentaire)**

| Octets | Champ | Valeur exigée |
|---|---|---|
| 0-3 | signature | `0x06054b50`, à la position S − 35 exactement |
| 4-5, 6-7 | numéro du disque, disque du répertoire | 0, 0 |
| 8-9, 10-11 | entrées sur ce disque, entrées au total | n, n |
| 12-15 | taille du répertoire central | position de la fin d'archive − décalage du répertoire |
| 16-19 | décalage du répertoire central | fin des données de l'entrée n |
| 20-21 | longueur du commentaire | 13 |
| 22-34 | commentaire | `VQ-LOT-EXP-v1` (marque proposée, plage expérimentale des chaînes de l'ADR 0014 § 2.2, non attribuée) |

Taille de l'archive inférieure à 4 Gio ; aucun enregistrement ZIP64 ni valeur sentinelle.
L'hôte MS-DOS et la version 2.0 sont retenus pour que les outils des systèmes ne donnent pas de
droits nuls aux fichiers extraits (avec un hôte Unix et des attributs nuls, `unzip` créerait des
fichiers de mode 000 ; supposition à vérifier par S1).

**Entrée de bourrage** : admise **seulement à l'intérieur d'une enveloppe de l'ADR 0021**, jamais
dans un lot émis en clair : une dernière entrée, exemptée de l'ordre des noms, au nom fixe proposé
`VQ-BOURRAGE-EXP-v1`, faite d'octets nuls vérifiés, jamais extraite ni montrée dans la liste ;
elle obéit pour le reste à la grammaire ci-dessus. Hors enveloppe, sa présence fait livrer
l'archive telle quelle.

**Noms** : UTF-8 valide, NFC, 1 à 128 octets, sans NUL, `/` ni `\` (lot à plat), différents de
`.` et `..`, **invariants par `sanitize_name`** (`name.rs` l. 87) ; rangés par octets strictement
croissants ; **uniques après repli de casse Unicode** (NTFS, APFS et le stockage partagé d'Android
ignorent la casse au-delà de l'ASCII : `É.txt` et `é.txt` sont un même nom).

**Vérification** : CRC-32 de chaque entrée à l'extraction (`crc32fast` 1.5.6 est déjà dans
`Cargo.lock`). Conséquences : la somme des tailles extraites est bornée par la taille de l'archive,
vérifiée par SHA-256 et Merkle ; aucune décompression, donc aucune bombe de décompression ; aucun
chemin, donc aucune sortie du dossier ; aucun droit ni lien symbolique.

Surcoût de l'archive (CALCUL) : 30 + n et 46 + n octets par fichier de nom long de n octets, plus
22 + 13 octets de fin ; 383 octets pour 3 fichiers de noms de 20 octets, 13 635 octets pour 100
fichiers de noms de 30 octets. Répertoire central au plus : 1 000 × (46 + 128) = 174 000 octets,
plus 35 octets de fin, moins qu'un chunk de 262 144 octets : il occupe **le dernier chunk, ou les
deux derniers** s'il chevauche une frontière de chunk (CALCUL).

### 2. Émission

- Deux fichiers ou plus : lot ; un seul fichier : émission ordinaire, **inchangée octet pour
  octet**.
- Assemblage par le cœur (une implémentation, tous les émetteurs) : noms mis en NFC, assainis
  (`sanitize_name`), doublons (après repli de casse) départagés par « nom (2).ext » puis
  retronqués à 128 octets en gardant l'extension ; tri ; archive canonique.
- Nom du lot dans le manifeste : `N fichiers (premier, deuxième, …).zip`, texte localisé, tronqué
  **à l'intérieur des parenthèses** pour tenir en 128 octets, le suffixe `).zip` étant conservé. Il
  ne sert qu'aux récepteurs publiés ; le récepteur nouveau ne l'affiche pas et ne l'analyse pas.
- Supposition à vérifier au prototype : l'archive peut être une source positionnelle composée
  (en-têtes produits à la volée, données lues dans chaque fichier,
  `crates/content/src/source.rs` l. 83-90 ; `TxSession::from_source`,
  `crates/sched/src/session.rs` l. 392), sans copie temporaire.
- Entrées : Android `ACTION_SEND_MULTIPLE` et `OpenMultipleDocuments` ; iOS sélection multiple ;
  Windows plusieurs fichiers par « Envoyer vers », par le sélecteur et par dépôt ; Web
  `<input multiple>` et dépôt de plusieurs fichiers (32 Mio au total).
- Bornes avant toute préparation : 1 000 fichiers (le répertoire central tient alors en deux
  chunks au plus, et la liste reste lisible ; ZIP sans ZIP64 en admettrait 65 535), archive de
  moins de 4 Gio ; au-delà, message clair et aucune émission (Q2).

### 3. Index servi tôt et liste vérifiée avant l'accord

**Émetteur (politique, non normative, ADR 0014 § 3.2).** Pour un lot, les chunks d'index (le
dernier, ou les deux derniers si le répertoire central chevauche) sont servis en entier au début de
l'émission, puis toutes les P secondes, en plus du carrousel ordinaire ; chaque service emploie des
ESI neufs pris dans une plage que l'émetteur se réserve (une coïncidence avec un ESI des tours ne
donne qu'un doublon, identique et ignoré). Valeur proposée P = 8 s. Coût (CALCUL, contexte § 1,
point 8 ; profil code 3, 14,946 états par seconde) : 0,22 s par chunk servi, soit 2,7 % du débit
pour un chunk d'index, 5,4 % pour deux ; un récepteur qui arrive en cours d'émission attend au plus
P + 0,22 s, ou un service de plus si des symboles se perdent ; le tampon gardant 18 s d'émission
(contexte § 1, point 4), les symboles de deux services successifs s'y additionnent. Pour un lot qui
tient en une fenêtre, les chunks d'index passent aussi dans le tourniquet ordinaire.

**Récepteur nouveau.**

1. **Déclencheur de l'attente.** Le récepteur n'attend la liste que si le nom du manifeste a la
   forme que produisent les émetteurs nouveaux : un nombre, un espace, un mot, un espace, une
   parenthèse ouvrante, et la fin `).zip` (casse indifférente), par exemple
   `3 fichiers (a.jpg, b.jpg, c.pdf).zip` ou `3 files (…).zip`. Ce nom n'est qu'un indice : il ne
   décide de rien, la liste reste vérifiée. Il affiche alors « Lecture de la liste des
   fichiers… » au lieu de la question, **au plus T = 9 s** (proposé : une période P de 8 s plus un
   service de 0,22 s, arrondis). Tout autre manifeste, y compris un `.zip` ordinaire d'un émetteur
   publié, reçoit la question ordinaire **sans aucune attente**. Pire cas pour un `.zip` ordinaire
   dont le nom aurait par hasard cette forme : 9 s de retard, puis la question ordinaire.
2. Dès que le tampon d'avant accord contient K + 2 symboles du dernier chunk (K = 1 024 + ⌈d/8⌉, d
   profondeur Merkle, soit 1 024 à 1 026 pour un lot de moins de 4 Gio ; CALCUL d'après `DOSSIER.md`
   l. 141), il lance le décodage pur de ce chunk en mémoire et sa vérification par `verify_record`
   contre la racine du manifeste. Il lit la fin d'archive ; si le répertoire central commence dans
   l'avant-dernier chunk, il fait de même pour celui-ci. Mémoire : deux records au plus (525 312
   octets pour d = 16) ; dans le tampon de 32 Mio, un chunk servi occupe environ 1 140 × 352 octets,
   soit 401 Ko (CALCUL). Rien n'est écrit sur disque, ce qui reste conforme à la règle « aucune
   écriture massive avant l'accord ».
3. Il applique au répertoire central et à la fin d'archive toutes les règles du § 1 qui ne portent
   pas sur les en-têtes locaux (entrées, noms, tailles, décalages contigus : le décalage de
   l'entrée i + 1 vaut celui de l'entrée i plus 30 + nom + taille, et le répertoire commence après
   la dernière entrée), et les règles de sécurité du § 5.
4. Si tout passe, **une seule question** : « Recevoir N fichiers, X au total ? », suivie de la
   liste des noms tels qu'ils seront écrits et de la taille de chacun ; X est la somme des tailles.
   Ces données viennent d'octets liés à la racine Merkle du manifeste, donc identiques à ceux qui
   seront extraits. Le nom libre du manifeste n'est pas montré.
5. Sinon (pas de marque, grammaire non respectée, délai T dépassé) : question ordinaire (nom et
   taille, comme aujourd'hui) ; à l'arrivée, l'archive est livrée **telle quelle, jamais extraite**,
   puisque sa liste n'a pas été montrée. Règle générale : **aucune extraction sans qu'une liste
   vérifiée ait été montrée avant un geste d'accord**. Pour un envoi protégé (ADR 0021), la liste ne
   peut être lue qu'après le code : elle s'affiche alors, suivie d'un bouton « Enregistrer les N
   fichiers », qui est ce geste ; les types interprétés par Windows (§ 5) restent refusés à
   l'extraction. Si la liste arrive pendant que la question ordinaire attend une réponse, la
   question est remplacée par la question à liste : il n'y en a toujours qu'une.
6. Après l'accord et la vérification du SHA-256 : contrôle des en-têtes locaux (§ 1), puis
   extraction (§ 4).

**Ce qui reste à prouver par un essai** : temps d'apparition de la question sur le Galaxy S24+ en
conditions réelles (début d'émission et arrivée en cours d'émission) ; absence de régression sur
les récepteurs publiés (même flux, durée totale, blocs ouverts bornés par `ff1_limits(128)`) ;
coût réel du service de l'index sur la durée totale ; tenue de l'horizon de 18 s du tampon quand
la question attend longtemps (le décodage a lieu dès la réception du chunk, la liste est gardée
hors du tampon) ; reconnaissance du nom par le déclencheur dans les langues de l'interface.

### 4. Réception et extraction

- Contrôle de la place libre (somme des tailles), puis extraction de chaque fichier :
  - Android 10 et plus : un fichier par entrée dans Téléchargements (MediaStore, `IS_PENDING`,
    relecture), sans sous-dossier ;
  - **Android 8 et 9** : un seul geste, le choix d'un dossier par le sélecteur
    (`ACTION_OPEN_DOCUMENT_TREE`), puis écriture des fichiers dans ce dossier ; refus du choix :
    l'archive peut être enregistrée telle quelle par le parcours « Enregistrer » actuel ;
  - iOS : documents de l'application ; Windows : `Téléchargements\VORQALUX`, doublons en
    « nom (1).ext » (correction de `rx.rs` l. 445-456), **marque Internet** (`Zone.Identifier`,
    zone 3) posée sur chaque fichier écrit, reçu seul ou extrait.
- Chaque copie est relue ; CRC-32 et SHA-256 calculés et affichés.
- **Échec au fichier k sur N** (place, refus du système, annulation) : arrêt ; l'écran dit quels
  fichiers sont écrits et vérifiés et lesquels ne le sont pas ; les fichiers écrits restent (ils
  sont complets et vérifiés, les retirer ferait perdre des données à l'utilisateur) ; l'archive
  reste dans le stockage privé tant que l'utilisateur peut choisir « Réessayer » (les fichiers
  restants) ou « Abandonner » (suppression de l'archive privée).
- Après succès : l'archive privée est supprimée, comme un fichier seul aujourd'hui.
- Écran de résultat : la liste, avec « Ouvrir » sur chaque fichier (un geste par fichier,
  `ACTION_VIEW` sous Android, feuille de partage sous iOS) et « Ouvrir le dossier » sous Windows.
- Dates : les fichiers prennent la date de leur écriture.
- Récepteur Web (prototype) : livraison de l'archive telle quelle en v1.

### 5. Types que Windows interprète

Sous Windows, si le lot contient un nom de la liste fermée proposée (S3) : `desktop.ini`, ou une
extension `.lnk`, `.url`, `.scf`, `.library-ms`, `.searchConnector-ms`, `.settingcontent-ms` (casse
indifférente), la question le signale et le lot n'est pas extrait : l'archive est livrée telle
quelle. Un fichier seul de ces types reste livré comme aujourd'hui, son nom étant montré dans la
question. La liste est révisable ; elle ne vaut que pour l'extraction d'un lot.

## Sécurité

| Risque | Mesure |
|---|---|
| Liste annoncée différente du contenu | la liste montrée vient du répertoire central vérifié par Merkle (§ 3) ; jamais du nom libre du manifeste ; extraction seulement si la liste a été montrée |
| Archive marquée fabriquée par un tiers (la marque est publique, l'émetteur n'est pas authentifié, `DOSSIER.md` l. 121) | la question montre tous les noms et toutes les tailles avant l'accord ; types interprétés par Windows refusés à l'extraction (§ 5) ; marque Internet sous Windows ; 1 000 entrées au plus |
| Chemin qui sort du dossier (`../`, chemin absolu, lecteur `C:`, `\\serveur`) | aucun séparateur admis ; noms invariants par `sanitize_name` ; écriture par nom de fichier seul dans le dossier de destination |
| Noms réservés de Windows | préfixés par `sanitize_name` (`name.rs` l. 17-21, l. 55-61) ; un nom non invariant fait refuser le lot |
| Collisions | noms uniques après repli de casse Unicode ; à la destination, règle de doublon de la plateforme |
| Bombe de décompression | méthode 0 seule ; somme des tailles bornée par la taille vérifiée de l'archive |
| Nombre et taille | 1 000 entrées au plus ; archive de moins de 4 Gio ; place libre contrôlée avant extraction |
| Droits, liens symboliques, dossiers | attributs nuls, hôte MS-DOS ; aucun dossier ; rien n'est exécuté ni ouvert automatiquement |
| Archive qui se lit différemment selon l'outil (répertoire central et en-têtes locaux divergents, entrées superposées, octets ajoutés en tête) | grammaire du § 1 : même ordre, égalité champ par champ, décalages réels, contiguïté, rien en tête ; sinon archive livrée telle quelle |
| Données hostiles avant l'accord | décodage borné à deux records en mémoire, vérification Merkle avant toute lecture, aucune écriture |
| ZIP quelconque envoyé par l'utilisateur | sans la marque exacte, jamais extrait |

## Ordre de réalisation et mécanisme commun

Même principe pour les trois ADR : transport et manifeste V1 inchangés, sens du contenu livré
reconnu par une règle unique du cœur (`classify_delivered`, ADR 0019), qui rend ici `Lot`. Cet ADR
ajoute une lecture **avant l'accord**, limitée aux chunks d'index. Ordre conseillé : ADR 0019, puis
cet ADR (le lot sert d'enveloppe intérieure à l'ADR 0021), puis ADR 0021.

## Critères d'acceptation

1. Vecteurs publiés (proposition : `docs/spec/fixtures/lot_v1.json`) : lots positifs (2, 3 et
   1 000 entrées, entrée vide, noms non ASCII, répertoire central à cheval sur deux chunks) avec
   les octets attendus ; négatifs, chacun « archive livrée telle quelle » : marque absente ou
   différente, ZIP64, méthode 8, drapeau de chiffrement, descripteur de données, trou,
   chevauchement, octets ajoutés en tête, en-tête local divergent, ordre central différent de
   l'ordre local, décalage d'en-tête local faux, taille du répertoire fausse, disque de début non
   nul, version « créé par » différente, nom avec `/`, `..`, nom réservé non préfixé, doublon,
   doublon après repli de casse (`É.txt`, `é.txt`), désordre, attributs non nuls, 1 001 entrées,
   CRC faux. L'émetteur reproduit les octets attendus ; un oracle Python indépendant classe les
   vecteurs comme le cœur.
2. Test du récepteur : liste produite avant l'accord à partir des seuls symboles des chunks
   d'index, identique à la liste extraite ; aucune écriture sur disque avant l'accord ; liste
   refusée si un symbole d'index est altéré (preuve Merkle).
3. `tools/empreintes_reference.py --comparer` : aucune différence sur les parties émission et
   formats par rapport au relevé de référence.
4. Essais sur appareils réels, avec le propriétaire : lot de 3 fichiers (photo, PDF, nom accentué)
   depuis l'émetteur nouveau vers Android 0.3.2 et Windows 0.3.0 (et iPhone 0.3.2) : un `.zip`
   reçu, ouvert avec les outils du système (S1), durée comparée à celle du même lot sans service
   de l'index ; vers les récepteurs nouveaux : une seule question avec la liste, puis trois
   fichiers à l'endroit habituel, SHA-256 de chacun égal à celui du fichier source ; temps
   d'apparition de la question au début et en cours d'émission ; lot de 200 photos depuis le
   Galaxy S24+ ; reprise après arrêt du récepteur ; Android 8 ou 9 (émulateur) : choix du dossier ;
   échec provoqué au milieu de l'extraction (place épuisée).
5. Aucun fichier écrit hors du dossier de destination ; marque Internet présente sur les fichiers
   écrits sous Windows.

## Questions au propriétaire

- **Q1.** Réviser DEC-17 en retenant son option (b) (« archive produite par le SDK »), sous la
  forme d'un profil de ZIP stocké propre au projet, et réviser A11 en conséquence, à la place
  d'« une émission par fichier jusqu'au manifeste V2 » ? La question d'accord unique avec la
  liste et la taille totale vérifiées est tenue (§ 3), au prix de **2,7 % du débit par chunk
  d'index servi toutes les 8 s (5,4 % pour deux)** et d'une **question différée** de 0,2 s à
  8,2 s environ selon le moment où le récepteur arrive (9 s au plus), pour les lots seulement.
  Recommandation : **oui**.
- **Q2.** Pour la v1, une sélection à plat (pas de dossiers), 1 000 fichiers au plus, moins de
  4 Gio par envoi, et refus d'extraire sous Windows un lot qui contient un type interprété par
  l'Explorateur ? Recommandation : **oui** ; les dossiers et les envois plus gros (ZIP64)
  viendront s'il y a une demande.

## Alternatives écartées

- **Question sans liste vérifiée** (option A') : ne remplit pas la demande ; le nom du lot est un
  texte libre de l'émetteur.
- **Index en tête d'archive** (première entrée cachée) : un fichier de plus pour les récepteurs
  publiés qui extraient avec les outils du système, sans gain sur le répertoire central, déjà à la
  fin et déjà standard.
- **Format de conteneur propre** : un récepteur publié recevrait un fichier qu'il ne sait pas
  ouvrir.
- **tar** : ouverture native moins répandue sur téléphone (supposition non vérifiée) ; aucun gain
  sur ZIP stocké.
- **ZIP compressé** : la plupart des fichiers partagés sont déjà compressés ; la décompression ouvre
  la question des bombes et des écarts entre outils.

## Conséquences

**Ne change pas** : manifeste V1, transport, reprise, identité d'un fichier seul, empreintes de
référence, vecteurs existants ; aucun identifiant attribué (la marque `VQ-LOT-EXP-v1` sera
attribuée par le lot qui la code et inscrite dans les « Attributions postérieures » de
l'ADR 0014).

**Change, pour les lots seulement** : une lecture avant l'accord (décodage pur, en mémoire, de deux
chunks au plus) dans `vq-rx` et une politique de service de l'index dans le carrousel FF1.

**Points faibles connus** : temps d'apparition de la question et coût réel du service de l'index non
mesurés (§ 3) ; question différée de 9 s au plus pour un lot, et pour un `.zip` ordinaire dont le
nom aurait par hasard la forme du déclencheur ; comportement des outils d'extraction des systèmes
pour les récepteurs publiés (S1, non essayé) ; liste de types Windows fondée sur S3 ; date fixe de
1980 visible quand un récepteur publié ouvre l'archive avec les outils du système ; le nom du lot
dépend de la langue de l'émetteur (pas de reprise entre deux émetteurs de langues différentes) ;
borne de 4 Gio ; aucune étiquette git ne marque les versions publiées (le rapprochement entre code
publié et code cité est à refaire à la main).

**Travaux ouverts** : `IND-I2-21` (réalisation après réponse) ; DEC-17 et A11 à mettre à jour
selon Q1 ; `docs/product/PLATFORM_INTEGRATION_MATRIX.md` l. 94 et l. 108, en retard sur le code ;
ADR 0016 § 7, extension `0x0010`, inchangée et compatible avec l'objet défini ici ; `IND-I5-04`
(la grammaire du lot et la lecture avant l'accord sont des cibles de fuzzing).
