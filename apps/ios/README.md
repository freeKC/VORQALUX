# VORQALUX pour iPhone (0.3.3 sur l'App Store)

Application iOS de VORQALUX : recevoir un fichier affiché par un autre écran avec la caméra
arrière, ou envoyer un fichier en l'affichant sur l'écran du téléphone. Même parcours et mêmes
mots que l'application Android, en français et en anglais (en anglais pour toute autre langue, à
partir de la 0.3.3). iOS 16 au minimum, iPhone seulement.
Aucun réseau, aucun SDK tiers, aucune mesure d'audience.

État au 2026-12-19 : écrite sur un poste Windows, compilée, signée et archivée par la chaîne
Codemagic (flux `ios-testflight`, Xcode 27.2). Version 0.3.2 : les builds 2 puis 3 ont été
distribués par TestFlight. Le 2026-12-17, le propriétaire a essayé sur son iPhone, avec le
build 2, la réception et l'envoi d'un fichier. Le build 3 porte le même code, la cible étant
restreinte à l'iPhone ; soumis à l'examen de l'App Store le 2026-12-17, il est disponible sur
l'App Store depuis le 2026-12-18 (état Apple `READY_FOR_SALE`) :
https://apps.apple.com/app/id6848548407. Aucun essai de la version installée depuis l'App Store
n'est consigné.

État au 2026-12-23 : la version 0.3.3 est préparée dans les sources, **ni construite ni essayée** : petits
contenus reçus sans attendre un bloc entier (ADR 0022, ABI C 3.2), écran « Texte reçu » ou « Lien
reçu » (ADR 0019), anglais pour toute langue autre que le français. À cette date, l'App Store sert la 0.3.2.

État au 2026-12-24 : la 0.3.3 (build 4) a été essayée par le propriétaire sur son iPhone, par TestFlight :
un fichier et un lien reçus du site, un envoi vers un Galaxy S24+, réussis. Deux défauts vus : image floue
qui le reste quand « Recevoir » est touché avant d'être à la bonne distance, et accueil sans logo, avec
« Recevoir » en bleu. Corrigés dans les sources pour le build suivant, **ni construit ni essayé** à ce moment-là.

État au 2026-12-25 : la 0.3.3 (build 5, étiquette publique `ios-v0.3.3-5`) est en ligne sur l'App Store
depuis le 2026-12-24 ; la 0.3.2 n'est plus la version servie. Le build 5 porte les deux corrections
ci-dessus. Le propriétaire l'a essayé par TestFlight le 2026-12-24, avant de le soumettre à Apple ; le
détail de cet essai (netteté quand la distance change, mouvements de l'optique pendant une longue
réception) n'est pas consigné. Aucun essai de la 0.3.3 installée depuis l'App Store n'est consigné.

Essais XCTest (`VORQALUXTests`) : le flux `ios-testflight` ne les joue pas (bibliothèque Rust,
XcodeGen, signature, archive). Le flux `ios-test` les joue sur un simulateur iPhone, mais
aucune exécution de ce flux n'est consignée : leur résultat est inconnu (NOT RUN).

## Architecture

```
apps/ios/
  project.yml              projet Xcode ENGENDRÉ par XcodeGen (le .xcodeproj n'est pas suivi)
  VorqaluxC/module.modulemap   importe crates/capi/include/vorqalux.h en Swift (import VorqaluxC)
  VORQALUX/
    Core/      couche Swift sûre au-dessus de l'interface C (RxSession, TxSession, erreurs, chaînes)
    Logic/     logique pure, testée en XCTest : plan de caméra, verrouillage, consentement,
               étapes de l'écran, progression, zone d'émission, textes et formats
    Receive/   caméra (AVCaptureSession), aperçu et cadre de visée, modèle et écran « Recevoir »
    Send/      sélecteur de documents, modèle et écran « Envoyer », émission Metal (EmitterViewController)
    UI/, App/  accueil, À propos, couleurs du kit, orientation
    Resources/ chaînes fr et en, icône, PrivacyInfo.xcprivacy
  VORQALUXTests/           XCTest (logique pure, textes, et boucle complète émission vers réception
                           sur la vraie bibliothèque, sans caméra ni écran)
tools/build-ios-libs.sh    bibliothèque Rust pour iOS (macOS)
codemagic.yaml             (racine du dépôt) flux ios-test et ios-testflight
```

Bibliothèque Rust : les crates `vorqalux-capi-rx` et `vorqalux-capi-tx` sont compilées en
bibliothèques statiques (`cargo rustc --crate-type staticlib`, les Cargo.toml ne déclarent que
`cdylib`), pré-liées chacune en un objet où seuls les symboles `vqrx_` et `vqtx_` restent globaux
(deux bibliothèques standard Rust dans une même application risqueraient des symboles en double),
puis réunies dans `apps/ios/RustLibs/{ios,ios-sim}/libvorqalux.a`. Le script vérifie que les
fonctions de l'en-tête, et elles seules parmi les `vq*_`, sont exportées, et écrit le mode retenu
dans `RustLibs/*/LIAISON.txt`. Si `ld -r` échoue, il le dit et réunit les deux bibliothèques sans
pré-liage (`VQ_IOS_PRELINK=off` force ce mode) ; une erreur « duplicate symbol » à l'édition de
liens de l'application signale alors qu'il faut réparer le pré-liage. Aucune dépendance ne
demande de compilateur C (pas de `cc` dans les dépendances normales ni de construction).

Recevoir : caméra arrière grand-angle, 3840 × 2160 à 30 i/s (repli 1920 × 1080), sortie
bi-planaire 420 pleine dynamique de préférence ; seul le plan Y passe à `vqrx_submit_frame`, avec
l'horodatage de capture. Pose 8 ms et ISO 110 imposés quand la caméra le permet (sinon exposition
automatique biaisée de −2 IL). La mise au point est continue et n'est jamais laissée verrouillée : le
téléphone est tenu à la main, et un point figé reste flou dès que la distance change. Tant qu'aucun
symbole n'arrive, une recherche complète au centre (mode `autoFocus` d'iOS) est demandée après 3 s, puis
3 s après la fin de la précédente, jamais pendant une question ni pendant que des symboles arrivent ; le mode continu est reposé dès qu'elle
est finie, par un contrôle répété pendant toute la capture (`LockPolicy` et `FocusSearch`,
`Logic/CameraPlan.swift`). La balance des blancs (et l'exposition de repli) n'est verrouillée que pendant
que des symboles arrivent. Accord
avant chaque fichier (« Recevoir ce fichier ? »), reprise sans question d'un fichier déjà accepté.
Fichier vérifié copié dans Documents (app Fichiers : Sur mon iPhone, VORQALUX), SHA-256 relu sur
la copie, puis « Ouvrir avec » (feuille de partage, sans « Enregistrer l'image », qui exigerait
l'accès à Photos). À la sortie de l'écran, la copie du magasin est effacée.

Texte ou lien reçu (à partir de la 0.3.3) : après la vérification, le début du fichier publié (65 537
octets au plus) passe à `vqrx_classify_delivered` ; l'application n'a aucune règle de reconnaissance à
elle. « Texte reçu » : rendu du cœur, 8 192 unités UTF-16 au plus, « Copier » et « Partager » (texte
reçu entier). « Lien reçu » : site seul sur sa ligne, en minuscules, adresse entière, « Ouvrir le
lien », « Copier l'adresse ». Rien n'est copié, partagé ni ouvert sans un appui ; « Ouvrir le lien »
rappelle le cœur dans le geste et n'ouvre que l'adresse rendue, en http ou https, si elle est
identique à celle montrée. Les boutons sont inactifs la première demi-seconde. Le fichier est
enregistré dans Fichiers comme avant. Fichier ordinaire, texte vide ou classification refusée :
écran de fin habituel. Logique pure : `Logic/DeliveredContent.swift` ; gestes et vue :
`Receive/DeliveredBody.swift`.

Envoyer : fichier copié par le sélecteur de documents, préparé (`vqtx_prepare_file`), un seul
avertissement de scintillement, court, avant le premier envoi, compte à rebours de 2 s ensuite. Émission en paysage plein écran :
cadence mesurée, zone sûre moins 8 pixels, format de l'émetteur Android (programme
c2:3x4,c2:2x3,c4:3x4,c6:0x5, module 20, 50 ms par état, règle `fit_surface` de la bibliothèque).
`vqtx_stage` remplit sur un fil de travail trois tampons Metal (RGBA) ; à chaque rafraîchissement
(CADisplayLink, jusqu'à 120 Hz), `vqtx_on_vsync` décide, et l'état est copié tel quel dans l'image
affichée. Luminosité au maximum puis rétablie, écran allumé, arrêt immédiat par un toucher, le
passage en arrière-plan ou la mise en veille.

## Construire sur un Mac

Xcode récent, Homebrew, rustup.

```
brew install xcodegen
tools/build-ios-libs.sh                 # RustLibs/ios et RustLibs/ios-sim
cd apps/ios && xcodegen generate
open VORQALUX.xcodeproj                 # choisir son équipe dans Signing pour un iPhone
xcodebuild -project VORQALUX.xcodeproj -scheme VORQALUX \
  -destination 'platform=iOS Simulator,name=iPhone 16' test
```

Les essais XCTest ne tournent que sur macOS (simulateur) : ils n'ont jamais tourné sur le poste
Windows de développement.

## Construire sur Codemagic

`codemagic.yaml` est à la racine du dépôt (Codemagic ne le cherche que là, et la construction a
besoin des crates Rust). Flux `ios-test`, sans secret, à lancer EN PREMIER : bibliothèque Rust
(appareil puis simulateur, même script et même mode de liaison que TestFlight), XcodeGen,
construction et essais sur simulateur, puis liaison Release pour l'appareil sans signature. Flux
`ios-testflight` : bibliothèque pour l'appareil, signature par l'API App Store Connect, archive,
envoi à TestFlight.

Prérequis du pilote avant `ios-testflight` :

1. App Store Connect, Certificates, Identifiers & Profiles : identifiant de paquet
   `com.vorqalux.app` enregistré (aucune capacité particulière).
2. App Store Connect, Apps : fiche « VORQALUX » créée avec cet identifiant (iOS, langue principale
   français).
3. Users and Access, Integrations : clé API d'équipe de rôle Admin, ou App Manager avec l'accès
   « Certificates, Identifiers & Profiles » (nécessaire à `fetch-signing-files --create`).
4. Codemagic, variables de l'application, groupe `apple_signing` (secrets) :
   `APP_STORE_CONNECT_ISSUER_ID`, `APP_STORE_CONNECT_KEY_IDENTIFIER`,
   `APP_STORE_CONNECT_PRIVATE_KEY` (contenu du .p8), `CERTIFICATE_PRIVATE_KEY` (clé RSA 2048 du
   certificat de distribution, la même d'un build à l'autre : le certificat du compte est
   réutilisé). Aucune valeur dans le dépôt.
5. La build arrive aux testeurs internes de l'équipe (le propriétaire en fait partie) ; pour un
   groupe externe, décommenter `beta_groups` dans `codemagic.yaml` (relecture bêta d'Apple).
6. Numéro de build : le compteur de Codemagic (`PROJECT_BUILD_NUMBER`), qui avance à chaque build de
   l'application, tous flux confondus ; il n'est pas écrit dans le dépôt (le « 1 » de `project.yml` ne
   sert qu'aux constructions locales). L'étape « Archive et IPA » l'affiche. Numéro de version : `MARKETING_VERSION` de `project.yml`.

## Fait, pas fait

Fait : accueil, À propos, Recevoir (caméra, consentement, progression, fin, enregistrement dans
Fichiers, Ouvrir avec ; texte ou lien reçu, à partir de la 0.3.3), Envoyer (choix, préparation, avertissement, émission Metal, arrêt), textes
fr et en, icône tirée du kit (`AppIcon/app-icon-ios.svg`, rendue en 1024 px opaque), manifeste de
confidentialité, chaîne Codemagic, essais XCTest. Logo de l'accueil : `AppIcon/logo-accueil.svg`, même
tracé et même repère que celui d'Android (`ic_launcher_foreground.xml`), rendu en 96, 192 et 288 px dans
`Logo.imageset`.

Pas fait : suivi de la chauffe (`ProcessInfo.thermalState`, pression du système sur la caméra),
mesure du coût des écritures durables (`F_FULLFSYNC` sur Apple), extension de partage (« Envoyer avec VORQALUX » depuis une autre application, IND-I2-39), iPad,
choix d'une autre caméra, mise au point par un toucher, réglages experts, journal d'émission,
estimation de durée mesurée sur l'écran réel (elle part d'une zone probable), reprise d'un envoi.
Compilée par Codemagic, lancée sur un iPhone par TestFlight, publiée sur l'App Store (voir l'état en tête de page) ;
aucune mesure de durée ni de débit n'est consignée dans le dépôt.

## Protocole d'essai sur l'iPhone du propriétaire

1. Installer la build depuis TestFlight ; ouvrir VORQALUX, accepter la caméra.
2. Ordinateur : https://vorqalux.com/fr/essayer/, une photo de 1 à 3 Mio, lancer l'envoi. iPhone : « Recevoir », viser à 30 à 50 cm, zone entière dans le cadre bleu.
3. « Détails » : « Format actif » et « Images reçues » doivent dire 3840 × 2160 et 30,0 i/s ; « Mise au point » doit dire « continue » (« recherche unique » par moments tant que rien n'arrive) ; noter « Mise au point minimale » (sur un modèle Pro, rester au-delà de cette distance).
4. « Recevoir » à la question ; noter le temps jusqu'à « Fichier reçu », puis « Ouvrir avec » et retrouver la photo dans Fichiers, Sur mon iPhone, VORQALUX.
5. Refaire avec « Refuser » : le fichier ne doit plus être proposé tant que l'écran reste ouvert.
6. iPhone : « Envoyer », un fichier de 100 Kio à 1 Mio, « J'ai compris » ; aucun fondu au départ.
7. Téléphone Android avec VORQALUX : « Recevoir », viser l'iPhone, attendre « Fichier reçu ».
8. Toucher l'iPhone : arrêt immédiat, sans fondu, luminosité rétablie ; « Détails » : la zone sûre doit valoir de 47 à 62 points à gauche et à droite et environ 21 en bas (0 partout serait une erreur), l'image doit égaler les pixels de l'écran.
9. Si possible, refaire 6 à 8 sur un iPhone mini ou avec l'affichage zoomé (Réglages, Luminosité et affichage) : l'image doit rester aux pixels natifs, sans ligne doublée.
10. À partir de la 0.3.3, recevoir de l'application Android un lien, un texte court et un fichier de 10 Kio : « Lien reçu » (site en minuscules, adresse entière ; « Ouvrir le lien » ouvre le navigateur, rien avant l'appui), « Texte reçu » (« Copier » puis coller ailleurs, « Partager »), et chaque fichier présent dans Fichiers.
11. À partir de la 0.3.3, langue de repli. Téléphone en français : interface en français. Téléphone passé en allemand, puis en espagnol, le français RETIRÉ des langues préférées (Réglages, Général, Langue et région) : interface en anglais, tailles en « MiB ». Un iPhone français passé en allemand garde en général le français en deuxième langue : l'application reste alors en français, c'est voulu, comme sur Android. Pour voir seulement l'interface anglaise, sans essayer le repli : régler la langue de l'application sur l'anglais (Réglages, VORQALUX, Langue).
12. Mise au point, le point à essayer d'abord : toucher « Recevoir » en visant autre chose (une table, un mur), puis viser l'écran qui émet ; recommencer en touchant « Recevoir » à 15 cm de l'écran, puis reculer à 30 ou 40 cm ; pendant une réception, avancer et reculer lentement. L'image doit redevenir nette en quelques secondes sans quitter l'écran. Sinon, ouvrir « Détails » pendant que l'image est floue et faire une capture. Puis recevoir quelques Mio sans bouger et noter « Mouvements de l'optique » dans « Détails », au début et à la fin : un nombre qui monte sans arrêt dit que la mise au point oscille.
13. Noter modèle, version d'iOS, durées, échecs, et joindre les « Détails » des deux écrans.
