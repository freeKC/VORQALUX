# Déclarations du Play Console : réponses d'après le code

Application `com.vorqalux.app`, réponses écrites pour la 0.3.0 (`versionCode` 4, du 2026-12-13) et la
0.3.1 (`versionCode` 5). La 0.3.5 (`versionCode` 9, préparée le 2026-12-22, pas encore publiée) a les
mêmes autorisations et les mêmes composants que la 0.3.4 publiée. Les numéros de ligne cités sont
ceux de la rédaction : ils ont pu bouger. Chemins relatifs à la racine du dépôt ; `MAN` désigne
`apps/android/app/src/main/AndroidManifest.xml`, `GRADLE` désigne `apps/android/app/build.gradle.kts`,
`SRC` désigne `apps/android/app/src/main/java/com/vorqalux/receiver/`.

Rien n'a été saisi dans le Console. Les libellés des formulaires sont ceux que le Console
affichait à la date de rédaction, cités de mémoire : ils peuvent avoir changé, les réponses non.

## Preuves communes

| Fait | Preuve |
|---|---|
| Seule permission déclarée : `CAMERA` | `MAN` ligne 13 |
| Aucune permission réseau, même ajoutée par une dépendance : la construction échoue sinon (liste blanche `CAMERA` et la permission interne `<applicationId>.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` d'androidx.core) | `GRADLE` lignes 283 à 389 (contrôle), 445 et 448 (liste blanche) |
| Dépendances : androidx (core, activity, lifecycle, Compose), kotlinx (serialization, coroutines), JUnit en test ; aucun SDK de publicité, d'analyse, de plantage, de paiement ni de Google Play Services | `GRADLE` lignes 82 à 95 |
| Sauvegarde et transfert d'appareil désactivés | `MAN` lignes 20 à 22 ; `apps/android/app/src/main/res/xml/data_extraction_rules.xml` |
| Trafic en clair refusé (sans objet faute de réseau) | `MAN` ligne 28 |
| Accord demandé avant chaque fichier reçu | `SRC/ui/SimpleReceiveLogic.kt` lignes 9 à 14 et 59 à 64 ; texte `SRC/start/PlainText.kt` ligne 34 |
| Avertissement d'écran clignotant | `SRC/start/PlainText.kt` lignes 97 à 100 |
| Hors ligne, rien n'est renvoyé | `SRC/start/PlainText.kt` lignes 43 et 108 |
| Images caméra enregistrées seulement par l'option experte, désactivée par défaut, stockage privé | `SRC/engine/AppSettings.kt` ligne 31 ; `SRC/ui/SettingsScreens.kt` lignes 236 à 281 ; `SRC/engine/FrameDumps.kt` |
| Journaux techniques locaux (réception rapide : trace native et relevé de l'appareil ; envoi : journal et bilan) | `SRC/ui/FastViewModel.kt` lignes 55, 281 et 289 ; `SRC/engine/AppSettings.kt` ligne 87 ; `SRC/tx/SendViewModel.kt` lignes 109 et 378 |
| Fichier reçu copié par la fenêtre « Enregistrer » du système (SAF) | `SRC/ui/SimpleReceiveScreen.kt` ligne 435 ; `SRC/engine/Export.kt` ligne 82 |
| Fichier à envoyer choisi par le sélecteur du système ou reçu par « Partager » | `SRC/tx/SendActivity.kt` ligne 185 ; `MAN` lignes 65 à 78 |

## 1. Règles relatives aux applications : politique de confidentialité

- Réponse : l'URL publique de `docs/PRIVACY.md` (anglais), par exemple
  `https://github.com/freeKC/VORQALUX/blob/main/docs/PRIVACY.md`.
- Condition : le fichier doit d'abord être publié dans le dépôt public (outil d'export) ; l'URL
  doit s'ouvrir sans compte. Le Console exige cette URL parce que l'application demande `CAMERA`.
- Version française : `docs/PRIVACY.fr.md`, liée depuis la version anglaise.

## 2. Accès à l'application

- Réponse : « Toutes les fonctionnalités de mon application sont disponibles sans restriction
  d'accès particulière ».
- Preuve : aucun compte, aucune connexion, aucun abonnement dans le code (aucune dépendance
  d'authentification, `GRADLE` lignes 82 à 95) ; l'accueil donne directement Envoyer et Recevoir
  (`SRC/start/HomeActivity.kt` lignes 139 à 186).
- Remarque facultative pour l'examinateur : pour essayer Envoyer et Recevoir, il faut deux
  appareils (deux téléphones avec l'application, ou un téléphone et l'application Windows) ;
  Envoyer seul fonctionne sur un téléphone (l'écran affiche le fichier).

## 3. Annonces

- Réponse : « Non, mon application ne contient pas d'annonces ».
- Preuve : aucune bibliothèque publicitaire (`GRADLE` lignes 82 à 95), aucun accès réseau
  (`MAN` ligne 13 et contrôle de `GRADLE`).

## 4. Classification du contenu (questionnaire IARC)

- Catégorie de l'application : « Utilitaire, productivité, communication ou autre ».
- Violence, peur, sexualité, langage grossier, substances contrôlées, humour cru, jeux d'argent
  simulés ou réels : « Non » à toutes ces questions (aucun contenu de ce type n'est fourni par
  l'application ; elle affiche des textes d'interface et des motifs de transmission).
- Achats numériques : « Non » (aucun achat).
- Partage de la position avec d'autres utilisateurs : « Non » (aucune autorisation de
  localisation, `MAN` ligne 13).
- Accès à internet non filtré (navigateur) : « Non » (aucun accès réseau).
- Échange de contenu entre utilisateurs : à décider par le propriétaire. L'application transmet
  un fichier quelconque (image, son, document) d'un appareil à un autre placé devant lui, sans
  réseau et après accord du récepteur pour chaque fichier. Options : « Oui » (lecture prudente :
  un fichier, donc des images ou du son, passe d'une personne à une autre) ou « Non » (lecture
  stricte : pas d'échange en ligne entre utilisateurs). Recommandation : « Oui », la réponse la
  plus sûre face à un examen ; conséquence probable, la mention « Interactions entre
  utilisateurs » sur la fiche.

## 5. Public cible et contenu

- À décider par le propriétaire : tranches d'âge visées.
- Options : moins de 13 ans (impose le programme Familles et ses règles), 13 à 15, 16 et 17,
  18 ans et plus.
- Recommandation : « 18 ans et plus » (ou « 16 ans et plus »). Motifs : prototype de recherche ;
  écran clignotant à luminosité maximale (`SRC/start/PlainText.kt` lignes 97 à 100) ; l'application
  ne vise pas les enfants. Répondre ensuite « Non » à « l'application pourrait-elle attirer
  involontairement les enfants ».

## 6. Sécurité des données

- « Votre application collecte-t-elle ou partage-t-elle certains des types de données
  utilisateur requis ? » : « Non ». Le formulaire s'arrête là ; les questions sur le chiffrement
  en transit et la suppression des données ne s'appliquent qu'en cas de collecte.
- Raisonnement selon les définitions de Google : « collecter » signifie transmettre hors de
  l'appareil vers le développeur ou un tiers ; un traitement sur l'appareil seulement n'est pas
  une collecte. Ici :
  - aucun accès réseau, rien ne peut partir vers le développeur ni un tiers (`MAN` ligne 13,
    contrôle de `GRADLE`) ;
  - les images de la caméra sont traitées en mémoire (option experte d'enregistrement local,
    désactivée par défaut, sans transmission) ;
  - les fichiers choisis, reçus, les réglages et les journaux restent dans le stockage privé ou à
    l'emplacement choisi par l'utilisateur ; les exports sont faits par l'utilisateur vers un
    emplacement qu'il choisit ;
  - la transmission optique est lancée par l'utilisateur, vers un appareil qu'il a devant lui,
    sans passer par le développeur ni par un tiers ; rien n'est renvoyé.
- Doute signalé : la transmission optique d'un fichier choisi par l'utilisateur pourrait être lue
  comme un « transfert hors de l'appareil ». Elle relève à notre avis de l'action explicite de
  l'utilisateur, attendue par lui, et non d'une collecte. Si le propriétaire préfère la prudence,
  déclarer « Fichiers et documents » partagés, à la demande de l'utilisateur, non obligatoire,
  non conservés par le développeur. Recommandation : « Non ».

## 7. Application d'actualités

- Réponse : « Non, mon application n'est pas une application d'actualités ».
- Preuve : aucun contenu éditorial, aucun accès réseau.

## 8. Application de santé

- Réponse : aucune fonctionnalité de santé (cocher « Mon application n'a aucune fonctionnalité
  liée à la santé » ou ne cocher aucune case, selon la forme du formulaire).
- Note : l'avertissement d'épilepsie photosensible est une consigne de sécurité, pas une
  fonctionnalité de santé.

## 9. Identifiant publicitaire

- Réponse : « Non », l'application n'utilise pas l'identifiant publicitaire.
- Preuve : aucune dépendance Play Services ni publicitaire (`GRADLE` lignes 82 à 95) ; la
  permission `com.google.android.gms.permission.AD_ID` n'est pas déclarée et ferait échouer la
  construction si une dépendance l'ajoutait (liste blanche, `GRADLE` lignes 445 et 448).

## 10. Application gouvernementale

- Réponse : « Non ». Application d'un particulier, sans lien avec une administration.

## 11. Fonctionnalités financières

- Réponse : « Mon application ne fournit aucune fonctionnalité financière ».
- Preuve : aucun paiement, aucun achat, aucune dépendance de paiement (`GRADLE` lignes 82 à 95).

## 12. Catégorie, coordonnées et diffusion

- Type : application (pas un jeu). Gratuite : oui (aucun achat, aucun abonnement).
- Catégorie : à décider par le propriétaire. Options : « Outils », « Productivité »,
  « Communication ». Recommandation : « Outils ».
- Étiquettes : à choisir dans la liste du Console à partir de la catégorie retenue.
- Adresse e-mail de contact publique : à décider par le propriétaire. Le Console l'exige et
  l'affiche sur la fiche. Options : une adresse dédiée au projet (recommandé), ou l'adresse du
  compte développeur. Aucune adresse n'est écrite dans le dépôt.
- Site web : facultatif ; recommandation : `https://github.com/freeKC/VORQALUX`.
- Téléphone : facultatif ; recommandation : aucun.
- Pays de diffusion : à décider par le propriétaire. Options : pays francophones d'abord (France,
  Belgique, Suisse, Luxembourg, Canada), ou tous les pays. La recommandation d'origine (pays
  francophones d'abord, élargir quand l'interface serait traduite) attendait l'anglais : question à
  reposer au propriétaire avec la 0.3.5. L'interface existe en français et en
  anglais depuis la 0.3.5 (`SRC/start/PlainText.kt` ; préparée le 2026-12-22, pas encore
  publiée) ; elle n'existait qu'en français avant.

## Hors formulaires : points à régler avant l'envoi

- Nom sous l'icône : `app_name` vaut « VORQALUX Receiver »
  (`apps/android/app/src/main/res/values/strings.xml`), alors que l'application envoie aussi et
  que la fiche s'appelle « VORQALUX : transfert optique ». Un nom affiché « VORQALUX » serait
  cohérent ; la modification relève d'un autre lot.
- Texte des Outils experts : il annonce encore que Recevoir accepte sans confirmation jusqu'à
  100 Mio (`SRC/start/HomeActivity.kt` lignes 257 à 264), ce que le code ne fait plus
  (`SRC/ui/SimpleReceiveLogic.kt` lignes 9 à 14). Sans effet sur les déclarations.
- Paquet : le Console attend un Android App Bundle signé (`bundleRelease`) ; la construction
  documentée produit des APK. Signature et clé d'envoi : hors de ce lot.
- Captures anglaises : trois sur quatre faites le 2026-12-23, à déposer avec la 0.3.5 ; reste
  `03-envoi-termine.png` (voir `README.md`).
