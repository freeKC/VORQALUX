# ADR 0019 : textes et liens partagés, reconnus à l'arrivée sans changer le manifeste

Date : 2026-12-18 ; révisé le même jour après relecture adverse.

Statut : **accepté le 2026-12-18 par délégation du propriétaire, révisable par lui** (pilotage
délégué par la directive du 2026-12-16). La relecture adverse a eu lieu le même jour, en deux
passes. Les deux questions de la section « Questions au propriétaire » lui sont posées ; en
attendant sa réponse, la réalisation suit les réponses recommandées (schémas `http` et `https`
seulement ; fichier `.txt` gardé à l'endroit habituel), toutes deux réversibles sans toucher au
format. Ligne `IND-I2-20` de `docs/backlog.csv` (demande du propriétaire du 2026-12-16). Étude menée avec
les ADR 0020 (plusieurs fichiers, `IND-I2-21`) et 0021 (chiffrement optionnel, `IND-I2-19`), qui
partagent le même mécanisme (section « Ordre de réalisation et mécanisme commun »).

Révision du 2026-12-18, après relecture adverse : adresses IPv4 numériques refusées comme lien,
écran qui ne laisse pas croire que l'émetteur est identifié, partie de l'adresse mise en avant,
borne d'affichage du texte ramenée à 64 Kio, caractères invisibles rendus visibles, Android 8 et 9,
écart à la ligne du backlog écrit comme un choix.

Portée : un texte. **Aucun code, aucun format en service, aucun registre, aucun identifiant n'est
modifié ni attribué.** Le manifeste V1 reste le seul manifeste émis et reçu.

## Contexte

Faits vérifiés dans le code au commit `846b75f` (lecture seule, rien compilé ni exécuté pour ce
relevé), sauf mention « supposition ». Les commits suivants de cette branche ne touchent que des
textes. La relecture adverse a vérifié qu'entre le code des versions publiées et `846b75f`, les
sources de réception ne diffèrent que par des commentaires.

### 1. Ce que le protocole transporte

1. Le manifeste V1 fait 256 octets fixes et ne décrit qu'un fichier : taille, SHA-256, racine
   Merkle et un nom de 128 octets au plus (`crates/wire/src/manifest.rs` l. 1-17, l. 42) ; aucun
   champ de type de contenu ; tout octet réservé non nul fait refuser le manifeste (l. 122 et
   suivantes). L'ADR 0016 réserve une extension « type de contenu » (`0x0002`, ignorable) pour un
   futur manifeste V2, « jamais un motif d'ouverture ou d'exécution automatique » (ADR 0016 § 7),
   mais ce manifeste n'existe pas : un prototype doit être compilé derrière `experimental`, refusé
   à l'exécution sans `allow_experimental`, et la configuration par défaut d'un émetteur publié
   « émet toujours le manifeste V1 » (ADR 0016 § 4).
2. Un récepteur V1 refuse tout manifeste V2 (`TagMismatch`, `crates/rx/src/receiver.rs` l. 484-489),
   sans rien écrire (ADR 0016 § 4).
3. Règles déjà écrites : « Le nom reçu n'est jamais un chemin. Aucune exécution automatique de
   contenu reçu. » (`docs/spec/DOSSIER.md` l. 17) ; les fichiers non vérifiés ne sont jamais
   ouverts automatiquement (l. 161).

### 2. Ce que font les applications publiées

Versions publiées, d'après `site/data/targets.json` et `CHANGELOG.md` (« Status on
2026-12-18 ») : Android 0.3.2 sur Google Play ; Windows 0.3.0 (installateur de la version
GitHub `windows-v0.3.0`) ; archive de l'émetteur Web 0.3.0. L'iPhone 0.3.2 est soumis à Apple et
non approuvé : il n'est pas publié, mais son code est celui que la publication figera, il est donc
examiné avec les autres. Le récepteur Web est un prototype non publié. Dans la suite, « récepteurs
publiés » désigne Android 0.3.2 et Windows 0.3.0, et « émetteurs publiés » Android 0.3.2,
Windows 0.3.0 et Web 0.3.0.
Les chemins Android abrégés (`tx/…`, `ui/…`, `engine/…`, `.../receiver/…`) sont relatifs à
`apps/android/app/src/main/java/com/vorqalux/receiver/`.

**Émission d'un texte.** Seule l'application Android accepte un texte partagé :

- filtre d'intention `android.intent.action.SEND`, type `*/*`, sans `SEND_MULTIPLE`
  (`apps/android/app/src/main/AndroidManifest.xml` l. 65-78) ;
- un texte seul devient un fichier texte UTF-8 sans marque d'ordre des octets, nommé d'après
  `EXTRA_SUBJECT` (assaini, `.txt` ajouté), sinon `partage.txt` ; au-delà de 200 000 caractères il
  est refusé, jamais tronqué (`apps/android/app/src/main/java/com/vorqalux/receiver/tx/ShareFlow.kt`
  l. 16, l. 19, l. 45-66 ; écriture : `tx/SendViewModel.kt` l. 154-169) ;
- aucun traitement propre aux liens : une adresse est émise comme un texte.

iOS, Windows et l'émetteur Web n'acceptent qu'un fichier (sélecteur à un seul fichier :
`apps/ios/VORQALUX/Send/SendView.swift` l. 171 et l. 186 ; `apps/desktop/src/main.rs` l. 312-333 ;
`web/sender/vorqalux-sender.js` l. 497, l. 529 et l. 539).

**Réception.** Tous les récepteurs posent une question d'accord avec le nom assaini et la taille,
puis livrent un fichier :

- Android 10 et plus : copie vérifiée dans Téléchargements (MediaStore, `IS_PENDING`,
  `engine/DownloadsSave.kt` l. 23-44 ; lancement : `ui/FastViewModel.kt` l. 560-597) ; bouton
  « Ouvrir avec » qui lance `ACTION_VIEW` sur le fichier avec un type déduit de l'extension, et
  seulement sur un geste (`ui/SimpleReceiveScreen.kt` l. 480-497 ; `ui/ReceivedSave.kt` l. 74) ;
  pas d'action « Partager ». Android 8 et 9 (l'application est publiée pour Android 8.0 et plus) :
  pas de copie automatique, bouton « Enregistrer » et sélecteur de documents
  (`ui/ReceivedSave.kt` l. 13-18, l. 45).
- iOS : fichier dans les documents de l'application ; feuille de partage du système sur un geste
  (`apps/ios/VORQALUX/Receive/ReceiveView.swift` l. 276-278).
- Windows : copie dans `Téléchargements\VORQALUX` (`apps/desktop/src/recv.rs` l. 235) ; seul
  bouton : « Ouvrir le dossier » (l. 1746).
- Web (prototype) : enregistrement par le navigateur, type `application/octet-stream`
  (`web/receiver/vorqalux-receiver.js` l. 203) ; aucune action d'ouverture.

Aucun récepteur n'ouvre quoi que ce soit sans geste. Un lien partagé depuis un téléphone arrive
donc aujourd'hui comme un fichier `.txt` que l'utilisateur doit ouvrir, puis copier, puis coller
dans un navigateur.

### 3. Suppositions

- S1 : les applications qui partagent un lien sous Android mettent l'adresse seule dans
  `EXTRA_TEXT` ; certaines y ajoutent un titre ou une phrase (« Regarde : https://… »). Non relevé
  sur un échantillon d'applications.
- S2 : les adresses partagées par les navigateurs sont en ASCII (caractères non ASCII encodés en
  `%XX`). Non vérifié.

## Options

Le besoin : à l'arrivée, un texte doit se lire et se copier ou se partager ; un lien doit pouvoir
s'ouvrir dans le navigateur après accord ; un récepteur plus ancien reçoit toujours un fichier
texte ; rien n'est lancé sans geste.

### Option A : reconnaissance par le contenu, aucun changement d'émission

L'émetteur continue d'émettre un fichier `.txt` UTF-8 (comportement actuel d'Android). Un
récepteur nouveau, **après** la vérification du SHA-256 et la livraison du fichier, examine ce
fichier selon une règle unique, écrite dans le cœur commun (`vorqalux-rx`) et couverte par des
vecteurs : s'il s'agit d'un petit texte, il l'affiche avec « Copier » et « Partager » ; si le
texte entier est une seule adresse `http` ou `https`, il affiche l'adresse complète et un bouton
« Ouvrir le lien ». Règle détaillée dans « Décision proposée ».

Écart choisi : la ligne du backlog dit que « le type du contenu voyage avec le manifeste ou le
nom ». Dans cette option, rien ne voyage : le type est **déduit du contenu** par le récepteur.
C'est ce qui garde les récepteurs publiés inchangés et fait reconnaître les partages des émetteurs
publiés ; le type déclaré viendra avec le manifeste V2 (option D).

- Récepteurs publiés (Android 0.3.2, Windows 0.3.0) et iPhone 0.3.2 face à un émetteur nouveau :
  **rien ne change**, ils reçoivent le même fichier `.txt`, aux mêmes octets.
- Récepteur nouveau face aux émetteurs publiés : la reconnaissance s'applique aussi, puisque
  l'émetteur Android 0.3.2 produit déjà ces fichiers (Windows 0.3.0 et Web 0.3.0 n'émettent pas de
  texte).
- Identité et reprise : inchangées (même objet, même manifeste).
- Empreintes de référence (`tools/empreintes_reference.py`) : aucune sortie d'émission ni de
  réception ne change ; la règle n'agit qu'après livraison. Seule change l'entrée
  `formats/abi-jni`, qui relève les signatures JNI : la liaison Android ajoute une fonction
  (réalisation Android, 2026-12-20 ; écart attendu, documenté dans
  `research/reports/EMPREINTES_reference.md`).
- Coût : une fonction du cœur et ses vecteurs ; un écran de résultat par plateforme.
- Risques : faux positif (un vrai fichier `.txt` qui ne contient qu'une adresse) : sans gravité,
  puisque l'ouverture reste un choix ; texte d'accompagnement autour de l'adresse (S1) : le lien
  n'est pas proposé, le texte reste copiable.

### Option B : convention de nom reconnue par les récepteurs nouveaux

L'émetteur marque l'intention dans le nom, par exemple `Titre de la page.lien.txt`, et le
récepteur nouveau ne propose l'ouverture que pour ce suffixe. Compatibilité : un récepteur ancien
reçoit un `.txt` au nom un peu plus long ; un récepteur nouveau face à l'émetteur Android 0.3.2 ne
reconnaît rien (ses fichiers n'ont pas le suffixe). Identité : un autre nom donne un autre
manifeste, sans conséquence pratique. Empreintes : inchangées (le suffixe ne vaut que pour les
partages de texte, absents des relevés). Gain réel sur A : distinguer « partage d'un lien » de
« fichier qui contient une adresse » ; perte : les partages des émetteurs déjà installés ne sont
pas reconnus, et le nom devient une convention à spécifier et à geler (ADR 0014 § 2.2).

### Option C : extension « type de contenu » du manifeste V2 (ADR 0016 § 7, `0x0002`)

Le type voyage dans une extension ignorable. Compatibilité : un récepteur publié (Android 0.3.2,
Windows 0.3.0) refuse le manifeste V2 entier (`TagMismatch`, contexte § 1, point 2) et **ne reçoit
rien**, ce qui contredit l'exigence « un récepteur plus ancien reçoit toujours un fichier texte » ;
émettre en V1 et en V2 doublerait le coût (deux identités, ADR 0016 § 4). Délai : le manifeste V2
n'est pas émissible par défaut avant la spécification (`IND-I5-01`). Identité : propre au manifeste
V2. Empreintes : inchangées tant que V1 reste le défaut.

### Option D : hybride, A maintenant et C plus tard

A dès maintenant ; quand le manifeste V2 sera normatif, l'émetteur pourra ajouter l'extension
ignorable « type de contenu » comme simple indice, la règle de contenu restant la référence (un
récepteur V2 qui ignore l'extension retombe sur A). Rien à décider aujourd'hui pour la seconde
moitié.

## Décision proposée

**Option A**, avec la suite D en perspective. Raisons : c'est la seule option qui satisfait à la
fois l'exigence de compatibilité (fichier texte inchangé pour tout récepteur ancien) et la
reconnaissance des partages des émetteurs déjà installés ; elle ne touche ni le manifeste, ni le
transport, ni l'émission, ni aucun identifiant ; elle n'agit qu'après la vérification du SHA-256.

### 1. Règle de reconnaissance (cœur commun, une seule implémentation)

Fonction du cœur de réception (nom provisoire `classify_delivered`), appelée sur le fichier
**livré et vérifié** ; elle rend `Fichier`, `Texte` ou `Lien`. Les seuils ci-dessous sont proposés,
révisables.

1. Candidat texte : nom assaini (`crates/content/src/name.rs` l. 87) se terminant par `.txt`
   (casse indifférente) ; taille ≤ 64 Kio (borne d'affichage ; au-delà, `Fichier`, qui garde
   « Ouvrir avec ») ; octets UTF-8
   valides (marque d'ordre des octets en tête admise et retirée) ; sinon `Fichier`.
2. `Lien` si, après retrait des blancs ASCII en tête et en fin, le texte :
   - fait au plus 2 048 octets et ne contient ni blanc, ni caractère de contrôle, ni caractère
     hors ASCII (les adresses non ASCII restent des textes, S2) ;
   - commence par `http://` ou `https://` (casse indifférente du schéma), **liste fermée** ;
   - a un hôte non vide fait de lettres, chiffres, points et tirets (ou une adresse IPv6 entre
     crochets ; une adresse IPv6 qui cache une IPv4, plages `::ffff:0:0/96`, IPv4 projetée, et
     `::/96`, IPv4 compatible, adresse non spécifiée `::` comprise, n'est pas un `Lien`, quelle
     que soit son écriture, hexadécimale ou à quatre nombres pointés ; `::1` reste admise,
     comme `127.0.0.1` en clair), un port facultatif, et ne contient **pas** de partie utilisateur (`@` avant
     l'hôte : refus, contre les adresses où un nom connu, par exemple `banque.example`, précède
     un `@` et le véritable hôte) ;
   - un hôte qui se termine par un point n'est pas un `Lien` (le standard d'adresses WHATWG
     ignore ce point : `http://1.2.3./` serait lu comme une adresse IPv4) ;
   - si le dernier libellé de l'hôte est numérique ou commence par `0x` (casse indifférente,
     `0X` compris) : l'hôte doit être une
     adresse IPv4 en forme décimale pointée canonique (quatre nombres de 0 à 255, sans zéro de
     tête) ; sinon pas de `Lien`. Les navigateurs, qui suivent le standard d'adresses WHATWG,
     liraient `http://3232235777/`, `http://0x7f.1/` ou `http://0177.0.0.1/` comme des adresses
     IPv4 du réseau local ou de la machine (supposition d'après ce standard, non essayée) ;
   - n'utilise que les caractères admis par la RFC 3986 dans le reste de l'adresse.
3. Sinon `Texte`.

La règle ne lit jamais le réseau et ne résout aucun nom. Les caractères invisibles et de sens
d'écriture que `sanitize_name` retire des noms (`name.rs` l. 25-38) sont hors ASCII : la
condition ASCII du point 2 les écarte déjà d'un `Lien`.

### 2. Ce que fait le récepteur

- `Texte` : le texte s'affiche dans une zone en lecture seule, avec « Copier » et « Partager »
  (feuille de partage du système). Les caractères de contrôle autres que saut de ligne et
  tabulation, et les caractères de format (catégorie Unicode Cf, dont les marques de sens
  d'écriture comme U+202E et les caractères d'étiquette U+E0000 à U+E007F), sauf U+200C, U+200D
  et U+00AD (Q3), sont rendus visibles à l'affichage par un signe de remplacement ; « Copier »
  copie le texte reçu tel quel. Rien n'est copié dans le presse-papiers sans geste.
- `Lien` : l'écran s'intitule « Lien reçu » ; il ne nomme ni ne suggère aucun expéditeur, car
  n'importe quel écran à portée de la caméra peut en être la source (`DOSSIER.md` l. 121). L'hôte
  s'affiche seul, en entier, sur sa propre ligne, puis l'adresse **complète** telle quelle, avec
  « Ouvrir le lien » et « Copier ». Le domaine enregistrable n'est pas mis en avant en v1 : il
  faudrait embarquer la liste publique des suffixes, publiée sous licence MPL-2.0 (d'après son site,
  non vérifié ici), à examiner au regard de `OPEN_SOURCE_STRATEGY.md` l. 334. L'ouverture n'a lieu
  que sur ce bouton, jamais d'elle-même, jamais par un réglage « toujours ouvrir ». Moyens : Android
  `ACTION_VIEW` sur l'adresse revalidée, catégorie `BROWSABLE`, sans composant imposé (le système
  peut proposer l'application associée au site, ce qui répond à « application adaptée ») ; iOS
  `UIApplication.open` ; Windows `ShellExecuteW` avec le verbe `open` sur la seule chaîne revalidée
  par le cœur ; Web, lien `target="_blank" rel="noopener noreferrer"` créé après validation.
- Le fichier `.txt` reste livré comme aujourd'hui (Téléchargements, documents, dossier ; sous
  Android 8 et 9, par « Enregistrer ») : rien n'est perdu (Q2). Sous Android 8 et 9, le texte ou le
  lien s'affiche depuis la session privée, avant tout enregistrement.

### 3. Émission

Aucun changement obligatoire. L'émetteur Android garde le nom tiré du sujet (titre de la page),
utile aux récepteurs anciens. L'ajout d'un texte saisi ou collé sur Windows, iOS et Web est
facultatif et n'entre pas dans cet ADR.

## Sécurité

| Risque | Mesure |
|---|---|
| Ouverture sans accord | aucune ouverture sans geste ; pas de réglage « toujours ouvrir » ; l'adresse complète est visible avant le bouton |
| Schémas dangereux (`javascript:`, `data:`, `file:`, `intent:`, `content:`, schémas d'applications, chemins UNC sous Windows) | liste fermée `http`, `https` ; revalidation par le cœur juste avant l'appel au système, jamais sur une chaîne retouchée par l'interface |
| Adresse trompeuse (partie utilisateur, caractères invisibles ou de sens d'écriture, homographes) | partie utilisateur refusée ; adresse ASCII seulement (un domaine international ne s'affiche qu'en forme `xn--`, ou reste un texte) ; hôte affiché seul sur sa ligne, en minuscules (précision 14) ; limite connue : `banque.example.autre.example` n'est pas signalé (pas de liste des suffixes en v1) |
| Adresse IPv4 déguisée (`http://3232235777/`, `http://0x7f.1/`, `http://0177.0.0.1/`, ou cachée dans une IPv6 : `http://[::ffff:c000:201]/`, `http://[::c000:201]/`) vers le réseau local | seule la forme décimale pointée canonique est admise ; toute IPv6 des plages `::ffff:0:0/96` et `::/96` est refusée (sauf `::1`) ; l'adresse s'affiche telle qu'elle sera ouverte |
| Écran voisin qui fait afficher une adresse de son choix (l'émetteur n'est pas identifié) | titre « Lien reçu », aucun nom d'expéditeur ni formule qui en suggère un ; ouverture sur un geste seulement |
| Taille | texte affiché borné à 64 Kio ; lien borné à 2 048 octets ; au-delà, simple fichier |
| Données hostiles dans le texte | lecture seule ; rien n'est interprété (ni HTML, ni Markdown, ni liens détectés au milieu du texte) |
| IPv6 d'un préfixe de traduction (NAT64 `64:ff9b::/96`, 6to4 `2002::/16`, Teredo `2001::/32`) | limite admise : restent des liens ; ce sont de vraies adresses IPv6 routées, traduites par une infrastructure tierce, et l'hôte affiché est celui que le système contacte (précision 12) |
| Caractère de format invisible récent | limite admise : la table de l'affichage est figée à Unicode 16.0 ; un caractère de format ajouté par une version plus récente n'est pas rendu visible (précision 13) |
| Windows : `ShellExecuteW` sur une chaîne qui ressemble à un chemin | seule une chaîne qui commence par `http://` ou `https://` et passe la règle complète est transmise |

## Ordre de réalisation et mécanisme commun

Les trois ADR reposent sur un même principe : **le transport et le manifeste V1 ne changent pas ;
le sens du contenu livré est reconnu par le récepteur nouveau, après vérification, par une règle
unique du cœur** (`classify_delivered`), qui rend `Fichier`, `Texte`, `Lien` (cet ADR), `Lot`
(ADR 0020) ou `Protégé` (ADR 0021). Ordre conseillé :

1. ADR 0019 : la fonction du cœur, ses vecteurs et l'écran de résultat ; aucun changement
   d'émission ; livrable seul.
2. ADR 0020 : le conteneur de lot (archive canonique), écrit et lu par le cœur ; il sert
   d'enveloppe intérieure à l'ADR 0021.
3. ADR 0021 : le chiffrement par code autour du lot, après la réponse du propriétaire sur le
   contrôle des exportations et sur la révision de DEC-31, réponse qui doit précéder toute fusion
   dans `main` d'un code de chiffrement (ADR 0021, Q3 et Q4).

## Critères d'acceptation

1. Vecteurs publiés (proposition : `docs/spec/fixtures/contenu_livre.json`) : au moins 40 cas,
   positifs et négatifs, avec le résultat attendu (`Fichier`, `Texte`, `Lien`) : adresse seule,
   adresse entourée de blancs, adresse avec texte autour, `javascript:`, `HTTP://` en capitales,
   partie utilisateur, port, IPv6 entre crochets, caractère de sens d'écriture, domaine non ASCII,
   2 048 et 2 049 octets, UTF-8 invalide, marque d'ordre des octets, 64 Kio et 64 Kio + 1, nom
   sans `.txt`, `http://3232235777/`, `http://0x7f.1/`, `http://0177.0.0.1/`, `http://1.2.3/`,
   `http://1.2.3./`, `http://0X7F.1/`, `http://example.com./` (refusés comme lien),
   `http://192.0.2.1/` (admis). Le cœur Rust et un oracle Python indépendant donnent les mêmes
   résultats.
2. Aucune sortie de `tools/empreintes_reference.py --comparer` ne change par rapport au relevé de
   référence (parties émission et formats), hors l'entrée `formats/abi-jni` qui change par la
   fonction JNI ajoutée (écart attendu et documenté, réalisation Android) ; le fichier `.txt`
   livré reste identique octet pour octet.
3. Essais sur appareils réels, avec le propriétaire : lien partagé depuis Chrome sur le Galaxy
   S24+ vers Windows, puis ouvert dans le navigateur après le bouton ; texte partagé vers Android
   et iPhone, copié puis collé ailleurs ; même envoi vers un Android 0.3.2 et un Windows 0.3.0 non
   mis à jour, qui reçoivent le même `.txt` qu'avant.
4. Aucun chemin de code n'ouvre une adresse hors d'un gestionnaire de geste (relecture de code et
   test d'interface qui vérifie qu'aucune intention n'est lancée à la livraison) ; aucun écran de
   lien ou de texte ne nomme d'expéditeur.

## Questions au propriétaire

- **Q1.** Limiter la v1 aux schémas `http` et `https` (pas de `mailto:`, `tel:`, `geo:`) ?
  Recommandation : **oui** ; les autres schémas s'ajoutent un à un plus tard, chacun avec sa règle.
- **Q2.** Pour un texte ou un lien reçu, garder aussi le fichier `.txt` à l'endroit habituel
  (Téléchargements, documents, dossier) ? Recommandation : **oui** pour la v1 (aucune perte,
  comportement connu), à revoir après usage.
- **Q3.** À l'affichage d'un texte, laisser tels quels U+200C (antiliant sans chasse), U+200D
  (liant sans chasse) et U+00AD (trait d'union conditionnel), alors que tous les autres
  caractères de format sont rendus visibles ? Sans cette exception, un émoji composé
  (`U+1F468 U+200D U+1F4BB`), un mot persan ou un texte copié du Web avec césures s'affichent
  avec des signes de remplacement au milieu. Coût : un U+200C ou un U+200D invisible reste dans
  le texte montré et part avec « Copier » ; ils ne changent pas le sens d'écriture et ne cachent
  pas de texte (ce que font les caractères d'étiquette, eux rendus visibles). Recommandation :
  **oui**. Cette exception ne vaut que pour l'affichage : la liste de `name.rs`, qui sert aux
  noms de fichiers, ne change pas.

## Alternatives écartées

- **Ouvrir le lien dès la réception** : contraire à la demande (« jamais sans geste ») et à
  `DOSSIER.md` l. 17.
- **Fichier `.url` (raccourci Internet de Windows)** : s'ouvre d'un double clic sous Windows, mais
  un Android 0.3.2 ou un iPhone 0.3.2 recevrait un fichier qu'il ne sait pas ouvrir ; l'exigence de
  repli sur un fichier texte tomberait.
- **Détecter les adresses au milieu d'un texte** : surface d'erreur plus grande (ponctuation
  finale, parenthèses, adresses multiples) ; à reconsidérer après usage (S1).

## Conséquences

**Ne change pas** : manifeste, transport, émission, identité, reprise, vecteurs existants,
empreintes de référence hors l'entrée `formats/abi-jni` (fonction JNI ajoutée par la réalisation
Android, écart attendu) ; aucun identifiant attribué.

**Points faibles connus** : la reconnaissance repose sur une heuristique de contenu (un `.txt` qui
contient une adresse est proposé comme lien) ; un texte d'accompagnement autour de l'adresse fait
perdre le bouton d'ouverture (S1) ; les adresses non ASCII ne sont pas proposées à l'ouverture
(S2) ; le domaine enregistrable n'est pas mis en avant (`banque.example.autre.example` passe) ;
seule l'application Android émet aujourd'hui des textes.

**Travaux ouverts** : `IND-I2-20` (réalisation après réponse aux questions) ; `IND-I5-01`
(la règle de reconnaissance est informative, non normative : elle décrit un comportement de
récepteur, pas un format) ; ADR 0016 § 7, extension `0x0002`, inchangée.

## Réalisation du cœur commun (2026-12-18)

Premier lot de code. En attendant la réponse du propriétaire à Q1 et Q2, la règle applique les
réponses recommandées (`http` et `https` seuls ; le fichier `.txt` reste livré, rien n'est
retiré). Aucune application ne s'en sert encore.

- Règle : `classify_delivered` (`crates/rx/src/delivered.rs`, crate `vq-rx`, couche 2 de la
  réception, sans entrée ni sortie, compilée aussi sans features pour WebAssembly), réexportée par
  la façade sous `vorqalux_rx::delivered`. Elle rend `Delivered::File`, `Delivered::Text` (texte,
  marque d'ordre des octets retirée) ou `Delivered::Link` (adresse et hôte). `parse_link` est le
  point 2 seul, à rappeler avant toute ouverture ; `display_text` est le rendu d'affichage ;
  `Delivered::to_json` donne une forme JSON courte commune aux futures liaisons.
  `is_invisible_format` de `crates/content/src/name.rs` (noms de fichiers) est rendue publique et
  inchangée ; l'affichage a sa propre table, plus large (catégorie Cf, Unicode 16.0), qui la
  contient (essai `display_covers_name_list`).
- Vecteurs : `crates/rx/tests/contenu_livre/vecteurs.json` (124 cas de classification, 19
  d'affichage, écrits à la main) et `corpus.json` (400 cas engendrés par `genere_corpus.py`, dont
  les attendus viennent de l'oracle, et les plages de caractères cachés à l'affichage tirées de
  la table épinglée de l'oracle, version Unicode écrite dans le fichier), relus par l'essai
  `crates/rx/tests/contenu_livre.rs` et par l'oracle Python indépendant
  `crates/rx/tests/contenu_livre/oracle.py --check`, lancé par `tools/ci.sh`. L'oracle ne dépend
  pas de la version du Python qui le lance : il ne confronte sa table à `unicodedata` que si les
  versions d'Unicode sont égales, et sinon le dit sans échouer. Ils restent hors des vecteurs
  figés recensés par `tools/empreintes_reference.py` (seuils révisables, précisions ci-dessous à
  confirmer) : les y faire entrer changerait l'entrée `formats/vecteurs-figes` du relevé de
  référence ; à faire avec l'archivage d'une nouvelle référence.
- Liaisons : interface C, JNI et module WebAssembly non exposés dans ce lot (changement de version
  d'ABI qui touche d'autres piles) ; l'application Windows peut appeler la fonction directement.
- Consigne pour l'écran Windows : ouvrir un lien par `ShellExecuteW` (verbe `open`) sur la seule
  chaîne rendue par `parse_link`, appelé dans le gestionnaire du bouton, jamais par un
  interpréteur de commandes (`cmd /c start`, où `&` enchaîne une commande et `%VAR%` est
  développé ; la règle admet ces caractères, conformes à la RFC 3986) ni avec
  `SEE_MASK_DOENVSUBST`.

Précisions apportées par la réalisation, à confirmer ou corriger à la relecture :

1. le schéma de l'adresse rendue est ramené en minuscules (`HTTP://` devient `http://`) ; le reste
   est inchangé ; c'est cette adresse qui est montrée et ouverte ;
2. la borne de 64 Kio porte sur le fichier, marque d'ordre des octets comprise ;
3. un fichier `.txt` vide, ou fait de blancs seuls, est un `Texte` (application littérale) ;
4. à l'affichage, un retour chariot suivi d'un saut de ligne (fin de ligne CRLF) est gardé, un
   retour chariot seul est remplacé ; le signe de remplacement est U+FFFD ;
5. « blancs ASCII » : espace, tabulation, saut de ligne, saut de page, retour chariot (pas la
   tabulation verticale) ;
6. port : 1 à 5 chiffres, de 1 à 65 535 ; `:` sans chiffre et port 0 refusés ; zéros de tête
   admis par choix (`:00080` vaut 80) ;
7. le chemin, la requête et le fragment suivent la grammaire de la RFC 3986, pas seulement son
   jeu de caractères : `%` suivi de deux chiffres hexadécimaux, un seul `#`, ni `[` ni `]` hors
   de l'hôte ;
8. IPv6 : formes de la RFC 4291, IPv4 finale canonique, sans identifiant de zone ; plages qui
   cachent une IPv4 refusées (point 2 de la règle) ;
9. les caractères rendus visibles sont les caractères de contrôle (Cc) et de format (Cf, table
   Unicode 16.0 embarquée, plus toute la plage U+E0000 à U+E007F), sauf U+200C, U+200D et U+00AD
   (Q3) ; U+2028, U+2029 et les sélecteurs de variante (ni Cc ni Cf) restent tels quels ;
10. le nom est comparé tel qu'il est donné (le nom assaini du fichier livré), sans nouvel
    assainissement ;
11. hôte nommé (après relecture adverse) : refusés comme lien, libellé vide, point initial,
    libellé qui commence ou finit par un tiret, libellé de plus de 63 octets, hôte de plus de
    253 octets ; gardés par choix, libellés `xn--` non vérifiés (l'hôte est montré tel quel,
    et depuis le 2026-12-22 en minuscules ASCII, précision 14 ; aucune conversion n'est faite ; un Punycode invalide mène à une page d'erreur du navigateur)
    et `0.0.0.0` en forme canonique ;
12. préfixes IPv6 de traduction (arbitrage du pilote du 2026-12-19) : NAT64 (`64:ff9b::/96`),
    6to4 (`2002::/16`) et Teredo (`2001::/32`) restent des liens. Le refus de la règle vise les
    formes où le système se connecte en réalité à une IPv4 que l'adresse affichée cache (IPv4
    projetée et IPv4 compatible, traitées par la pile locale) ; ces trois préfixes sont de vraies
    adresses IPv6 routées, traduites par une infrastructure tierce, l'hôte affiché est bien celui
    que le système contacte, et la règle ne refuse de toute façon pas les adresses locales
    écrites en clair ;
13. limite connue : la table des caractères de format de l'affichage est figée à Unicode 16.0.0
    (relevé de `unicodedata` sous Python 3.14 ; U+13439 à U+1343F, de format depuis Unicode 15,
    y sont) ; un caractère de format ajouté par une version plus récente n'est pas rendu visible
    tant que la table n'est pas mise à jour, ensemble dans le code Rust, l'oracle (`CF_PLAGES`,
    `UNICODE_EPINGLE`) et le corpus (champ `unicode`) ;
14. hôte montré en minuscules (2026-12-22, relecture adverse de l'écran Windows) : l'hôte rendu à
    côté de l'adresse (`Link::host`, champ `host` du JSON `vorqalux-delivered-1`), celui qui
    s'affiche seul sur sa ligne, est ramené en minuscules ASCII par une seule fonction du cœur
    (`display_host`). Raison : `www.exampIe.com`, avec un I majuscule, se lit `www.example.com`
    dans une police proportionnelle, alors que le nom contacté est `www.exampie.com` (un nom
    d'hôte ne dépend pas de la casse). L'adresse complète, montrée, copiée et ouverte, garde la
    casse reçue, à l'octet près (schéma excepté, précision 1). La classification ne change pour
    aucun contenu. Vaut aussi pour les chiffres hexadécimaux d'une IPv6 et pour `XN--`. Un hôte
    qui contient un caractère hors ASCII n'est toujours pas un lien (point 2 de la règle) ;
    `display_host` laisse un tel caractère tel quel. Avant d'ouvrir, l'adresse rendue doit
    toujours être identique à l'adresse montrée ; l'hôte montré est comparé à l'hôte rendu après
    passage par la même fonction. Limite qui reste : des lettres ou suites de lettres minuscules
    qui se ressemblent (`rn` et `m`, `l` et le chiffre 1) ne sont pas distinguées par cette ligne.
    Vecteurs : 6 cas ajoutés (130 de classification) et un modifié ; corpus : 400 cas, mêmes
    entrées, 19 hôtes attendus en minuscules. Une application déjà publiée garde l'affichage de la
    bibliothèque qu'elle embarque : l'application Android le prendra avec sa prochaine version
    (bibliothèques natives à reconstruire).

## Réalisation de l'écran Android (2026-12-20)

Deuxième lot de code, branche `lot/0019-android` (au-dessus du cœur). L'émission ne change pas.

- Pont : fonction JNI `nativeClassifyDelivered(name: String, bytes: ByteArray): String`
  (`crates/ffi/src/jni_api.rs`, contrat en Rust pur `crates/ffi/src/delivered.rs`), sans poignée,
  qui rend `Delivered::to_json` ; elle ne copie que les 65 537 premiers octets du tableau (borne du
  cœur plus un : au-delà, le cœur répond lui-même « fichier »). Nom ou tableau nul :
  `IllegalArgumentException [INVALID_ARGUMENT]`. Version mineure de l'interface JNI : 5 vers 6
  (`ABI_MINOR` du runtime) ; `NativeCore.ABI_MINOR` de l'application reste 2, car elle se passe de
  la fonction si elle manque (le fichier est alors montré comme un fichier).
- Moment et source des octets : à la fin de la réception, juste après la vérification du SHA-256
  relu (`FastViewModel.onComplete`), l'application lit le début du fichier final de la session
  privée et le passe au cœur, avant toute copie dans Téléchargements et avant toute suppression de
  la session. Choix : un seul chemin pour toutes les versions d'Android ; sous Android 8 et 9, le
  texte ou le lien s'affiche donc depuis la session privée, avant « Enregistrer » (§ 2), sans
  autorisation de stockage ; sous Android 10 et plus, la classification ne dépend pas de la réussite
  de la copie. Lire les octets dans l'application plutôt que dans le runtime laisse le runtime et
  ses sorties inchangés.
- Écran de fin : « Texte reçu » (rendu `display` du cœur dans une zone défilante en lecture seule,
  « Copier » et « Partager » qui portent le texte reçu tel quel) ; « Lien reçu » (« Site », puis
  l'hôte seul sur sa ligne, « Adresse complète », puis l'adresse rendue par le cœur, « Vérifiez
  l'adresse avant d'ouvrir le lien. », « Ouvrir le lien » et « Copier l'adresse »). « Ouvrir le
  lien » rappelle le cœur dans le gestionnaire du bouton sur l'adresse montrée et n'ouvre, par
  `ACTION_VIEW` catégorie `BROWSABLE` sans composant imposé, que l'`url` rendue, et seulement si
  elle est identique à l'adresse montrée et si l'hôte rendu est identique à l'hôte montré ; sinon
  « Ce lien ne peut pas être ouvert. ». « Partager » n'offre pas VORQALUX parmi les cibles
  (`EXTRA_EXCLUDE_COMPONENTS`). « Copié » et les messages d'échec sont annoncés à la lecture
  d'écran (région vivante polie). Le fichier reste enregistré comme d'habitude (Q2) : sous
  Android 10 et plus, une ligne le dit (« Une copie est aussi enregistrée dans Téléchargements :
  « nom ». ») ; sous Android 8 et 9 et en repli, « Enregistrer » reste proposé. Aucun expéditeur
  nommé, aucune vue Web, aucun aperçu, aucune requête réseau ; l'application n'a toujours pas la
  permission `INTERNET` (contrôle `checkDebugApkPolicy`).
- Textes : en français seulement, comme tout le parcours de l'application Android aujourd'hui
  (anglais non fait, `IND-I2-03`).
- Règle d'écran, borne d'affichage d'un texte : au plus 8 192 caractères (unités UTF-16, sans
  couper une paire de substitution) du rendu `display` sont MONTRÉS ; au-delà, l'écran montre ce
  début et la phrase « Le texte est long : seul le début est affiché. « Copier » et « Partager »
  prennent le texte entier. » ; « Copier » et « Partager » portent toujours le texte reçu entier.
  Mesure du 2026-12-20 (émulateur Android 15 x86_64, 2 Gio, APK de débogage, aperçu de débogage,
  maximum sur 8 s de `dumpsys meminfo` : tas natif / PSS total, en Kio) : 64 Kio de `a` sans
  espace, sans borne 286 180 / 353 136, borne 16 384 : 29 620 / 96 413, borne 8 192 :
  15 076 / 81 695, borne 4 096 : 11 528 / 78 079 ; 64 Kio d'émojis, sans borne 84 855 / 153 304,
  borne 8 192 : 15 463 / 83 380 ; 64 Kio de japonais, sans borne 13 390 / 82 248, borne 8 192 :
  11 014 / 79 976. Le pire cas mesuré avec la borne retenue tient en 16 Mio de tas natif (cible :
  moins de 64 Mio) ; non mesuré sur téléphone ni sous Android 8 et 9.
- Règle d'écran, pour tous les écrans : un texte vide, ou fait seulement de blancs (catégories
  Unicode Zs, Zl et Zp, et U+0009 à U+000D, U+001C à U+001F) et des trois caractères de format
  que le rendu garde (U+200C, U+200D, U+00AD), n'a rien à montrer : il est présenté comme un
  fichier ordinaire (écran de fin habituel). La précision 3 (un tel fichier est un `Texte` pour
  le cœur) ne change pas : la règle est d'affichage.
- Garde « seulement après vérification » : en deux endroits, essayés tous deux en JVM. Le modèle
  ne lit et ne classe le fichier que si le SHA-256 relu est égal au manifeste
  (`DeliveredContent.forFinal`) ; l'écran ne montre texte ou lien que pour l'étape « reçu », un
  fichier final connu et ce même verdict (`DoneContent.of`).
- Critère 4 (« aucune intention à la livraison ») : les effets du système (presse-papiers,
  partage, ouverture) sont injectés dans l'écran (`DeliveredGestures`) et appelés seulement par
  `DeliveredTap.perform`, lui-même appelé seulement dans des `onClick` ; essais JVM des gestes
  avec des effets espions (rien avant, exactement un appel après chaque geste) et garde lexicale
  (aucun effet de composition dans le fichier de l'écran). Essai d'interface sur émulateur par
  l'aperçu de débogage (`apps/android/tools/test_delivered_preview.py` : rien avant le toucher,
  un seul geste après, `BROWSABLE` dans le journal du système). Il n'existe PAS d'essai
  d'interface de l'écran de fin de la réception réelle (`DonePage`) : les bibliothèques d'essai
  Compose (Robolectric, `androidx.test`) ne sont pas dans le cache hors ligne et n'ont pas été
  téléchargées ; ce volet du critère 4 reste NOT RUN.
- Sur émulateur, aucune réception optique n'est possible : l'aperçu de débogage
  `DeliveredPreviewActivity` (construction de débogage seulement, absente de l'APK de publication)
  fait passer un contenu donné par adb par la vraie bibliothèque native et montre le même haut
  d'écran.

## Réalisation de l'écran Windows (2026-12-22)

Troisième lot de code, branche `lot/0019-windows` (au-dessus de `main` `a161265`), application
Windows `apps/desktop` (version 0.3.1 inchangée, rien de publié ; note du 2026-12-23 : publié avec
Windows 0.3.2). L'émission ne change pas ;
les signatures de l'interface C et du JNI ne changent pas, le module WebAssembly non plus
(l'application appelle la façade `vorqalux_rx::delivered` directement). Une valeur change, depuis
la relecture adverse (précision 14) : le champ `host` du JSON `vorqalux-delivered-1`, rendu par
`vqrx_classify_delivered` et par `nativeClassifyDelivered`, est en minuscules ASCII. L'interface C
qui le porte (ABI 3.1) n'est pas publiée. (Précision du 2026-12-23 : aucun binaire ne l'est, mais ses
sources ont porté les deux formes sous ce même numéro ; l'ABI C 3.2 et l'interface JNI 2.7 sont les
premiers numéros qui garantissent les minuscules, ADR 0018.) L'application Android 0.3.4, publiée, garde l'ancien
affichage (hôte dans la casse reçue) jusqu'à une version aux bibliothèques natives reconstruites. (Note du 2026-12-24 : c'est fait avec Android 0.3.5, en
ligne sur Google Play depuis le 2026-12-23, qui montre l'hôte en minuscules. Note du 2026-12-25 : l'ABI C
3.2 est dans l'application iPhone 0.3.3, en ligne sur l'App Store depuis le 2026-12-24.)

- Moment et source des octets : à la fin de la réception, dans le fil de réception (pas celui de
  l'interface), pour un fichier livré CONFORME seulement (SHA-256 relu sur la copie égal au
  manifeste, et au SHA-256 attendu s'il est donné : mêmes conditions que l'écran « Fichier
  reçu »). La copie livrée (`Téléchargements\VORQALUX`) est relue en entier, 64 Kio + 1 octet au
  plus (au-delà : fichier, sans lecture), ouverte sans partage en écriture ; son SHA-256 est
  recalculé pendant que ce verrou tient et comparé au manifeste ; seuls ces octets-là vont à
  `classify_delivered`. Une autre application qui tient le fichier ouvert en écriture fait échouer
  l'ouverture : fichier. Le verrou refuse aussi la suppression et le renommage, du début de la
  lecture à la fin du calcul : le fichier ouvert ne peut pas être remplacé entre les deux là où le
  système honore ce verrou (essai :
  écriture, suppression, renommage du fichier ou de son dossier, autre fichier mis à sa place).
  Correction (IND-I2-40, publiée avec Windows 0.3.3) : l'empreinte était calculée par une seconde ouverture du
  chemin. Le verrou tient le fichier, pas le chemin. À cet instant, l'empreinte pouvait donc être
  celle d'un autre fichier que les octets montrés, dans deux cas : un dossier du chemin est une
  jonction ou un lien, redirigé par un programme du poste, ou par un autre compte qui peut écrire
  dans un dossier parent partagé ; ou l'utilisateur a choisi un dossier de réception sur un serveur
  de fichiers qui n'honore pas le verrou, et un autre compte, ou le serveur lui-même, change le
  fichier, sans jonction. Dans un dossier partagé du même poste, le verrou tient. Gravité faible :
  il faut viser cet instant, rien ne s'ouvre sans clic, et l'adresse montrée est celle qu'un clic
  ouvre. Premier cas reproduit par un essai sur le code de la 0.3.2, avec une jonction
  (`received::tests::a_path_redirected_between_reading_and_hashing_is_never_classified`) ; second cas
  imité à la relecture par une ouverture qui n'exclut personne ; aucun vrai partage réseau essayé.
  Elle est désormais calculée sur les octets lus, en mémoire ; le verrou reste. Nom examiné : le nom assaini du manifeste, pas celui de la copie (champ
  `safe_name` ajouté à `vq_webcam_rx::rx::Delivered` ; cet ajout ne change pas les sorties de la
  ligne de commande). La copie d'un second `partage.txt` s'appelle `partage (1).txt` depuis
  `IND-I2-31` (2026-12-22 ; `partage.txt.1` avant) : ce changement-là se voit dans les sorties de la
  ligne de commande (CHANGELOG).
- Écran de fin du parcours simple : « Texte reçu » (au plus 8 192 unités UTF-16 du rendu
  `display_text` montrées, sans couper un caractère, dans un cadre défilant non sélectionnable ;
  au-delà, « Le texte est long : seul le début est affiché. « Copier » prend le texte entier. » ;
  bouton « Copier », qui copie le texte reçu tel quel) ; « Lien reçu » (« Site », l'hôte seul sur
  sa ligne, « Adresse complète », l'adresse rendue par le cœur en chasse fixe, entière,
  « Vérifiez l'adresse avant d'ouvrir le lien. », « Ouvrir le lien » et « Copier l'adresse »).
  Puis « Une copie est aussi enregistrée : « nom ». », le dossier, « Ouvrir le dossier » et
  « Terminer ». Texte vide ou blanc : écran d'un fichier (même règle d'écran qu'Android).
  Les outils experts gardent leur écran de fin.
- Écart à la section 2 : pas de « Partager » sous Windows (aucune feuille de partage dans les
  dépendances de l'application ; l'Explorateur garde le fichier). Textes en français seulement,
  comme toute l'application Windows.
- Ouverture : « Ouvrir le lien » rappelle `parse_link` dans le gestionnaire du clic, sur
  l'adresse montrée ; l'adresse rendue n'est passée au système que si elle est identique à
  l'adresse montrée et son hôte à l'hôte montré (type `CheckedUrl`, qui ne se construit pas
  autrement ; hôtes comparés en minuscules, précision 14). Le système reçoit l'adresse par `ShellExecuteW`, verbe `open`, l'adresse comme seul
  fichier, paramètres et dossier nuls, sans interpréteur de commandes ni substitution de
  variables ; une garde de frontière (`launchable_web_address`) refuse en plus toute chaîne qui ne
  commence pas par `http://` ou `https://` ou qui contient un blanc, un caractère de contrôle, un
  caractère hors ASCII ou un guillemet droit. L'adresse rendue par le cœur ne contient ni blanc ni
  guillemet : le navigateur la reçoit comme un seul argument. Le presse-papiers est écrit par
  `SetClipboardData` (`CF_UNICODETEXT`, propriétaire : la fenêtre de l'application). Ce format
  s'arrête au premier U+0000 : un texte reçu qui en contient un (il est bien classé `Texte`) n'est
  pas copié du tout et l'écran dit « La copie n'a pas pu se faire. », jamais « Copié » pour un
  texte coupé ; le fichier enregistré garde le contenu entier. Le bloc de mémoire est prêt avant
  l'ouverture du presse-papiers : un manque de mémoire ne vide pas ce qui s'y trouvait.
- Gestes (2026-12-22, après relecture adverse) : un clic, ou un appui sur Entrée ou Espace quand
  l'utilisateur a mis le focus sur le bouton (aucun bouton ne le prend de lui-même). Une touche
  maintenue compte pour un seul appui, et un même bouton n'agit de nouveau qu'une seconde après la
  fin du geste précédent, retour de l'appel au système compris (double clic : un seul onglet, même
  si le navigateur est long à démarrer). Pendant la demi-seconde qui suit l'apparition de
  l'écran, « Copier », « Copier l'adresse » et « Ouvrir le lien » sont inactifs : un second clic
  destiné à « Recevoir » ne remplace pas le presse-papiers.
- Échec d'ouverture (2026-12-22) : « Le lien n'a pas pu être ouvert. » (en anglais, pour une version
  à venir : « The link could not be opened. »). Le système rend un échec pour bien d'autres raisons
  que l'absence de navigateur (accès refusé, règle d'entreprise) : le message n'en affirme aucune.
- Rien sans geste : presse-papiers et navigateur injectés (`received::Gestures`) et appelés
  seulement par `received::perform`, lui-même appelé seulement sous `clicked()` ; dans une
  construction d'essai, les effets réels paniquent. Essais (sans fenêtre ni GPU, gestes espions) :
  rien avant le clic sur plusieurs images, un appel par geste (souris, touche maintenue, double
  clic, délai d'apparition, à l'horloge de l'essai) ; ligne « Site » égale à l'hôte seul et
  « Adresse complète » égale à l'adresse reçue, jusqu'à 2 048 octets ; adresses forgées jamais
  lancées ;
  fichier non conforme jamais montré comme texte ou lien ; bout en bout sur un jeu de la caméra
  synthétique (`lien.txt` reconnu, copie identique octet pour octet, rien ouvert à la fin, un seul
  lancement au clic, second envoi `lien (1).txt` et troisième
  `lien (2).txt` reconnus) ; tous les contenus des vecteurs du cœur,
  montrés comme liens forgés : seule une adresse que le cœur rend identique, avec son hôte,
  atteint la fabrique de l'appel (`win32::shell_open_request` : verbe `open` et adresse, sans
  champ pour les paramètres ni le dossier) ; garde lexicale ; mutations, voir le compte rendu
  du lot. Exécutable : mêmes DLL importées qu'avant le lot ; sorties de `vq-webcam-rx`
  (console, bilan, journal, trace) identiques hors champs d'horloge.
- Images de l'écran (texte court, texte long, caractères cachés, lien, lien long, échec
  d'ouverture, fichier ordinaire) : rendu réel egui sur wgpu dans une texture hors écran, essai
  ignoré par défaut `gui::tests::end_screens_render_to_png` (`VQ_ECRAN_FIN_DIR`).
- Limite vue sur les images : les polices de l'application (Ubuntu-Light, Hack) n'ont ni U+FFFD ni
  émojis : le signe de remplacement et les émojis s'affichent comme un carré (visible, mais pas
  le losange attendu).
- Séance physique du 2026-12-22 avec le propriétaire (exécutable de `main` `885416a`, vrai
  téléphone, webcam du portable) : un lien et un texte reçus et montrés comme tels ; « Copier
  l'adresse » a mis l'adresse dans le presse-papiers réel (collée, identique) ; « Ouvrir le lien »
  a ouvert le navigateur réel ; une exécution de chaque. Constat : la confirmation « Copié »,
  petite ligne verte sous le bouton, n'a pas été vue sur un écran 3200 × 2000.
- Confirmation de la copie (2026-12-22, après ce constat ; pas encore revue sur l'écran réel) : le
  bouton de copie dit lui-même « Copié » sur fond vert clair pendant 2 s, comptées depuis la fin du
  geste, puis reprend son libellé ; même taille, rien d'autre ne bouge ; la ligne sous le bouton
  disparaît. Pas de coche : les polices de l'application n'ont pas U+2714 (carré vide sur l'image).
  « Ouvrir le lien » n'efface plus la confirmation d'une copie qui précède (il l'effaçait aussitôt).
  Un échec se dit dans un bandeau plein, aussi gros que « Copié », jusqu'au geste suivant. Rien de
  plus pour un lien ouvert : le navigateur qui s'ouvre est la confirmation. Gestes inchangés.
- NOT RUN : double clic réel sur « Ouvrir le lien » ; ouverture navigateur fermé ; nouvelle
  confirmation sur l'écran réel ; lecture d'écran (le libellé « Copié » est bien celui du bouton
  dans l'arbre d'accessibilité d'egui, mais l'application ne relie pas cet arbre à Windows).

## Gestes sous macOS (2026-12-24, IND-I2-46)

L'application de bureau pour macOS (0.3.4) ne reçoit pas encore par la caméra ; elle réalise les mêmes gestes : copie par
`NSPasteboard`, où un texte qui contient U+0000 est refusé comme sous Windows, et ouverture par
`/usr/bin/open`, sans interpréteur de commandes, avec l'adresse que rend `shell_open_request`. La copie a
été essayée sur un presse-papiers privé et la commande d'ouverture contrôlée sans être lancée ; aucun de ces
gestes n'a été vu à l'écran.

## Gestes sous Linux (2026-12-24, IND-I2-44)

L'application de bureau pour Linux, livrée à partir de la 0.3.4, réalise les mêmes gestes, jamais vus sur un vrai
bureau.

- Copie : par `wl-copy` (session Wayland), sinon `xclip`, sinon `xsel`, s'il est présent. L'application refuse
  un texte qui contient U+0000 avant de lancer quoi que ce soit, donne le texte par l'entrée standard, jamais
  en argument, puis le relit ; « Copié » n'est dit que si le texte entier en revient, octet pour octet. Une
  seule lecture avec `wl-paste`, dont chaque lancement ouvre un instant une fenêtre sur certains bureaux ;
  plusieurs au besoin avec `xclip` et `xsel`. La copie se fait sur le fil de l'interface : la fenêtre est
  figée jusqu'à la réponse, 2 s au plus sur un vrai échec. Aucun outil : la copie est refusée et l'écran dit
  lequel installer. Ces outils gardent eux-mêmes le texte dans un processus à part, qui reste après la
  fermeture de l'application. Après un échec dit, un texte peut être resté dans le presse-papiers. `wl-copy`
  écrit un instant le texte dans un fichier temporaire. Règles essayées avec des programmes sans effet ; ces
  outils n'ont jamais été lancés.
- Ouverture : `xdg-open`, sinon `gio open`, avec l'adresse que rend `shell_open_request` pour seule donnée,
  sans que l'application passe par un interpréteur de commandes ; réponse lue pendant 2 s au plus. Commandes
  contrôlées sans être lancées.
- Écart voulu : sous Linux seulement, l'écran dit la cause de l'échec sous le message (outil absent, aucune
  application pour ce lien, texte relu différent), parce que l'application la connaît. Sous Windows et macOS, le
  message n'en affirme toujours aucune.
- Vu le 2026-12-27 dans un écran virtuel, avec un jeu simulé et une construction d'essai qui ne diffère de
  l'application que par une case non verrouillée (IND-I2-45) : texte et adresse copiés par `xclip`, puis par
  `xsel`, et recollés à l'octet près, aussi après la fermeture de l'application avec `xclip` ; adresse et
  dossier reçus par un faux `xdg-open` en un seul argument ; refus affichés sans outil de copie et sans
  application pour le lien. `wl-copy`, `gio` et un vrai navigateur : NOT RUN.

## Réalisation de l'écran iPhone (2026-12-23, IND-I2-38)

En ligne sur l'App Store depuis le 2026-12-24, dans la version 0.3.3. La reconnaissance est celle du cœur, par
l'interface C (`vqrx_classify_delivered`, ABI 3.2) : l'application n'a pas de règle à elle. « Texte reçu »
(« Copier », « Partager ») ou « Lien reçu » (site seul en minuscules, adresse entière, « Ouvrir le lien »,
« Copier l'adresse »), avec les mots de l'application Android ; l'adresse repasse par le cœur dans le geste, et
rien n'est copié, partagé ni ouvert sans un appui. Le fichier reste enregistré dans Fichiers. Un lien reçu du
site a été essayé par le propriétaire sur son iPhone le 2026-12-24 (TestFlight, build 4). NOT RUN : essais
XCTest. Détail : `apps/ios/README.md`.

## Réalisation du récepteur Web (2026-12-23)

Prototype non publié (`web/receiver`, `crates/web-rx`, `IND-I3-11`) ; essayé sous Node et dans Chrome sans
tête avec une fausse caméra (TEST), sur aucun appareil.

- Export `vq_rx_classify_delivered` (interface du module 2) : sans argument, il relit le fichier publié de la
  session, revérifie son SHA-256 et rend le JSON `vorqalux-delivered-1` de `classify_delivered`. Aucun
  autre contenu ne peut lui être soumis.
- Écran de fin : « Texte reçu » (rendu du cœur, 8 192 unités UTF-16 au plus, « Copier ») ou « Lien reçu »
  (hôte seul, adresse entière, « Ouvrir le lien », « Copier l'adresse »), par `textContent`. « Ouvrir le
  lien » est un bouton ; l'élément `<a target="_blank" rel="noopener noreferrer">` n'est créé que dans le
  clic, puis retiré : la relecture adverse a vu Chrome se connecter au site d'un lien posé d'avance dès
  l'appui, sans que le lien soit ouvert. Dans le clic, l'adresse et l'hôte affichés sont comparés à
  ceux du cœur, et une seconde barrière refuse tout ce qui n'est pas une adresse `http` ou `https` vers
  l'hôte affiché ; pas de nouvel appel au module (il vit dans un Worker, hors de portée d'un geste
  synchrone).
- Pas de « Partager » (comme sous Windows). Un onglet refusé par le navigateur est invisible à la page.
- Détail et contrôles : `web/receiver/README.md` § 3 et § 6.
