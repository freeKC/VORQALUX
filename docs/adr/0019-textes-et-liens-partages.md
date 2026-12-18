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
- Empreintes de référence (`tools/empreintes_reference.py`) : inchangées, aucune sortie
  d'émission ne change ; la règle n'agit qu'après livraison.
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
     crochets), un port facultatif, et ne contient **pas** de partie utilisateur (`@` avant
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
  tabulation, et les caractères invisibles ou de sens d'écriture (liste de `name.rs` l. 25-38, dont
  U+202E), sont rendus visibles à l'affichage par un signe de remplacement ; « Copier » copie le
  texte reçu tel quel. Rien n'est copié dans le presse-papiers sans geste.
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
| Adresse trompeuse (partie utilisateur, caractères invisibles ou de sens d'écriture, homographes) | partie utilisateur refusée ; adresse ASCII seulement (un domaine international ne s'affiche qu'en forme `xn--`, ou reste un texte) ; hôte affiché seul sur sa ligne ; limite connue : `banque.example.autre.example` n'est pas signalé (pas de liste des suffixes en v1) |
| Adresse IPv4 déguisée (`http://3232235777/`, `http://0x7f.1/`, `http://0177.0.0.1/`) vers le réseau local | seule la forme décimale pointée canonique est admise ; l'adresse s'affiche telle qu'elle sera ouverte |
| Écran voisin qui fait afficher une adresse de son choix (l'émetteur n'est pas identifié) | titre « Lien reçu », aucun nom d'expéditeur ni formule qui en suggère un ; ouverture sur un geste seulement |
| Taille | texte affiché borné à 64 Kio ; lien borné à 2 048 octets ; au-delà, simple fichier |
| Données hostiles dans le texte | lecture seule ; rien n'est interprété (ni HTML, ni Markdown, ni liens détectés au milieu du texte) |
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
   référence (parties émission et formats) ; le fichier `.txt` livré reste identique octet pour
   octet.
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

## Alternatives écartées

- **Ouvrir le lien dès la réception** : contraire à la demande (« jamais sans geste ») et à
  `DOSSIER.md` l. 17.
- **Fichier `.url` (raccourci Internet de Windows)** : s'ouvre d'un double clic sous Windows, mais
  un Android 0.3.2 ou un iPhone 0.3.2 recevrait un fichier qu'il ne sait pas ouvrir ; l'exigence de
  repli sur un fichier texte tomberait.
- **Détecter les adresses au milieu d'un texte** : surface d'erreur plus grande (ponctuation
  finale, parenthèses, adresses multiples) ; à reconsidérer après usage (S1).

## Conséquences

**Ne change pas** : manifeste, transport, émission, identité, reprise, empreintes de référence,
vecteurs existants ; aucun identifiant attribué.

**Points faibles connus** : la reconnaissance repose sur une heuristique de contenu (un `.txt` qui
contient une adresse est proposé comme lien) ; un texte d'accompagnement autour de l'adresse fait
perdre le bouton d'ouverture (S1) ; les adresses non ASCII ne sont pas proposées à l'ouverture
(S2) ; le domaine enregistrable n'est pas mis en avant (`banque.example.autre.example` passe) ;
seule l'application Android émet aujourd'hui des textes.

**Travaux ouverts** : `IND-I2-20` (réalisation après réponse aux questions) ; `IND-I5-01`
(la règle de reconnaissance est informative, non normative : elle décrit un comportement de
récepteur, pas un format) ; ADR 0016 § 7, extension `0x0002`, inchangée.
