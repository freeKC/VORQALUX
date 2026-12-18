# ADR 0021 : chiffrement optionnel par code, enveloppe age autour du lot, au-dessus du transport

Date : 2026-12-18 ; révisé le même jour après relecture adverse.

Statut : **proposé, à relire**. Rien n'est décidé tant que le propriétaire n'a pas répondu aux
questions de la section « Questions au propriétaire », en particulier sur le contrôle des
exportations et sur la révision de DEC-31. Ligne `IND-I2-19` de `docs/backlog.csv` (demande du
propriétaire du 2026-12-16 ; feuille de route : `docs/DIRECTIVE_2026-12-16_pilotage_site_cibles.md`
l. 71-72). Étude menée avec les ADR 0019 (textes et liens) et 0020 (plusieurs fichiers) ; elle
s'appuie sur le lot de l'ADR 0020 comme contenu intérieur.

Révision du 2026-12-18, après relecture adverse : la décision sur le contrôle des exportations est
demandée **avant toute fusion dans `main`** d'un code de chiffrement, puisque `main` est publié ;
l'ADR dit qu'il **propose de réviser DEC-31** et en quoi ; l'arbre de dépendances du paquet `age`
est relevé sur crates.io et comparé à une implémentation du seul destinataire scrypt ; facteur de
travail fixé ; ajouts sur le lieu du chiffré et du clair, les fuites du code sur l'appareil, l'envoi
étranger, la phrase publique et son contrôle.

Portée : un texte. **Aucun code, aucun format en service, aucun registre, aucun identifiant n'est
modifié ni attribué ; aucune bibliothèque n'est ajoutée.** Ce texte n'est pas un avis juridique.

## Contexte

Faits vérifiés au commit `846b75f` (lecture seule, rien compilé), sauf mention « supposition » ou
« mesure ». Les commits suivants de cette branche ne touchent que des textes.

Versions publiées, d'après `site/data/targets.json` et `CHANGELOG.md` (« Status on
2026-12-18 ») : Android 0.3.2 sur Google Play ; Windows 0.3.0 (installateur de la version
GitHub `windows-v0.3.0`) ; archive de l'émetteur Web 0.3.0 ; iPhone 0.3.2 soumis à Apple, non
approuvé, examiné avec les autres. Dans la suite, « récepteurs publiés » désigne Android 0.3.2 et
Windows 0.3.0, et « émetteurs publiés » Android 0.3.2, Windows 0.3.0 et Web 0.3.0.

### 1. Le protocole est en clair et le dit

1. « Un manifeste n'est pas une preuve d'identité de l'émetteur ; l'authentification/signature et
   le chiffrement sont extensions facultatives. V1 données en clair, aucune promesse de
   confidentialité. » (`docs/spec/DOSSIER.md` l. 121.)
2. Le manifeste V1 porte en clair la taille, le SHA-256 du contenu et le nom
   (`crates/wire/src/manifest.rs` l. 1-17). Quiconque filme l'écran reçoit tout ce que reçoit le
   destinataire : il n'y a ni appairage, ni canal retour, ni secret partagé (ADR 0014, contexte,
   point 7).
3. L'ADR 0016 § 7 réserve une extension critique « chiffrement à clé préétablie » (`0x0020`) d'un
   futur manifeste V2 : le cœur décrit le **chiffré** ; nom, taille et SHA-256 du clair sont
   chiffrés ; « aucune métadonnée en clair à côté » ; « même sel pour toute réémission du même
   chiffré (E8) » ; « bibliothèques auditées seulement » ; « contrôle des exportations :
   propriétaire avec un conseil (DEC-31) ».
4. **DEC-31** (`docs/product/INDUSTRIALIZATION_ROADMAP.md` l. 578) : « Mode chiffré à clé
   préétablie et signature à clé connue d'avance, sans négociation » ; options (a) « extensions
   réservées dans DEC-21, implémentation ensuite », (b) « implémentation immédiate », (c) ne rien
   décider ; retenue (a) ; décideurs : « équipe ; **propriétaire** avec un conseil pour le contrôle
   des exportations » ; échéance : « après DEC-21 ; au plus tôt I5 ».
5. Le récepteur ne publie un fichier qu'après la vérification de son SHA-256 et des preuves de
   chunks (`DOSSIER.md` l. 17 et l. 141) ; ces vérifications ne demandent aucun secret.

### 2. Le code de `main` est publié

- Le dépôt source est public depuis le 2026-12-06 (ADR 0014, contexte, point 6), sous la forme
  d'instantanés exportés de la révision privée par un outil rejouable
  (`docs/product/OPEN_SOURCE_STRATEGY.md` l. 49-52) ; les exports se suivent (commits « STATUS :
  publications 49 et 50 », `490b059`, et « publication 45 », `6e727c2`). Les chemins
  exclus de l'export public sont listés dans `docs/sdk/paths.json`
  (`excluded_from_public_export` : `STATUS.md`, `docs/product/*`, `docs/backlog.csv`,
  `docs/DIRECTIVE_*`, `releases/*` et quelques rapports) : **aucune crate n'y figure**.
- La feature `experimental` est **active par défaut en 0.x** (DEC-19,
  `INDUSTRIALIZATION_ROADMAP.md` l. 561 ; rappelé par l'ADR 0016 § 4 : elle « ne suffit pas » à
  garantir qu'un prototype reste hors des émissions par défaut).
- Conséquence : du code de chiffrement fusionné dans `main` est publié en source au prochain
  export, et une application construite avec les features par défaut l'embarque.

### 3. Bibliothèques et politique de dépendances

- `Cargo.lock` ne contient **aucune primitive de chiffrement** (ni AEAD, ni dérivation de clé à
  partir d'un mot de passe) ; on y trouve `sha2` 0.11.0, `getrandom` 0.4.3, `rand_core` 0.10.1 et
  `crc32fast` 1.5.6.
- Politique : « Aucune dépendance sans licence déclarée ; aucun copyleft obligatoire »
  (`docs/product/OPEN_SOURCE_STRATEGY.md` l. 334) ; licence du projet Apache-2.0 (DEC-06) ;
  `tools/third_party_notices.py` signale les licences à copyleft (l. 187). **Il n'existe pas de
  `deny.toml`** : `cargo-deny` est prévu (`docs/product/DISTRIBUTION_PLAN.md` l. 297), non
  configuré. `tools/check_deps.py` contrôle les couches (DEP-1 à DEP-5), pas les licences.
- **Paquet `age`**, relevé le 2026-12-18 sur l'API de crates.io (`/api/v1/crates/age`, puis
  `/age/0.13.0/dependencies`) : dernière version 0.13.0, publiée le 2026-12-01, licence « MIT OR
  Apache-2.0 », Rust 1.87 au moins. Seule feature par défaut : `legacy`. **24 dépendances
  normales obligatoires**, que retirer les features par défaut n'enlève pas : `age-core`, `base64`,
  `bech32`, `chacha20poly1305`, `cipher`, `cookie-factory`, `hkdf`, `hmac`, `hpke` (avec ML-KEM,
  courbes NIST et X25519), `i18n-embed` (feature `fluent-system`), `i18n-embed-fl`, `ml-kem`, `nom`,
  `p256`, `pin-project`, `rand`, `rust-embed`, `salsa20`, `scrypt` (sans features par défaut),
  `sha2` (0.11), `sha3`, `subtle`, `x25519-dalek`, `zeroize`. Licences de ces 24 (crates.io) :
  MIT ou Apache-2.0 au choix pour la plupart ; MIT seule pour `bech32`, `cookie-factory`,
  `i18n-embed`, `i18n-embed-fl`, `nom`, `rust-embed` ; BSD-3-Clause pour `subtle` et
  `x25519-dalek`. Second niveau relevé pour la pile d'internationalisation : `fluent`,
  `fluent-syntax`, `fluent-langneg`, `intl-memoizer`, `unic-langid`, `i18n-config`, des macros
  procédurales (`syn`, `quote`, `proc-macro2`, `proc-macro-error3`, `find-crate`, `strsim`), et pour
  `rust-embed` : `rust-embed-impl`, `rust-embed-utils`, `walkdir`. Licences du second niveau non
  relevées.
- **Primitives seules**, même source, mêmes versions que celles qu'emploie `age` 0.13.0 :
  `scrypt` 0.12.0 sans features par défaut (`cfg-if`, `pbkdf2`, `salsa20`, `sha2`) ;
  `chacha20poly1305` 0.11.0 (`aead`, `chacha20`, `cipher`, `poly1305`) ; `hkdf` 0.13.0 (`hmac`) ;
  `hmac` 0.13.0 (`digest`) ; `sha2` 0.11 (déjà présent) ; licences « MIT OR Apache-2.0 ».
- Documentation de `age` 0.13.0 (docs.rs, consultée le 2026-12-18) : `scrypt::Recipient::new`
  choisit le facteur de travail pour viser « about 1 second » sur l'appareil qui chiffre ;
  `set_work_factor(log_n)` le fixe. Côté déchiffrement, `scrypt::Identity` borne par défaut le
  facteur accepté à son estimation locale plus 4 ; `set_max_work_factor` le fixe.

### 4. Spécification age (c2sp.org/age, consultée le 2026-12-18)

« An scrypt stanza, if present, MUST be the only stanza in the header. » ; « The identity
implementation SHOULD apply an upper limit to the work factor. » ; charge en morceaux de 64 Kio,
nonce de 12 octets : compteur gros-boutiste sur 11 octets puis un octet de drapeau final ;
« Seeking relatively to the end of file MUST first decrypt and verify that the last chunk is a
valid final chunk. » Un jeu de vecteurs public existe (C2SP CCTV, dossier `age`), qui prévoit une
phrase de passe pour les entrées scrypt ; la présence de cas scrypt n'a pas été vérifiée.

### 5. Vocabulaire public

« on n'affirme jamais une propriété que le projet n'a pas (« chiffré », « sécurisé »,
« certifié ») » (`docs/DIRECTIVE_2026-12-16_pilotage_site_cibles.md` l. 75). Le contrôle du site
refuse « sécurisé », « inviolable », « confidentiel par nature » et toute phrase qui accole
SHA-256 à « confidentiel », « secret » ou « protégé » (`site/check.py` l. 779 et l. 791-792) ; il ne
refuse **pas** « chiffré ». Celui de la documentation des SDK refuse « transfert sécurisé »,
« canal sécurisé » et tout mot en « authentifi… » (`tools/check_sdk_docs.py` l. 120).

### 6. Distribution et réception sous Android

- L'application iPhone déclare `ITSAppUsesNonExemptEncryption` à `false`
  (`apps/ios/VORQALUX/Info.plist` l. 33-34).
- Android 10 et plus : dès qu'un fichier est vérifié, l'application le copie d'elle-même dans
  Téléchargements (`.../receiver/ui/FastViewModel.kt` l. 562-563), puis supprime la session privée
  une fois la copie vérifiée (`.../receiver/ui/ReceivedSave.kt` l. 19-22, chemins relatifs à
  `apps/android/app/src/main/java/com/vorqalux`). Android 8 et 9 : bouton « Enregistrer »
  (l. 13-18, l. 45).

### 7. Mesure de la fonction lente sur le PC du projet

MESURE du 2026-12-18 (Python 3.11.9, `hashlib.scrypt` d'OpenSSL 3.0.13, un fil, Intel Core
i9-13980HX, sur secteur, session ouverte) : scrypt avec r = 8, p = 1 prend 0,041 s pour N = 2^14,
0,166 s pour 2^16, 0,332 s pour 2^17, 0,647 à 0,656 s pour 2^18 (trois essais) et 1,304 s pour
2^19 ; mémoire 128 · r · N octets, soit 256 Mio pour 2^18. **Aucune mesure sur téléphone**.

### 8. Suppositions

- S1 : scrypt 2^18 prend entre 1 et 3 s sur le Galaxy S24+ et sur iPhone. À mesurer.
- S2 : le paquet `age`, avec ses 24 dépendances obligatoires, se construit pour Android, iOS,
  Windows et WebAssembly ; son poids dans les bibliothèques livrées est inconnu (rien construit).
- S3 : un navigateur de téléphone accorde 256 Mio de mémoire à un module WebAssembly. Non essayé.
- S4 : le déchiffrement par accès direct est **offert** par le paquet `age` : docs.rs, `age`
  0.13.0, `impl<R: Read + Seek> Seek for StreamReader<R>` (consulté le 2026-12-18). Reste
  supposé, faute de texte qui le dise : que la recherche depuis la fin vérifie d'abord le morceau
  final, comme l'exige la spécification (contexte § 4) ; à éprouver par un vecteur négatif.

## Modèle d'attaque

**L'attaquant** filme l'écran émetteur pendant tout ou partie de l'émission, avec une caméra au
moins aussi bonne que celle du destinataire. Il obtient donc le chiffré complet, son manifeste et
tout ce qui est affiché. Il connaît le logiciel (source publique), le format et les paramètres. Il
attaque **hors ligne, sans limite d'essais ni de durée**, avec des processeurs graphiques loués.
Il ne connaît pas le code et ne l'a pas vu. Il peut aussi afficher son propre envoi protégé devant
la caméra du destinataire (émetteur hostile).

**Hors du modèle** (le produit n'affirme rien à leur sujet) : code vu, entendu ou filmé ; logiciel
malveillant sur l'un des appareils ; appareil récepteur volé après la réception (les fichiers
déchiffrés y sont en clair) ; contrainte sur les personnes ; analyse du moment, de la durée et de
la taille de l'émission ; attaque par canal auxiliaire sur l'appareil ; ordinateur quantique.

**Ce qui découle du modèle** : aucune limite de tentatives côté récepteur ne protège, puisque
l'attaquant n'utilise pas le récepteur. Seuls comptent l'entropie du code et le coût de chaque
essai (fonction lente). Un code choisi par une personne a une entropie inconnue ; un code engendré
par l'application a une entropie connue. Le sel aléatoire de chaque envoi empêche d'amortir un
calcul sur plusieurs envois.

## Options

### Option A : enveloppe age, au-dessus du transport, autour du lot de l'ADR 0020

L'émetteur assemble le lot de l'ADR 0020 (même pour un seul fichier : le nom, et donc le type
déduit de son extension, voyagent ainsi à l'intérieur), le chiffre au format **age** v1 avec une
seule entrée « scrypt » (code engendré, facteur de travail fixe), écrit le résultat dans un fichier
privé, puis émet ce fichier comme n'importe quel fichier V1, sous un nom neutre et fixe (par exemple
`envoi-protege.age`). Le récepteur nouveau reconnaît l'enveloppe à son contenu, après vérification
du SHA-256, demande le code, déchiffre, puis applique la lecture stricte du lot (ADR 0020,
« Décision proposée », § 1).

- Récepteurs publiés (Android 0.3.2, Windows 0.3.0) et iPhone 0.3.2 face à un émetteur nouveau
  avec code : une question d'accord ordinaire (« envoi-protege.age », taille), puis un fichier
  `.age` qu'ils ne savent pas ouvrir ; on peut le déchiffrer sur un ordinateur avec les outils age
  (`age -d`, `rage -d`) et le code. Aucun refus, rien de lisible sans le code. L'émetteur prévient
  avant d'émettre que le destinataire a besoin d'une version récente.
- Récepteur nouveau face aux émetteurs publiés : aucun envoi protégé n'existe ; un fichier age
  quelconque est traité selon « Décision proposée », point 5.
- Identité et reprise : le manifeste est celui du fichier chiffré. Le chiffrement étant aléatoire
  (clé de fichier, sel, nonce), chaque chiffrement donne un objet neuf : l'émetteur chiffre **une
  fois** et réémet le même fichier pendant toute la séance (règle « même sel pour toute réémission
  du même chiffré » de l'ADR 0016 § 7). Deux appareils qui chiffrent le même fichier produisent deux
  objets : pas de reprise de l'un à l'autre.
- Réception dans le désordre et reprise : inchangées, le transport travaille sur le chiffré.
- Empreintes de référence : inchangées, sans code rien ne change.
- Support : une enveloppe au-dessus du transport, pas l'extension `0x0020` du manifeste V2 ; et une
  implémentation en I2, pas « au plus tôt I5 » : c'est une **révision de DEC-31** (question Q4).

### Option B : extension critique `0x0020` du manifeste V2, chiffrement par chunk de transport

Clé dérivée du code et d'un sel porté par l'extension ; chaque chunk de 256 Kio chiffré par un AEAD
dont le nonce dérive de l'index du chunk ; nom et taille du clair chiffrés dans l'extension.
Avantages : chaque chunk vérifié se déchiffre aussitôt ; aucun nom d'emprunt ; conforme à DEC-31
telle qu'elle est. Inconvénients : un récepteur publié refuse tout et ne reçoit rien ; manifeste V2
non émissible avant la spécification ; la composition (nonces par chunk, lien entre l'extension et
les chunks, marque du dernier chunk, chiffrement des métadonnées) serait **une construction propre
au projet**, sans spécification publiée ni outil tiers pour la vérifier.

### Option C : hybride, A maintenant, V2 plus tard

Quand le manifeste V2 sera normatif, le même fichier age pourra voyager sous un manifeste V2, avec
au plus une extension **ignorable** qui annonce « objet protégé par un code » ; l'extension
`0x0020` reste réservée pour un besoin qui la justifierait, avec sa propre étude.

### Deux voies pour réaliser l'option A

**Voie 1 : le paquet `age` tel quel.** Le projet appelle l'API (chiffrement par un destinataire
scrypt avec `set_work_factor(18)`, déchiffrement par une identité scrypt avec
`set_max_work_factor(18)`) et n'écrit aucun code cryptographique. Poids : 24 dépendances
obligatoires, dont X25519, ML-KEM, P-256, HPKE et SHA-3, inutiles ici, et une pile
d'internationalisation Fluent avec des macros procédurales et `rust-embed` (contexte § 3). Licences
toutes permissives d'après crates.io (MIT, Apache-2.0, BSD-3-Clause), compatibles avec la
politique ; second niveau à relever par `cargo-deny`. Effet sur la taille des bibliothèques Android,
iOS et WebAssembly : inconnu (S2).
- « Aucune cryptographie maison » : respectée à la lettre. Permis : choisir des paramètres que la
  spécification admet (facteur de travail fixe), analyser l'en-tête texte pour en vérifier la
  forme avant d'appeler la bibliothèque (une entrée, scrypt, facteur 18), ce qui n'est pas du
  chiffrement. Rien d'autre n'est à écrire.

**Voie 2 : le seul destinataire scrypt du format age, écrit sur les paquets de primitives.** Le
projet écrit l'en-tête (texte, base64 sans bourrage), le déballage de la clé de fichier (clé
scrypt sur l'étiquette et le sel, ChaCha20-Poly1305), le code d'authentification d'en-tête (HKDF
« header », HMAC-SHA-256, comparaison à temps constant fournie par `hmac`), la clé de charge (HKDF
sur le nonce, « payload ») et la construction STREAM (compteur, drapeau final, morceaux de 64 Kio),
sur `scrypt`, `chacha20poly1305`, `hkdf`, `hmac` et `sha2` (contexte § 3), les mêmes paquets et
versions que la voie 1 emploie. Poids : cinq paquets de primitives, `sha2` déjà présent.
- « Aucune cryptographie maison » : respectée quant aux primitives, **pas** quant à l'assemblage,
  que le projet écrit, même s'il suit une spécification publiée. Permis : reproduire exactement la
  spécification age, sans rien y ajouter ni retrancher. Interdit : tout écart (dérivation de nonce,
  étiquette, paramètre, mode, comparaison, optimisation qui change le sens), toute primitive
  écrite par le projet. Obligatoire : essais croisés dans les deux sens avec `age` (Go) et `rage`
  (Rust), vecteurs C2SP CCTV qui s'appliquent, vecteurs négatifs, fuzzing de l'analyse de
  l'en-tête, relecture adverse ; relecture extérieure recommandée.

**Recommandation : voie 1.** La règle du propriétaire est respectée sans interprétation, et le code
cryptographique reste celui d'une implémentation entretenue et relue. Le poids est accepté au
prototype et **mesuré** (taille de la bibliothèque Android arm64, de l'iPhone et du module
WebAssembly, construction sur les quatre cibles). Si la mesure rend la voie 1 inacceptable, la
voie 2, qui interprète la règle, sera soumise au propriétaire à ce moment, avec ses obligations.

## Décision proposée

**Option A, voie 1, avec la suite C en perspective.**

1. **Format** : age v1, une seule entrée scrypt, **log2 N = 18 exactement**, r = 8, p = 1 (256 Mio,
   0,65 s mesuré sur le PC, contexte § 7). L'émetteur appelle `set_work_factor(18)` (sans quoi le
   facteur dépendrait de la vitesse de l'appareil, contexte § 3) ; un vecteur vérifie la valeur.
   Contenu chiffré : le lot canonique de l'ADR 0020, **toujours**, même pour un seul fichier ou un
   texte, suivi d'une entrée de bourrage si Q2 reçoit un oui.
2. **Bourrage** : la taille du lot complet est arrondie à la classe Padmé (Nikitin et al., PoPETs
   2019, formule recalculée, référence à relire au prototype) par une dernière entrée du lot,
   exemptée de l'ordre des noms, au nom fixe proposé `VQ-BOURRAGE-EXP-v1`, faite d'octets nuls
   vérifiés, jamais extraite, admise seulement à l'intérieur d'une enveloppe. Cette entrée coûte
   au moins 30 + 46 + 2 × 18 = 112 octets d'en-têtes : si l'écart à la classe est plus petit, on
   vise la classe suivante. Quiconque déchiffre avec `age -d` sur un ordinateur la trouvera dans
   l'archive, remplie de zéros (à dire dans l'aide).
3. **Code** : engendré par l'application (générateur aléatoire du système), **18 chiffres**
   (log2 10^18 ≈ 59,8 bits), affichés en trois groupes de six ; forme canonique transmise à age :
   les 18 chiffres ASCII sans séparateur (c'est aussi ce qu'on tape dans `age -d`). Saisie tolérante
   (espaces et tirets ignorés). Pas de code choisi par l'utilisateur en v1 (Q1). Mesures contre les
   fuites sur l'appareil :
   - émetteur : code masqué par défaut, montré sur un geste, **jamais pendant que le signal est à
     l'écran** ; écran du code protégé contre les captures et la vignette des applications
     récentes (`FLAG_SECURE` sous Android ; masque posé quand l'application passe en arrière-plan
     sous iOS ; sous Windows, piste à étudier : `SetWindowDisplayAffinity` avec
     `WDA_EXCLUDEFROMCAPTURE`, disponible depuis Windows 10 version 2004 d'après la documentation
     de Microsoft, non vérifié ici) ; aucun bouton « Copier le code » ;
   - récepteur : champ de mot de passe numérique (`KeyboardType.NumberPassword`, apprentissage
     personnalisé du clavier désactivé par `IME_FLAG_NO_PERSONALIZED_LEARNING`, remplissage
     automatique désactivé ; équivalents iOS et Web : saisie protégée, ni correction ni
     suggestion, `autocomplete="off"`) ; écran protégé comme celui de l'émetteur ;
   - partout : code jamais écrit sur disque ni dans un journal, gardé en mémoire le temps de la
     séance (type secret de la bibliothèque) puis effacé. Un code collé depuis le presse-papiers
     par l'utilisateur échappe à ces mesures : l'aide le dit.
4. **Manifeste et émetteur** : V1 inchangé ; nom fixe localisé (`envoi-protege.age`,
   `protected-send.age`) ; taille = taille du fichier age. Option désactivée par défaut, activée
   par un choix explicite avant l'émission ; chiffrement en un passage dans un fichier privé
   (place libre contrôlée : taille du lot bourré plus environ 0,03 %) ; émission de ce fichier ;
   suppression à la fin de la séance.
5. **Reconnaissance** : après vérification du SHA-256, `classify_delivered` (ADR 0019) rend
   `Protégé` si et seulement si : en-tête age v1 d'au plus 4 Kio, **une seule** entrée, de type
   scrypt, **log2 N = 18**. Tout autre fichier age (autre facteur, autre type d'entrée) est un
   « fichier age étranger », livré tel quel, sans demande de code.
6. **Lieu du chiffré** : sous Android, la classification passe **avant** la copie automatique dans
   Téléchargements ; un envoi `Protégé` n'y est pas copié et sa session privée n'est pas supprimée.
   Il apparaît dans une liste « Envois protégés en attente » (nom fixe, taille, date), survit au
   redémarrage de l'application, et y reste jusqu'au déchiffrement réussi ou à sa suppression par
   l'utilisateur. Même règle sur les autres plateformes (stockage privé de l'application).
7. **Déchiffrement** : l'écran s'intitule « Envoi protégé reçu », sans nom d'expéditeur. Après le
   code :
   - premier passage : authentification de tous les morceaux, sans rien écrire ; un code faux est
     signalé dès l'entrée scrypt (« code incorrect »), avec rappel du nom et de la taille de
     l'envoi reçu et la mention qu'un autre écran a pu afficher un autre envoi protégé ; nouvel
     essai possible, sans limite ;
   - lecture du répertoire central du lot par accès direct aux derniers morceaux, après
     vérification du morceau final comme l'exige la spécification (contexte § 4), puis contrôle de
     la grammaire (ADR 0020, « Décision proposée », § 1) ; la liste vérifiée s'affiche, suivie d'un
     bouton « Enregistrer les N fichiers » ; rien n'est extrait avant ce geste (règle de
     l'ADR 0020, « Décision proposée », § 3, point 5) ;
   - second passage, après ce geste : déchiffrement de chaque entrée par accès direct et écriture
     directe à la destination (ADR 0020, « Décision proposée », § 4), après contrôle de la place
     libre ; aucun clair temporaire sur disque. Place : chiffré plus fichiers extraits, soit
     environ deux fois la taille. Si l'accès direct ne tient pas sa promesse à l'essai (S4), repli :
     un clair temporaire dans le stockage privé, supprimé après extraction, soit jusqu'à trois fois
     la taille ;
   - un lot d'une seule entrée `.txt` passe ensuite par la règle de l'ADR 0019 ; un contenu
     déchiffré qui n'est pas un lot est livré sous le nom reçu sans son suffixe `.age`.
   Pour un envoi protégé, la liste des fichiers ne peut pas figurer dans la question d'accord, qui
   précède le code : la question dit « envoi protégé, taille », et la liste vérifiée s'affiche
   après le code, avant le geste d'enregistrement.
8. **Authentification par bloc, désordre et reprise** : deux couches indépendantes. Le transport
   vérifie chaque chunk du chiffré par sa preuve Merkle et l'objet par SHA-256, sans le code, dans
   n'importe quel ordre, avec la reprise actuelle. L'enveloppe authentifie chaque morceau de
   64 Kio par Poly1305 sous une clé que seul le code permet d'obtenir ; le compteur du nonce
   interdit de permuter les morceaux, le drapeau final de tronquer.
9. **Sans code, rien ne change** : aucun lot pour un fichier seul (ADR 0020, « Décision
   proposée », § 2), aucune enveloppe ; l'objet émis, son manifeste et toutes les sorties de
   `tools/empreintes_reference.py` restent identiques octet pour octet.
10. **Développement** : aucun code de chiffrement dans `main` avant la réponse du propriétaire à Q3
    (contexte § 2). D'ici là, travail sur une branche non fusionnée. Après une réponse favorable,
    code derrière une feature propre, désactivée par défaut, refusée à l'exécution sans réglage
    explicite, et absente des binaires publiés tant que l'option n'est pas ouverte (contrôle par
    `cargo tree` sur les cibles de publication).

## Sécurité

### Coût de l'attaque hors ligne (CALCUL)

Coût d'un essai, scrypt N = 2^18, r = 8, p = 1 : 4 · r · N = 8 388 608 appels de Salsa20/8, soit
environ 3,5 · 10^9 opérations sur 32 bits (environ 416 par appel) ; 256 Mio de mémoire et au moins
512 Mio lus et écrits sans compromis temps-mémoire. Débit d'un processeur graphique haut de gamme,
HYPOTHÈSE d'ordre de grandeur, non mesurée : 4 · 10^13 opérations par seconde, soit au plus
environ 11 500 essais par seconde par le calcul ; 1 To/s de bande passante, soit environ 1 900
essais par seconde sans compromis temps-mémoire. Valeur retenue, volontairement favorable à
l'attaquant : **A = 10 000 essais par seconde et par processeur graphique** ; location supposée
2 € l'heure. Colonne « × 100 » : attaquant cent fois plus efficace (matériel dédié, erreur de
l'estimation). Durées et coûts **moyens** (moitié de l'espace des codes).

| Code | Entropie | Durée moyenne, 1 processeur graphique | Coût moyen | Coût moyen, × 100 |
|---|---:|---:|---:|---:|
| 6 chiffres | 19,9 bits | 50 s | 0,03 € | moins d'un centime |
| 8 chiffres | 26,6 bits | 1,4 h | 2,8 € | 0,03 € |
| 12 chiffres | 39,9 bits | 1,6 an | 28 000 € | 280 € |
| 15 chiffres | 49,8 bits | 1 600 ans | 2,8 · 10^7 € | 280 000 € |
| **18 chiffres** | **59,8 bits** | **1,6 · 10^6 ans** | **2,8 · 10^10 €** | **2,8 · 10^8 €** |
| 12 caractères en base 32 | 60,0 bits | 1,8 · 10^6 ans | 3,2 · 10^10 € | 3,2 · 10^8 € |
| 5 mots tirés d'une liste de 7 776 | 64,6 bits | 4,5 · 10^7 ans | 7,9 · 10^11 € | 7,9 · 10^9 € |

Repère tiré de la mesure du contexte § 7 : le PC du projet (24 cœurs, en supposant le temps d'un
fil constant quand tous travaillent et 6 Gio de mémoire disponibles, HYPOTHÈSE) ferait environ 37
essais par seconde ; il trouverait un code de 6 chiffres en 3,8 h en moyenne, un code de 8 chiffres
en 16 jours. **Un code court (4 à 8 chiffres) ne protège donc de rien dans ce modèle**, quelle que
soit la fonction lente raisonnable.

Longueur minimale proposée : **18 chiffres** (environ 60 bits) pour un code engendré. Le seuil de
50 bits (15 chiffres) tient contre l'estimation centrale, mais tombe à quelques centaines de
milliers d'euros dans la colonne « × 100 » ; 60 bits gardent une marge d'un facteur 1 000 sur ce
seuil. Trois chiffres de plus multiplient le coût de l'attaque par 1 000, un cran de facteur de
travail (2^19 au lieu de 2^18) par 2 seulement, pour un temps et une mémoire doublés chez
l'utilisateur. Une phrase de passe choisie par une personne n'a pas d'entropie mesurable.

Coût pour les utilisateurs : un calcul scrypt à l'émission et un par essai à la réception, 0,65 s
mesuré sur le PC, 1 à 3 s supposées sur téléphone (S1), 256 Mio de mémoire.

### Ce que voit l'attaquant sans le code

- Qu'un envoi protégé VORQALUX a eu lieu : nom fixe du manifeste, en-tête age
  (`age-encryption.org/v1`, entrée scrypt, sel, facteur de travail).
- La taille du chiffré : taille du lot plus environ 166 octets d'en-tête et 16 octets par morceau de
  64 Kio (CALCUL : 0,042 % pour 1 Mo, 0,025 % pour 32 Mio). **Sans bourrage**, la taille du lot se
  lit à quelques octets près, ce qui permet de reconnaître un fichier connu par sa taille. **Avec
  le bourrage** (Q2), seule une classe de taille se lit ; surcoût au plus 2^-S où
  S = ⌊log2 E⌋ + 1 et E = ⌊log2 L⌋ (CALCUL) : 12,5 % de 16 à 255 octets, 6,25 % de 256 octets à
  64 Kio, 3,13 % au-delà ; 1,58 % pour 1 Mo, 1,48 % pour 12,4 Mo, 0,66 % pour 100 Mo. Un lot
  dépasse toujours 115 octets.
- La date, l'heure et la durée de l'émission, le profil d'affichage.
- **Pas** : les noms, le nombre de fichiers, leurs types, leur contenu, le texte d'un partage, le
  SHA-256 du clair (le manifeste ne porte que celui du chiffré).

### Autres risques

| Risque | Mesure |
|---|---|
| Fichier hostile qui impose un calcul énorme | log2 N = 18 exigé avant tout calcul ; une seule entrée ; en-tête borné à 4 Kio |
| Écran voisin qui affiche son propre envoi protégé | le code du destinataire y échoue ; l'écran « code incorrect » rappelle nom et taille de l'envoi reçu et dit qu'un autre écran a pu l'afficher ; aucun nom d'expéditeur nulle part |
| Troncature, permutation, modification du chiffré | détectées par le transport puis par l'enveloppe ; premier passage d'authentification complète sans écriture ; rien n'est livré si un morceau échoue |
| Code filmé, capturé ou retenu par l'appareil | jamais affiché pendant le signal ; écrans protégés contre la capture et la vignette des applications récentes ; champ numérique protégé sans apprentissage du clavier ; aucun bouton de copie ; jamais sur disque ni dans un journal |
| Contenu déchiffré | règles de l'ADR 0020 (grammaire, extraction bornée, types interprétés par Windows, marque Internet) ; après livraison, en clair sur le récepteur, hors du modèle |
| Mémoire en WebAssembly | 256 Mio peut échouer dans un navigateur de téléphone (S3) : message clair, aucun facteur de travail réduit en silence |

### Ce que le produit aura le droit d'affirmer

Phrase qui deviendrait vraie, sur la page qui décrit l'option, sous l'une de ses deux formes :

> Option « Protéger par un code » : le contenu et les noms des fichiers sont chiffrés sur
> l'appareil qui envoie (format age), avant tout affichage. Sans le code, une personne qui filme
> l'écran voit qu'un envoi protégé a lieu et sa taille approximative, mais ne peut pas en lire le
> contenu sans trouver le code. Le code se transmet autrement que par l'écran.

Si Q2 reçoit un non (pas de bourrage), « sa taille approximative » devient « sa taille ».

Conditions, toutes requises : l'option est active ; le code est celui que l'application a engendré
(18 chiffres) ; le bourrage est actif pour la première forme ; l'implémentation passe les vecteurs
publiés et les essais croisés avec `age` et `rage` (critères d'acceptation) ; une relecture
adverse du code de l'enveloppe a eu lieu ; le propriétaire a répondu à Q3 et Q4.

Contrôle proposé (à faire par un lot qui touche ces outils, pas par cet ADR) : ajouter `chiffr\w*`
aux mots refusés de `site/check.py` et de `tools/check_sdk_docs.py`, avec une exception pour la
seule phrase admise ; proposer au propriétaire de réviser en conséquence la directive du
2026-12-16 (l. 75), qui interdit « chiffré » sans réserve.

Le produit ne devra **pas** affirmer : « sécurisé », « confidentiel » ou « privé » sans la phrase
ci-dessus ; « inviolable », « certifié », « de niveau militaire », « post-quantique » ; « chiffré
de bout en bout » (aucun échange de clés : un code partagé) ; « authentifié », « vérifie
l'expéditeur » ou tout mot qui fasse du code un moyen d'identifier l'expéditeur ; « personne ne
peut lire » ; toute durée d'attaque chiffrée (« des millions d'années »), qui repose sur une
hypothèse de débit ; « aucune trace » ; quoi que ce soit de semblable pour un envoi **sans** code,
qui reste « en clair » (`DOSSIER.md` l. 121) ; quoi que ce soit sur les fichiers une fois
déchiffrés sur le récepteur, ni sur une phrase de passe choisie par l'utilisateur.

### Contrôle des exportations, distribution et révision de DEC-31

À trancher par le propriétaire avec un conseil, **avant toute fusion dans `main`** d'un code de
chiffrement, puisque `main` est publié en source à chaque export (contexte § 2) : régime des moyens
de cryptologie en France (loi n° 2004-575 du 21 juin 2004, art. 30, et décret n° 2007-663, qui
prévoient des déclarations et des dispenses) ; règlement (UE) 2021/821 sur les biens à double
usage (catégorie 5, partie 2) pour les sorties de l'Union ; déclaration d'exportation de l'App
Store (`ITSAppUsesNonExemptEncryption`, aujourd'hui `false`) ; obligations de Google Play et des
autres magasins, à relever. L'application de ces textes à ce cas n'est pas étudiée ici (aucun avis
juridique).

**Cet ADR propose de réviser DEC-31**, ce n'est pas un fait accompli :

| Point de DEC-31 | Aujourd'hui (`INDUSTRIALIZATION_ROADMAP.md` l. 578) | Proposé |
|---|---|---|
| Support | extension réservée du manifeste V2 (DEC-21, ADR 0016 § 7, `0x0020`) | enveloppe age au-dessus du transport, manifeste V1 inchangé ; `0x0020` reste réservée |
| Échéance | « après DEC-21 ; au plus tôt I5 » | réalisation en I2 (`IND-I2-19`), après la réponse à Q3 |
| Clé | « clé préétablie » | code engendré par l'émetteur pour chaque envoi, transmis hors de l'écran |
| Signature | dans la même décision | inchangée, hors de cet ADR |
| Décideur pour les exportations | propriétaire avec un conseil | inchangé, avec une échéance avancée : avant toute fusion dans `main` |

## Ordre de réalisation et mécanisme commun

Même principe que les ADR 0019 et 0020 : transport et manifeste V1 inchangés, sens du contenu
reconnu après vérification par `classify_delivered`, qui rend ici `Protégé`. Cet ADR vient en
dernier : il réutilise le lot de l'ADR 0020 comme contenu intérieur et ne peut entrer dans `main`
qu'après les réponses à Q3 et Q4.

## Critères d'acceptation

1. Vecteurs publiés (proposition : `docs/spec/fixtures/protege_v1.json`), produits par un chemin de
   test à aléa fixé : code, fichier age, lot attendu ; facteur de travail 18 vérifié ; négatifs :
   code faux, log2 N = 17 et 19 (fichier étranger), deux entrées, entrée X25519, en-tête de plus de
   4 Kio, morceau modifié, morceau retiré, morceaux permutés, dernier morceau sans drapeau,
   bourrage non nul. Résultats attendus écrits d'avance.
2. Essais croisés : chaque vecteur positif se déchiffre avec `age -d` (Go) et `rage -d` (Rust) et le
   code canonique ; un fichier produit par `age -p` et par `rage -p` avec un facteur de travail
   fixé à 18 et un lot canonique à l'intérieur est accepté ; vecteurs C2SP CCTV qui s'appliquent.
3. `tools/empreintes_reference.py --comparer` : aucune différence sur les parties émission et
   formats ; un envoi sans code est identique octet pour octet à celui d'aujourd'hui.
4. Bout en bout sur Android, Windows et Web (critère de `IND-I2-19`) : fichiers rendus identiques
   (SHA-256) avec le bon code ; refus propre avec un mauvais code, rien de livré, nouvel essai
   possible ; reprise après arrêt du récepteur au milieu ; saisie du code après redémarrage de
   l'application ; Android 10 et plus : aucun `.age` copié dans Téléchargements.
5. Fuites du code : écran du code absent d'une capture et de la vignette des applications récentes
   (Android, iPhone) ; type du champ de saisie vérifié ; aucune occurrence du code dans les
   journaux d'une séance complète ; le code n'apparaît dans aucune image émise.
6. Récepteurs publiés : un envoi protégé reçu par Android 0.3.2 et Windows 0.3.0 arrive comme un
   fichier `.age`, déchiffrable sur un PC avec `age -d` et le code.
7. Mesures sur appareils réels avec le propriétaire : temps et mémoire de scrypt 2^18 sur le Galaxy
   S24+ et sur iPhone (S1) ; récepteur Web dans Chrome sur téléphone (S3) ; taille des
   bibliothèques avec et sans le paquet `age` (S2).

## Questions au propriétaire

- **Q1.** En v1, un code toujours engendré par l'application (18 chiffres), sans phrase choisie
  par l'utilisateur ? Recommandation : **oui**.
- **Q2.** Cacher la taille exacte par un bourrage, activé d'office avec le code (au plus 3,13 %
  au-delà de 64 Kio, 6,25 % de 256 octets à 64 Kio, 12,5 % en dessous) ? La première forme de la
  phrase publique en dépend. Recommandation : **oui**.
- **Q3.** Faire trancher par un conseil le contrôle des exportations et les déclarations des
  magasins **avant toute fusion dans `main`** d'un code de chiffrement, le travail restant d'ici
  là sur une branche non fusionnée ? Recommandation : **oui**.
- **Q4.** Réviser DEC-31 selon le tableau ci-dessus (enveloppe au-dessus du transport au lieu de
  l'extension `0x0020`, réalisation en I2 au lieu de « au plus tôt I5 »), sous réserve de Q3 ?
  Recommandation : **oui**.

## Alternatives écartées

- **Code court (4 à 8 chiffres) avec limite d'essais** : la limite ne s'applique qu'au récepteur,
  pas à l'attaquant hors ligne.
- **Facteur de travail choisi par la mesure du temps** (défaut de `age`) : un émetteur rapide
  produirait un facteur que les récepteurs refusent ; facteur fixé à 18.
- **Chiffrement déterministe** (pour garder la reprise d'un émetteur à l'autre) : construction
  propre au projet, et révèle que deux envois sont identiques.
- **Code affiché dans le signal ou dans un code QR à côté** : l'attaquant le filme.
- **Option B seule** : rien pour les récepteurs publiés, construction propre, délai de la
  spécification.
- **Enveloppe propre sur Argon2id et XChaCha20-Poly1305** : primitives reconnues, assemblage
  propre sans spécification publiée ni outil tiers ; age fournit l'assemblage, sa spécification,
  des vecteurs et plusieurs implémentations.

## Conséquences

**Ne change pas** : manifeste V1, transport, reprise, envoi sans code (octet pour octet),
empreintes de référence, vecteurs existants, réservation `0x0020` de l'ADR 0016 ; aucun
identifiant attribué (le nom `VQ-BOURRAGE-EXP-v1` sera attribué par le lot qui le code et inscrit
dans les « Attributions postérieures » de l'ADR 0014) ; DEC-31 tant que le propriétaire n'a pas
répondu à Q4.

**Points faibles connus** : temps et mémoire sur téléphone non mesurés (S1) ; poids du paquet `age`
inconnu tant que rien n'est construit (S2) ; mémoire WebAssembly (S3) ; accès direct non vérifié
(S4, contrôle du morceau final) ; débit de l'attaquant non mesuré (d'où la colonne « × 100 ») ; pas
de reprise d'un émetteur à l'autre ; un code de 18 chiffres est long à dicter ; un récepteur publié
reçoit un fichier qu'il ne sait pas ouvrir ; nom fixe et taille (même bourrée) restent visibles ; la
liste d'un envoi protégé ne figure pas dans la question d'accord ; aucune relecture cryptographique
extérieure n'est prévue au-delà de la relecture adverse du projet.

**Travaux ouverts** : `IND-I2-19` (réalisation après Q1 à Q4 et après l'ADR 0020) ; DEC-31 à
réviser selon Q4 ; mise en place de `cargo-deny` (`DISTRIBUTION_PLAN.md` l. 297) avant l'entrée
d'une bibliothèque de chiffrement ; ajout de `chiffr\w*` aux contrôles de vocabulaire ; mise à
jour de `DOSSIER.md` l. 121 le jour où l'option existe (le transport reste en clair, l'option
ajoute une enveloppe).
