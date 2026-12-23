# Politique de confidentialité de VORQALUX

Applications VORQALUX pour Android (paquet `com.vorqalux.app`) et pour iPhone (identifiant
`com.vorqalux.app`), à partir de la version 0.3.2. Éditeur : APROGSYS, https://www.aprogsys.com.
Dernière mise à jour : 2026-12-23.
Version anglaise : [PRIVACY.md](PRIVACY.md).

VORQALUX est une application à code ouvert (licence Apache 2.0) qui transmet un fichier d'un écran
vers une caméra, par la lumière. Cette politique décrit ce que les applications Android et iPhone
font de vos données. En bref : elles ne collectent rien, n'envoient rien par un réseau et ne
partagent rien.

## Aucune donnée collectée, transmise ou partagée

- Sur Android, l'application n'a pas accès au réseau : elle ne demande pas l'autorisation
  `INTERNET`, ni aucune autre autorisation réseau. Sa seule autorisation est `CAMERA`.
- Sur iPhone, le code de l'application ne contient aucun accès au réseau, et la seule
  autorisation demandée est la caméra. Son manifeste de confidentialité (`PrivacyInfo.xcprivacy`)
  déclare aucune donnée collectée, aucun suivi et aucun domaine contacté. Il indique aussi les
  quatre catégories d'interfaces du système dont Apple demande la raison, et pourquoi elles
  servent : dates des fichiers (fichiers de l'application et fichier que vous choisissez
  d'envoyer), horloge depuis le démarrage (cadence de l'envoi), place libre (vérifiée avant
  d'accepter un fichier) et réglages de l'application.
- Les applications ne contiennent ni publicité, ni compte, ni achat, ni mesure d'audience, ni
  service de rapport de plantage.
- Aucune donnée personnelle n'est collectée par le développeur ni partagée avec qui que ce soit.
- Sur Android, les données de l'application sont exclues de la sauvegarde dans le nuage d'Android
  et du transfert d'un appareil à l'autre. Sur iPhone, les données de travail de la réception sont
  exclues de la sauvegarde iCloud ; les fichiers reçus, rangés dans le dossier de l'application
  visible dans l'app Fichiers, suivent les réglages de sauvegarde de votre iPhone.

La transmission optique elle-même n'a lieu que lorsque vous la lancez : le fichier que vous
choisissez d'envoyer est affiché sur votre écran, pour la caméra de l'appareil vers lequel vous le
tournez. Rien n'est renvoyé à l'appareil qui envoie.

## Caméra

La caméra sert uniquement à lire le signal optique affiché par un autre écran (Recevoir, et les
écrans de réception des outils experts). Les images de la caméra sont traitées en mémoire et ne
sont pas enregistrées.

Sur iPhone, la caméra arrière ne sert qu'à l'écran Recevoir ; ses images sont traitées en mémoire
et ne sont jamais enregistrées. L'application iPhone n'a ni outils experts ni option
d'enregistrement d'images.

Exception, sur Android : les outils experts (À propos, puis Outils experts, puis les réglages du récepteur
complet) comportent une option de diagnostic, « Enregistrer des images caméra », désactivée par
défaut. Si vous l'activez vous-même, certaines images de la caméra (plan de luminance seulement)
sont enregistrées dans l'espace privé de l'application. L'application ne les transmet jamais ;
vous pouvez les supprimer depuis le même écran.

## Fichiers

- **Les fichiers que vous envoyez** sont choisis avec le sélecteur de fichiers du système ou
  partagés depuis une autre application. Une copie de travail est gardée dans l'espace privé de
  l'application pour l'envoi ; elle est remplacée à l'envoi suivant, et les copies laissées sont
  supprimées à une ouverture ultérieure d'Envoyer, au bout de six heures.
- **Les fichiers que vous recevez**, sur Android 10 et plus : un fichier reçu et vérifié (son
  SHA-256 correspond à celui annoncé) est enregistré de lui-même dans le dossier Téléchargements
  du téléphone, sans aucune autorisation de stockage : l'application n'y ajoute que sa propre
  entrée. Cette copie est relue et vérifiée, puis la copie gardée dans l'espace privé de
  l'application est supprimée. Comme tout fichier de Téléchargements, il est visible des autres
  applications du téléphone. L'écran de fin propose « Ouvrir avec » : le fichier est ouvert avec
  l'application de votre choix, à votre demande seulement.
- Sur Android 8 et 9, vous choisissez l'emplacement avec « Enregistrer », dans la fenêtre du
  système ; une fois la copie vérifiée, la copie privée est supprimée.
- Si l'enregistrement dans Téléchargements échoue (par exemple faute de place), le fichier reste
  dans l'espace privé de l'application, et « Enregistrer » permet de le mettre à l'emplacement de
  votre choix.
- Une réception interrompue reste dans l'espace privé de l'application, pour pouvoir reprendre.
- Dans les outils experts, un fichier reçu reste dans l'espace privé de l'application ;
  « Enregistrer » le copie à l'emplacement de votre choix.

Sur iPhone :

- **Les fichiers que vous envoyez** sont choisis avec le sélecteur de documents du système, qui
  en fait une copie dans le dossier temporaire de l'application. Cette copie est supprimée quand
  vous terminez ou choisissez un autre fichier ; le système peut aussi vider ce dossier
  temporaire de lui-même.
- **Les fichiers que vous recevez** : rien du fichier annoncé n'est écrit avant votre réponse
  « Recevoir ». Un fichier reçu et vérifié (son SHA-256 correspond à celui annoncé) est copié dans
  le dossier de l'application visible dans l'app Fichiers (« Sur mon iPhone », dossier
  « VORQALUX ») ; cette copie est relue et vérifiée. L'écran de fin propose « Ouvrir avec » : la
  feuille de partage du système, à votre demande seulement ; l'ajout direct à Photos n'y est pas
  proposé.
- La copie de travail d'un fichier reçu, gardée dans l'espace privé de l'application, est
  supprimée quand vous quittez l'écran Recevoir, que l'enregistrement dans Fichiers ait réussi
  ou non (ou à l'ouverture suivante de Recevoir, si l'application a été arrêtée entre-temps).
- Une réception interrompue reste dans l'espace privé de l'application, invisible dans l'app
  Fichiers, pour pouvoir reprendre quand le même fichier est de nouveau affiché.

## Textes et liens reçus

Quand un fichier reçu et vérifié est un petit texte ou une seule adresse web, l'écran de fin le montre
comme tel, avec ses propres boutons à la place de « Ouvrir avec » (Android depuis la version 0.3.4,
iPhone à partir de la version 0.3.3). Il est reconnu sur le téléphone, sans accès au réseau. Rien n'est
copié, partagé ni ouvert sans que vous touchiez un bouton :

- **« Copier » et « Copier l'adresse »** placent le texte ou l'adresse dans le presse-papiers du
  téléphone. D'autres applications peuvent alors le lire, selon les règles du système ; selon vos
  réglages, le système peut aussi le partager avec vos autres appareils.
- **« Partager »** remet le texte à l'application que vous choisissez.
- **« Ouvrir le lien »** remet l'adresse au navigateur, ou à l'application associée au site. C'est
  cette application, et non VORQALUX, qui se connecte alors au site.

Le fichier lui-même est gardé comme décrit plus haut.

## Réglages et journaux techniques

Sur Android, l'application garde sur le téléphone, dans son espace privé : ses réglages (dont votre accord à
l'avertissement d'écran clignotant) et des journaux techniques des envois et des réceptions
(états, compteurs, durées, et mesures du téléphone comme la température, la batterie et la
mémoire). Elle écrit aussi des messages techniques dans le journal système d'Android. Rien de cela
ne quitte le téléphone par l'application. Depuis les outils experts, vous pouvez exporter
vous-même certains de ces journaux, vers l'emplacement de votre choix.

Sur iPhone, l'application ne garde que deux réglages : votre accord à l'avertissement d'écran
clignotant et la liste des réceptions dont la copie de travail reste à supprimer. Elle n'écrit
aucun journal technique dans ses fichiers.

Sur Android, tout ce que l'application conserve dans son espace privé est supprimé quand vous
effacez ses données ou la désinstallez. Les fichiers enregistrés dans Téléchargements ou à
l'emplacement que vous avez choisi restent à vous : ils ne sont pas supprimés avec l'application.
Sur iPhone, supprimer l'application efface tout ce qu'elle garde, y compris les fichiers reçus
du dossier « VORQALUX » de l'app Fichiers : copiez ailleurs ceux que vous voulez garder.

## Contact

Questions et signalements : APROGSYS, helpdesk@aprogsys.com, ou par les « issues » du dépôt
public du code, https://github.com/freeKC/VORQALUX/issues.

## Modifications

Toute modification de cette politique est publiée dans ce fichier, avec une nouvelle date.
