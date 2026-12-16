# Politique de confidentialité de VORQALUX

Application Android VORQALUX (paquet `com.vorqalux.app`). Dernière mise à jour : 2026-12-13.
Version anglaise : [PRIVACY.md](PRIVACY.md).

VORQALUX est un prototype de recherche à code ouvert (licence Apache 2.0) qui transmet un fichier
d'un écran vers une caméra, par la lumière. Cette politique décrit ce que l'application Android
fait de vos données. En bref : elle ne collecte rien, n'envoie rien par un réseau et ne partage
rien.

## Aucune donnée collectée, transmise ou partagée

- L'application n'a pas accès au réseau : elle ne demande pas l'autorisation `INTERNET`, ni aucune
  autre autorisation réseau. Sa seule autorisation est `CAMERA`.
- Elle ne contient ni publicité, ni compte, ni achat, ni mesure d'audience, ni service de rapport
  de plantage.
- Aucune donnée personnelle n'est collectée par le développeur ni partagée avec qui que ce soit.
- Les données de l'application sont exclues de la sauvegarde dans le nuage d'Android et du
  transfert d'un appareil à l'autre.

La transmission optique elle-même n'a lieu que lorsque vous la lancez : le fichier que vous
choisissez d'envoyer est affiché sur votre écran, pour la caméra de l'appareil vers lequel vous le
tournez. Rien n'est renvoyé à l'appareil qui envoie.

## Caméra

La caméra sert uniquement à lire le signal optique affiché par un autre écran (Recevoir, et les
écrans de réception des outils experts). Les images de la caméra sont traitées en mémoire et ne
sont pas enregistrées.

Exception : les outils experts (À propos, puis Outils experts, puis les réglages du récepteur
complet) comportent une option de diagnostic, « Enregistrer des images caméra », désactivée par
défaut. Si vous l'activez vous-même, certaines images de la caméra (plan de luminance seulement)
sont enregistrées dans l'espace privé de l'application. L'application ne les transmet jamais ;
vous pouvez les supprimer depuis le même écran.

## Fichiers

- **Les fichiers que vous envoyez** sont choisis avec le sélecteur de fichiers du système ou
  partagés depuis une autre application. Une copie de travail est gardée dans l'espace privé de
  l'application pour l'envoi ; elle est remplacée à l'envoi suivant, et les copies laissées sont
  supprimées à une ouverture ultérieure d'Envoyer, au bout de six heures.
- **Les fichiers que vous recevez** sont d'abord gardés dans l'espace privé de l'application (pour
  qu'une réception interrompue puisse reprendre), puis copiés avec « Enregistrer » à l'emplacement
  que vous choisissez dans la fenêtre du système, où vous les retrouvez avec vos autres fichiers.

## Réglages et journaux techniques

L'application garde sur le téléphone, dans son espace privé : ses réglages (dont votre accord à
l'avertissement d'écran clignotant) et des journaux techniques des envois et des réceptions
(états, compteurs, durées, et mesures du téléphone comme la température, la batterie et la
mémoire). Elle écrit aussi des messages techniques dans le journal système d'Android. Rien de cela
ne quitte le téléphone par l'application. Depuis les outils experts, vous pouvez exporter
vous-même certains de ces journaux, vers l'emplacement de votre choix.

Tout ce que l'application conserve est supprimé quand vous effacez ses données ou la désinstallez.

## Contact

Questions et signalements : par les « issues » du dépôt public,
https://github.com/freeKC/VORQALUX/issues.

## Modifications

Toute modification de cette politique est publiée dans ce fichier, avec une nouvelle date.
