<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/banner-fr-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/brand/banner-fr-light.svg">
  <img alt="VORQALUX : les données voyagent par la lumière. Transfert optique ouvert de fichiers." src="assets/brand/banner-fr-light.svg" width="100%">
</picture>

<p align="center"><b>Les données voyagent par la lumière.</b><br>
Transfert optique ouvert de fichiers, d'un écran vers une caméra, dans un seul sens.</p>

<p align="center"><a href="README.md">English version</a> · <a href="#ce-qui-est-démontré-aujourdhui">Résultats</a> · <a href="#feuille-de-route">Feuille de route</a> · <a href="#prochaines-démonstrations">Prochaines démonstrations</a> · <a href="#compiler-et-tester">Compiler</a></p>

**Démontré à ce jour**, en exécutions uniques avec l'écran d'un portable et un téléphone : un fichier affiché par l'écran et filmé par le téléphone est reconstruit avec un SHA-256
identique, sans aucun autre lien entre les deux appareils. Décodé hors ligne sur un PC : 1 303,5 Kio/s
au réglage retenu. Décodé en temps réel sur le téléphone, lors d'une première prise : 600,4 Kio/s.
Dans l'autre sens, de l'écran du téléphone vers la webcam intégrée d'un portable, récepteur bien
plus modeste : 36,7 Kio/s en temps réel (fichier de 1 Mio).

**La vision**, non atteinte : *n'importe quel écran, n'importe quelle caméra, n'importe quel fichier,
un seul signal optique.* Une émission unique que des récepteurs de qualités très différentes décodent
tous, chacun à son débit, sans jamais rien renvoyer à l'émetteur. C'est un objectif de recherche, pas
une promesse de compatibilité.

> [!WARNING]
> **Le signal scintille, en plein écran.** Les personnes atteintes d'épilepsie photosensible ou
> sensibles aux lumières clignotantes ne doivent pas le regarder. VORQALUX est un **prototype de
> recherche** : aucune application ni aucun binaire n'est publié, l'API des bibliothèques est
> instable (0.x) et les profils optiques sont des expériences.

## Statut

- **Prototype de recherche.** Rien ici n'est un produit, une version livrée ni un format stable.
- **Profils expérimentaux.** Les profils optiques P0, P1, FF1 et FF1-H sont des expériences. Leurs
  formats, paramètres et codes peuvent changer sans préavis. **Ce n'est pas un standard.**
- Les résultats sont peu nombreux, le plus souvent des exécutions uniques sur un portable et un
  téléphone (voir plus bas). Chaque chiffre cité ci-dessous porte l'étiquette de son rapport.
- La documentation détaillée (conception, décisions d'architecture, rapports) est **en français**
  pour l'instant.

## Comment ça marche

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/01-screen-to-camera-fr-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/01-screen-to-camera-fr-light.svg">
  <img alt="Transfert optique à sens unique, de l'écran vers la caméra" src="assets/diagrams/01-screen-to-camera-fr-light.svg" width="100%">
</picture>

*Démontré : le transfert n'utilise que le signal optique affiché. Le motif d'écran dessiné ici est une
illustration, pas une trame VORQALUX réelle.*

Un ordinateur affiche une suite d'images, un téléphone la filme, puis reconstruit le fichier et
vérifie son SHA-256. Ces contraintes valent pour tout le projet :

- **De l'écran vers la caméra seulement.** Le seul canal est la lumière de l'écran vers la caméra.
- **Aucun canal de retour.** Ni Bluetooth, ni Wi-Fi, ni audio, ni liaison de données USB, ni QR
  code dans l'autre sens.
- **Aucun appairage** entre émetteur et récepteur.
- **Aucun acquittement** (ni ACK ni NACK) : l'émetteur ne sait jamais ce qui a été reçu.
- **Aucun serveur.** Les deux programmes fonctionnent hors ligne ; le récepteur Android ne demande
  pas l'accès au réseau.

Un récepteur qui arrive en retard, perd des images ou ne lit qu'une partie du signal recueille
quand même des symboles utiles, grâce à un code fontaine (RaptorQ, RFC 6330) ; le fichier n'est
accepté que si son SHA-256 correspond au manifeste.

```mermaid
flowchart LR
  F[Fichier source] --> C[Chunks, manifeste, arbre de Merkle<br/>vq-content]
  C --> E[Code fontaine RaptorQ<br/>vq-fountain]
  E --> P[Paquets et blocs FF1<br/>vq-wire, vq-fast, vq-softfec]
  P --> S[Ordonnancement<br/>vq-sched]
  S --> R[Modulation et rendu plein écran<br/>vq-phy, apps/desktop]
  R -- lumière seulement --> K[Capture caméra<br/>apps/android]
  K --> D[Détection et démodulation<br/>vq-phy, vq-fast]
  D --> X[Récepteur persistant, décodage<br/>vq-rx]
  X --> O[Fichier, SHA-256 vérifié]
```

### Interrompre, reprendre, vérifier

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/03-resume-fr-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/03-resume-fr-light.svg">
  <img alt="Illustration d'une réception persistante, interrompue puis reprise" src="assets/diagrams/03-resume-fr-light.svg" width="100%">
</picture>

*Progression illustrative, pas une mesure.* Le récepteur garde sur disque les chunks vérifiés. Mesuré
une fois avec le profil P0 : un transfert de 4 Mio arrêté de force puis repris, reconstruit avec un
SHA-256 identique ([M3_physique_essai2.md](docs/reports/M3_physique_essai2.md)).

### Un signal, des récepteurs différents

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/02-one-signal-fr-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/02-one-signal-fr-light.svg">
  <img alt="Une émission optique, des récepteurs hétérogènes, le même fichier complet" src="assets/diagrams/02-one-signal-fr-light.svg" width="100%">
</picture>

*Architecture cible. Deux récepteurs physiques sur une même émission n'ont jamais été essayés (NOT
RUN).* Ce qui existe : un signal à types mêlés (FF1-H) décodé par cinq récepteurs synthétiques
(simulation), et une séance où un téléphone a filmé la même émission dans six modes de capture, l'un
après l'autre ; le critère préenregistré de plage dynamique large de cette séance n'est **pas
atteint** ([G_seance.md](docs/reports/G_seance.md)).

### Plusieurs capteurs, un fichier

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/04-multisensor-fr-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/04-multisensor-fr-light.svg">
  <img alt="Trois chaînes de caméra alimentent un collecteur commun de fragments" src="assets/diagrams/04-multisensor-fr-light.svg" width="100%">
</picture>

*Prototype ; aucun avantage de performance établi.* Un mode Android expérimental ouvre jusqu'à trois
caméras d'un même téléphone et alimente un récepteur commun. Une séance préenregistrée (2026-12-10,
une caméra contre deux, 4 essais chacune) n'a établi aucune différence ; le second capteur n'a
presque ajouté aucun symbole exclusif ([H_seance.md](docs/reports/H_seance.md)). Trois capteurs
n'ont pas été comparés.

### Deux bibliothèques

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/05-sdk-fr-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/05-sdk-fr-light.svg">
  <img alt="Deux bibliothèques portables d'émission et de réception, et les plateformes visées" src="assets/diagrams/05-sdk-fr-light.svg" width="100%">
</picture>

*Écosystème visé, pas une liste de plateformes prises en charge.* Aujourd'hui : deux crates façades,
[`vorqalux-tx`](crates/vorqalux-tx) et [`vorqalux-rx`](crates/vorqalux-rx), qui réexportent
le moteur existant (API 0.x instable, non publiées comme paquets ; la façade de réception porte aussi
le runtime de réception expérimental du récepteur Android, et la façade d'émission le runtime
d'émission expérimental de l'émetteur Windows), et une crate interne
[`vq-frame`](crates/vq-frame) pour les contrats d'image de caméra. Deux applications existent en
versions de développement, plus un outil en ligne de commande. Toutes deux ont un accueil simple
**Envoyer / Recevoir**, aux réglages automatiques et sans vocabulaire technique (les outils experts
sont derrière un écran À propos). Sur l'écran Recevoir des deux applications, chaque fichier annoncé
demande désormais l'accord de l'utilisateur (« Recevoir ce fichier ? », boutons Recevoir / Refuser ;
un fichier déjà accepté reprend sans nouvelle question) ; il n'y a plus d'acceptation automatique. L'écran Recevoir de l'application Windows montre ce que voit
la caméra, pour aider à viser : en miroir, à partir d'une copie réduite gardée en mémoire seulement
(aucune image n'est écrite sur disque), dans un cadre dont la couleur dépend de la part d'images où
la trame VORQALUX est vue. Les deux applications ont pour icône le « V » de l'identité graphique
(icône adaptative sous Android). Ce qui a servi sur du matériel réel : l'émetteur Windows en plein
écran et le récepteur Android dans les séances filmées, et, le 2026-12-13, l'écran Envoyer de
l'application Windows reçu par l'écran Recevoir de l'application Android dans trois sessions sur
trois (fichiers d'environ 1,9 Mo, SHA-256 identique, 10 à 21 s ; jusqu'à 245 Kio/s utiles, un
fichier de 1,92 Mo étant complet 10,4 s après l'ouverture de l'écran Recevoir, dont 7,6 s de temps
utile ; un téléphone, un écran, tenu à la main, distance non relevée ; mesure informelle, non
préenregistrée). Le même jour, le téléphone a émis
pour la première fois (un défaut qui figeait l'écran Envoyer sur un appareil réel a été trouvé et
corrigé) : 19,96 états par seconde pendant 371 s à 119,88 Hz mesurés, 0,61 % d'états tenus trop
longtemps, pixels exacts, trame de 2528 x 1344 dans la mise en page de l'application ; le démarrage
depuis le menu de partage d'Android et les arrêts immédiats ont été constatés par le propriétaire.
Le 2026-12-13, un fichier de 1 Mio émis par l'écran du téléphone a été reconstruit en temps réel par
la webcam intégrée d'un portable (1920 × 1080, 30 images/s), SHA-256 identique, à 36,7 Kio/s
utiles, avec un programme d'émission adapté aux webcams (type `c6:0` seul) et une pose courte.
Mesure informelle : une webcam, un téléphone, à main levée ; voir [la séance webcam du
2026-12-13](docs/reports/SEANCE_webcam_2026-12-13.md). Depuis, les réglages de capture de cette
séance (1920 × 1080, pose courte, gain au maximum) sont les défauts de l'écran Recevoir simple de
l'application Windows, et le programme émis par défaut par le téléphone donne une part au type
`c6:0` ; aucun de ces deux défauts n'a encore été essayé sur du matériel.
**Pas encore exécuté** : l'affichage de la progression d'après les symboles collectés. Une émission fenêtrée a été lue par le téléphone dans un essai informel arrêté à 80 %
d'un fichier de 25,5 Mo. La trame émise est ajustée à la surface
disponible par une règle unique, sans aucun format optique nouveau ; ni ABI C, ni autre liaison,
ni SDK Web. Les crates de format et de rendu
côté émission, le front et le décodeur de réception et le récepteur persistant se compilent en
WebAssembly ; un petit module de contrôle exécuté sous Node reproduit les vecteurs de test figés et
reconstruit de bout en bout en mémoire un fichier de 30 000 octets, des états FF1 rendus jusqu'au
fichier publié (images de synthèse, stockage en mémoire : ni caméra, ni stockage du navigateur, ni
pipeline temps réel en WebAssembly pour l'instant) ; rien de plus pour l'instant.

## Ce qui est démontré aujourd'hui

Les étiquettes sont celles des rapports : **MESURE** (écran réel
filmé par un téléphone réel), **TEST** (exécution logicielle, ici sur le téléphone lui-même),
**DIAGNOSTIC** (analyse ou décodage postérieur aux mesures, sur captures réelles, sans changer aucun
verdict), **CALCUL** (calcul sur des sorties enregistrées), **SIMULATION** (caméra synthétique ou transport logique, sans canal optique), **NOT RUN**
(non fait). Matériel : l'écran d'un portable Windows (3200 × 2000, 120 Hz) et un Samsung Galaxy S24+.
Le décodage hors ligne sur PC et le décodage en temps réel sur le téléphone sont rapportés à part.

### Mesuré : écran réel, téléphone réel, décodage hors ligne sur PC (étiquette MESURE)

| Quoi | Résultat | Rapport |
|---|---|---|
| Profil P0, premier transfert physique d'un fichier de 1 Mio | Fichier reconstruit sur le téléphone, SHA-256 identique ; débit utile moyen entre 11,6 et 15,1 Kio/s (durée exacte non tracée) | [M3_physique_essai1.md](docs/reports/M3_physique_essai1.md) |
| Profil P0, transfert de 4 Mio interrompu puis repris | SHA-256 identique après un arrêt forcé et une reprise, aucun chunk vérifié reperdu ; débit faible, causes analysées dans le rapport | [M3_physique_essai2.md](docs/reports/M3_physique_essai2.md) |
| Profil FF1, quatre rafales filmées (fichiers de 24 à 30 Mio), décodées **hors ligne sur le PC** | 4 fichiers sur 4 reconstruits, SHA-256 identique ; 1 303,5 Kio/s utiles au réglage retenu (code 3, rendement 2/3, tenue 8) ; 1 745,4 Kio/s à une tenue 6 expérimentale ; une exécution par réglage, sans statistique | [FF1_seanceB.md](docs/reports/FF1_seanceB.md) |
| Profil FF1, séance courte, téléphone tenu à la main, décodage hors ligne | La capture 1080p reconstruit un fichier de 24 Mio au code 0 (857,3 Kio/s de débit de fichier) ; la capture 4K au code 3 (1 631,1 Kio/s) ; deux signaux différents, deux prises distinctes | [C0_calage.md](docs/reports/C0_calage.md) |
| Profil FF1-H, séance G : une émission continue d'un signal à quatre types (fichier de 512 Kio) filmée par un téléphone tenu à la main dans six modes de capture, l'un après l'autre, décodage **hors ligne sur le PC** ; le registre des critères et des prédictions a été gelé et publié avant tout résultat | Fichier reconstruit, SHA-256 identique, dans cinq modes : 3840 × 2160, 2560 × 1440, 1920 × 1080, 1280 × 720 et 640 × 360 à environ 32 cm (débits de fichier entre 808,4 et 11,9 Kio/s) ; non reconstruit en 1280 × 720 à double distance. Une seconde émission (signal à deux types, fichier de 12 Mio) est reconstruite en 3840 × 2160 (1 401,7 Kio/s) et en 1920 × 1080 (364,3 Kio/s). Le critère préenregistré de plage dynamique large n'est **pas atteint** : la règle d'admission des types n'a pas pu être jugée sur les prises en 1920 × 1080. Une séance, une prise par mode, un seul téléphone : non répliqué, pas deux récepteurs physiques, pas de temps réel | [G_seance.md](docs/reports/G_seance.md) |

### Mesuré : écran réel, téléphone réel, décodage en temps réel sur le téléphone (étiquette MESURE)

Premières prises exploratoires, 2026-12-09 : une prise par configuration, téléphone tenu à la main,
ordre fixe, non préenregistrées, non répliquées.

| Quoi | Résultat | Rapport |
|---|---|---|
| Profil FF1-H, signal à quatre types, décodage sur le téléphone pendant la capture | Fichier de 12 Mio reconstruit, SHA-256 identique : caméra unique en 3840 × 2160 en 20,47 s de temps utile (600,4 Kio/s) ; caméra principale seule en 1920 × 1080 en 31,60 s (388,9 Kio/s). Le temps réel n'est pas tenu : des états sont perdus, le code fontaine les compense | [MC_premieres_mesures.md](docs/reports/MC_premieres_mesures.md) |
| Mode multicapteur expérimental (jusqu'à trois caméras du téléphone) | Un à trois flux YUV simultanés capturés à 27,55 à 29,67 images/s chacun. Un fichier de 512 Kio reconstruit avec trois capteurs ouverts (deux y ont contribué). À deux et à trois capteurs, le fichier de 12 Mio n'est **pas** reconstruit en 75 s ; l'écran est resté hors du champ pendant des dizaines de secondes (diagnostic), les autres causes ne sont pas séparées. **Aucun avantage multicapteur montré.** Une configuration mêlant flux PRIVATE et YUV a fait redémarrer le téléphone ; elle est désormais refusée sans demande explicite | [MC_premieres_mesures.md](docs/reports/MC_premieres_mesures.md) |
| Séance H (2026-12-10), préenregistrée, registre figé et publié avant tout essai compté ; volet A : caméra principale seule en 3840 × 2160 contre le même flux plus l'ultra grand-angle en 1920 × 1080, décodage sur le téléphone pendant la capture, 4 essais chacun en ordre alterné | **Aucune différence établie** (temps médian de l'origine de la mesure au fichier : 15,61 s à deux capteurs, 16,54 s à un seul ; réduction de 5,6 % pour un seuil de 15 %, séries qui se chevauchent). Le second capteur a apporté 0 à 5 symboles exclusifs sur environ 52 000. Les 8 essais comptés ont reconstruit le fichier de 12 Mio sur le téléphone, SHA-256 identique, en 15,4 à 23,0 s (534 à 797 Kio/s, taille du fichier divisée par ce temps) ; l'application signale encore des états perdus sur 6 essais sur 8, compensés par le code fontaine. Avec 4 essais contre 4, seule une réduction de 35 % ou plus avait des chances d'être vue | [H_seance.md](docs/reports/H_seance.md) |
| Séance H, volet B : double distance (1280 × 720 à environ 64 cm), deux nouvelles prises, décodées hors ligne | **Échoue encore avec le décodeur du produit** (2 prises sur 2 non reconstruites) ; le mode de près (640 × 360) est reconstruit sur 2 prises sur 2. DIAGNOSTIC, pas le produit : chacune des deux variantes préenregistrées (recalage local des règles ; seuil de pureté des règles abaissé à 0,70) reconstruit les deux prises, le seuil 0,70 sans aucune charge fausse. Une prise par condition ; l'émission à module 32 et le bloc secondaire ont été omis par les règles de temps écrites | [H_seance.md](docs/reports/H_seance.md) |
| Seuil de pureté des règles 0,70 contre 0,95 dans le décodeur du produit : hors ligne sur 13 prises conservées (séances B, G, H), puis séance I (2026-12-11, préenregistrée, registre figé et publié avant les essais) en temps réel sur le téléphone | Hors ligne : aucune prise ni aucun type où 0,70 décode moins de blocs ; trois prises passent d'incomplet à reconstruit (dont les deux prises à double distance de la séance H) ; 0 CRC faux ; 0 charge fausse sur 115 043 blocs. Temps réel à environ 64 cm en 1280 × 720 : 0,70 a reconstruit le fichier 4 fois sur 4 en 41,3 à 41,5 s, 0,95 l'a reconstruit 4 fois sur 4 en 43,6 à 75,2 s (médiane 65,8 s) ; à environ 32 cm en 1920 × 1080, mêmes temps aux deux seuils (4,6 à 4,8 s). **Le défaut du récepteur FF1 est 0,70 depuis le 2026-12-12** (0,95 reste un réglage ; avec 0,95 donné, les empreintes de référence sont reproduites). Limites : un téléphone, un écran ; trois prises plus anciennes non rejouées ; 14 petites observations `c8:0` d'identité douteuse à 0,70, toutes décodées justes, à examiner | [REC_H_01_reglage_purete.md](docs/reports/REC_H_01_reglage_purete.md), [I_seance.md](docs/reports/I_seance.md) |

### Enquêtes après la séance G : verdict inchangé (étiquette DIAGNOSTIC)

| Quoi | Résultat | Rapport |
|---|---|---|
| Désaccord entre le rejeu « en coset » et le décodeur du produit | Entièrement expliqué par la règle d'égalité du décodeur entier à la dernière itération permise (24 blocs sur trois prises) : une propriété du rejeu, pas du signal capturé | [G_enquete_coset.md](docs/reports/G_enquete_coset.md) |
| Échec à double distance (1280 × 720, environ 64 cm) | Rangées entières effacées par le contrôle de pureté des règles (39,8 % de rangées gardées), pas des cellules mal lues ; avec le seuil abaissé à 0,80, un décodage de diagnostic reconstruit le fichier (0 bloc `c8:0` perdu sur 1 086). Ce n'est pas une réparation de la prise | [G_enquete_double_distance.md](docs/reports/G_enquete_double_distance.md) |
| Seuils de pureté plus bas sur 16 prises | Aucun coût net ni aucun CRC faux, mais des pertes locales de blocs sur deux prises ; décodeur du produit inchangé par cette étude (son défaut a été abaissé à 0,70 plus tard, après les mesures de REC-H-01 et de la séance I) | [G_etude_purete.md](docs/reports/G_etude_purete.md) |
| Instrument de diagnostic par rangée | Ne voit que les décisions dures ; contamination des valeurs souples non mesurée ; cause des pertes locales non établie | [G_rangees.md](docs/reports/G_rangees.md) |
| Recalage de la lecture des règles | Des variantes par image reconstruisent la prise à double distance au seuil du produit mais perdent des blocs sur des prises de près : non retenu comme candidat ; la question reste ouverte | [G_arc.md](docs/reports/G_arc.md) |

### Contrôles logiciels (étiquettes TEST, CALCUL)

| Quoi | Résultat | Rapport |
|---|---|---|
| Budget de calcul du récepteur FF1 sur le téléphone (26 images 4K réelles rejouées, caméra arrêtée : ce n'est pas une réception) | Tient la cadence nominale (4K, 30 images/s, 20 états/s (tenue 6, expérimentale), code 3) avec 4 fils de front sur 4 passes de 60 s ; le téléphone se bride après 2 à 3 minutes ; marge entre ×1,25 et ×1,5 | [FF1_L8_banc_S24.md](docs/reports/FF1_L8_banc_S24.md) |
| Empreintes de référence avant la migration des bibliothèques | Sorties figées et rejeux relevés par empreintes, reproduits deux fois ; chaque étape de migration y est comparée, écarts attendus décrits | [EMPREINTES_reference.md](docs/reports/EMPREINTES_reference.md) |

### Simulations : aucun canal optique (étiquette SIMULATION)

| Quoi | Résultat | Rapport |
|---|---|---|
| Transport logique de 100 Gio avec 10 % de pertes de paquets indépendantes | SHA-256 identique (aucun canal optique) | [T09_logical_100GiB.md](docs/reports/T09_logical_100GiB.md) |
| Session FF1-H à types mêlés : un émetteur, cinq récepteurs synthétiques de la 4K au 640 × 360 | Programme G-C : chacun des cinq récepteurs synthétiques reconstruit le fichier ; aucune mesure physique | [FF1_A5_types_meles.md](docs/reports/FF1_A5_types_meles.md) |

### Non fait (étiquette NOT RUN)

| Quoi | Résultat | Rapport |
|---|---|---|
| Deux récepteurs réels filmant la même émission | Jamais tenté ; protocole écrit à l'avance | [MULTIRECEPTEURS_preuves.md](docs/reports/MULTIRECEPTEURS_preuves.md), [DEUX_RECEPTEURS_protocole.md](docs/reports/DEUX_RECEPTEURS_protocole.md) |
| Comparaison préenregistrée d'une caméra seule contre plusieurs capteurs | Non faite | [MC_premieres_mesures.md](docs/reports/MC_premieres_mesures.md) |

Kio = 1 024 octets. La matrice d'état complète est dans [docs/MATRIX.md](docs/MATRIX.md) ; le
plan de qualification (résultats attendus, non acquis) est dans [BENCHMARK.md](BENCHMARK.md) et
[QUALIFICATION_V3.md](QUALIFICATION_V3.md).

### Ce qui n'existe pas encore

- Une réception en temps réel qualifiée sur des essais répétés, et 1 Mio/s soutenu en temps réel
  (les chiffres de temps réel ci-dessus sont des prises uniques).
- Un transfert simultané vers plusieurs récepteurs physiques.
- Un SDK ou une API de bibliothèque stable.
- Une version publiée des applications (la version 0.3.0 est en préparation), des binaires signés,
  des paquets de magasin d'applications.
- Un récepteur ou un émetteur Web, une application iOS, des applications de bureau pour Linux ou
  macOS.
- Les notices tierces nécessaires à la diffusion de binaires.
- Une traduction anglaise de la documentation détaillée.

## Feuille de route

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/06-roadmap-fr-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/06-roadmap-fr-light.svg">
  <img alt="Sept jalons, de la preuve optique à un standard ouvert" src="assets/diagrams/06-roadmap-fr-light.svg" width="100%">
</picture>

*Jalons par maturité, sans dates de livraison ; ils se chevauchent. État rapproché des rapports le
2026-12-13.*

| Jalon | État | Où en est-on |
|---|---|---|
| 01 Preuve optique | Démontrée, exécutions uniques | Transferts physiques au SHA-256 identique, reprise persistante (P0) ; fichiers FF1 de 24 à 30 Mio décodés hors ligne, 1 303,5 Kio/s utiles au réglage retenu |
| 02 Récepteur optique adaptatif | En développement | Temps réel sur le téléphone : fichier de 12 Mio reconstruit pendant la capture dans 8 essais sur 8 d'une séance préenregistrée, 534 à 797 Kio/s (des états sont encore perdus et compensés par le code fontaine) ; aucune différence établie entre une caméra et deux. Seuil de pureté des règles 0,70, défaut du récepteur depuis le 2026-12-12 (0,95 reste un réglage) : les trois prises à double distance que 0,95 ne reconstruisait pas sont reconstruites hors ligne, et en temps réel à environ 64 cm en 1280 × 720 (séance I préenregistrée, verdict favorable) le fichier est arrivé 4 fois sur 4 en 41,3 à 41,5 s, contre une médiane de 65,8 s à 0,95. Récepteur par webcam sous Windows : le 2026-12-13, un fichier de 1 Mio émis par l'écran du téléphone a été reconstruit en temps réel par la webcam intégrée d'un portable à 36,7 Kio/s utiles (mesure informelle, une webcam, réglages experts) ; les réglages de capture trouvés alors (1920 × 1080, pose courte, gain au maximum) sont désormais les défauts de l'écran Recevoir simple, pas encore essayés sur du matériel en tant que défauts |
| 03 Profil optique universel | Objectif, non atteint | Un téléphone dans six modes successifs, critère de plage large non atteint. Premier pas : le programme émis par défaut par le téléphone donne désormais une part au type `c6:0`, que la webcam d'un portable a lu le 2026-12-13, à côté des types rapides (décision du 2026-12-13, pas encore mesurée sur du matériel). Récepteurs hétérogènes simultanés jamais essayés ; 1 Mio/s soutenu en temps réel non atteint ; confort visuel non qualifié |
| 04 SDK multiplateforme | Migration en cours | Étapes MIG-0 à MIG-9 de la migration faites (il reste une duplication de code) : empreintes de référence ; façades `vorqalux-tx` et `vorqalux-rx`, qui portent les runtimes d'émission et de réception ; crates internes `vq-frame`, `vq-ff1`, `vq-p0`, `vq-sys`, `vq-replay` ; aucun code de réception dans le graphe d'émission ni aucun code d'émission dans le graphe de réception (contrôle bloquant de `tools/ci.sh`) ; source d'émission, stockage du récepteur, horloge et fils rendus facultatifs, codes expérimentaux derrière une feature Cargo ; compilations WebAssembly contrôlées sous Node, jusqu'à un fichier reconstruit en mémoire à partir d'images de synthèse. MIG-10 commencée (couche commune des poignées des liaisons) ; l'interface C, une interface JNI neutre et un SDK Web restent à faire. Noms publics fixés ; une seule version, 0.3.0, pour les crates et les applications du workspace. Pas d'API stable |
| 05 Applications grand public | En développement | Application Windows (`vorqalux.exe`) et application Android (`com.vorqalux.app`), version 0.3.0 : parcours simple Envoyer / Recevoir aux réglages automatiques, partage depuis Android, accord demandé pour chaque fichier, aperçu de la caméra pour viser sous Windows. Employées sur du matériel réel le 2026-12-13, en versions de développement : du PC vers le téléphone dans trois sessions sur trois (jusqu'à 245 Kio/s utiles), du téléphone vers la webcam d'un portable (1 Mio à 36,7 Kio/s, réglages experts). Première version avec binaires en préparation ; rien de publié pour l'instant. Visés, non commencés : installateur Windows et entrée « Envoyer vers » du clic droit, Linux, macOS, iOS, kit Web pour partager depuis un site, Meta Quest 3 |
| 06 Lunettes et optique avancée | Recherche | Aucun appareil portable essayé |
| 07 Standard optique ouvert | Vision long terme | Profils expérimentaux, non normatifs ; ni spécification, ni implémentation indépendante |

Objectifs, pas résultats : **1 Mio/s soutenu en temps réel**, **des récepteurs hétérogènes décodant la
même émission en même temps**, **un confort visuel qualifié**. Aucun n'est atteint.

## Prochaines démonstrations

Des expériences à mener, chacune avec ses critères écrits avant la
mesure. Chacune peut donner un résultat négatif, qui sera publié comme tel.

- **Une caméra contre plusieurs capteurs là où la caméra principale peine** (distance, cadrage
  partiel, basse résolution), et à trois capteurs : la séance H n'a montré aucune différence de près
  en 3840 × 2160 ([H_seance.md](docs/reports/H_seance.md)).
- **Seuil de pureté de 0,70 sur d'autres appareils** : c'est le défaut du récepteur FF1 depuis le
  2026-12-12, mesuré hors ligne sur 13 prises et en temps réel sur un seul téléphone et un seul
  écran ; restent à mesurer d'autres téléphones, d'autres écrans et les trois prises plus anciennes
  non rejouées ([REC_H_01_reglage_purete.md](docs/reports/REC_H_01_reglage_purete.md)).
- **Deux récepteurs physiques différents sur la même émission** : protocole écrit, jamais exécuté
  ([DEUX_RECEPTEURS_protocole.md](docs/reports/DEUX_RECEPTEURS_protocole.md)).
- **Les nouveaux réglages par défaut sur du matériel** : réglages de capture de la webcam de l'écran
  Recevoir sous Windows et part de `c6:0` dans le programme émis par défaut par le téléphone, avec
  un contrôle de non-régression du PC vers le téléphone.
- **Débit soutenu en temps réel sur le téléphone**, sur des essais répétés plutôt que des prises
  uniques.

## Méthode

- Chaque chiffre porte l'étiquette de son rapport (MESURE, TEST, DIAGNOSTIC, SIMULATION, NOT RUN) ;
  décodage hors ligne, rejeu et temps réel ne sont jamais confondus.
- Pour une séance physique, les critères et les prédictions sont gelés dans un registre avant toute
  capture ([G_seance.md](docs/reports/G_seance.md)) ; les analyses ultérieures sont étiquetées
  DIAGNOSTIC et ne changent pas le verdict.
- Les résultats négatifs sont gardés et publiés, y compris les critères non atteints.
- La plupart des rapports sont relus de façon adverse avant d'être versés ; les corrections y sont
  consignées.

## Compiler et tester

Les commandes ci-dessous sont celles consignées dans le dépôt. Le 2026-12-11, un clone neuf de ce
dépôt public a été compilé et testé sous Windows avec un simple `cargo` dans le chemin et sans
`tools/env.sh` : tout le workspace compile, 911 tests passent (857 hors émetteur Windows, 54 pour
lui) et les trois oracles du kit passent. Cela a été fait sur la machine de développement, avec
les paquets tiers de son cache local. Le 2026-12-13, un clone neuf (commit `799d42a`) a été compilé
et testé sur une seconde machine sous Linux, avec rustc 1.93.1 et les paquets tiers téléchargés
depuis crates.io : le workspace hors émetteur Windows compile et 904 tests passent, 0 échoue
(l'émetteur Windows déclare `rust-version = "1.95"` et ce compilateur le refuse). Non contrôlé
là-bas : les étapes WebAssembly, les oracles du kit, macOS ; la construction Android ne faisait
partie d'aucun des deux contrôles. À noter :
sur cette machine, l'heuristique d'un antivirus a mis en quarantaine quelques exécutables de test
tout juste compilés dans des dossiers de compilation neufs (faux positifs sur des binaires non
signés) ; les tests concernés passent quand on les relance, et exclure le dossier de compilation
de l'analyse l'évite. Le 2026-12-13, le contrôle complet de la machine de développement est passé
sur le code de cet instantané (révision privée `76618be`) : 1 065 tests passent, 0 échoue, 21 sont
ignorés ; la mise en forme, les lints, le contrôle des dépendances et les étapes WebAssembly
passent aussi.

- `tools/env.sh` configure la chaîne d'outils **de la machine de développement d'origine**
  (chemins Windows écrits en dur). Il ne fonctionnera pas tel quel ailleurs : installez votre
  propre chaîne Rust (le workspace déclare `rust-version = "1.85"`), un JDK 17, le SDK et le NDK
  Android. Certains scripts, tests et rapports contiennent aussi des chemins absolus de cette
  machine.
- Workspace Rust (racine du dépôt) : `cargo test --locked --workspace --exclude vorqalux-desktop`.
  Le paquet exclu est l'application Windows (`apps/desktop`) ;
  [docs/MATRIX.md](docs/MATRIX.md) consigne la même commande avec l'ancien nom de ce paquet
  (`vorqalux-tx`, désormais le nom de la crate façade d'émission).
- Optical Lab : workspace séparé, voir [lab/README.md](lab/README.md).
- Application Android : voir [apps/android/README.md](apps/android/README.md)
  (`./gradlew assembleDebug`, `./gradlew testDebugUnitTest` ; bibliothèques natives construites
  par `tools/build-android-libs.sh`).
- Oracles du kit (bibliothèque standard Python) : `python reference_vectors.py --check`,
  `python research_vectors.py --check`, `python v3_vectors.py --check`.
- Les scripts shell ont été écrits pour Git Bash sous Windows et exécutés avec lui. Dans cet
  instantané, `gradlew` et les scripts `.sh` qui commencent par `#!` sont marqués exécutables.
  `crates/ffi/tools/arm-measure.sh` a des fins de ligne CRLF et ne s'exécutera pas tel quel sous
  un shell Unix.
- Les fins de ligne sont mêlées (LF et CRLF) et `.gitattributes` interdit toute conversion : ne
  les normalisez pas, certains fichiers sont comparés octet pour octet.

## Organisation du dépôt

| Chemin | Contenu |
|---|---|
| `crates/wire` | CRC32C, Reed-Solomon GF(256), formats de paquets, manifeste |
| `crates/content` | SHA-256 en flux, arbre de Merkle, records, catalogue de recherche |
| `crates/fountain` | adaptateur RaptorQ (crate `raptorq`) |
| `crates/sched` | ordonnancement de l'émission (carrousel P0, états FF1) |
| `crates/phy` | réception P0 : détection, homographie, échantillonnage, démodulation |
| `crates/vq-p0` | format et émission P0/P1 (profil, marqueurs, modulateur), déplacés à l'identique hors de `crates/phy` ; interne |
| `crates/vq-frame` | contrats d'image de caméra, déplacés à l'identique hors de `crates/phy` ; interne |
| `crates/vq-sys` | appels système (épinglage des fils, cœur courant, mesures du processus), déplacés à l'identique hors de `crates/ffi` ; seule crate sous les liaisons autorisée à contenir du code non sûr ; interne |
| `crates/sim` | canal synthétique écran → caméra |
| `crates/rx` | récepteur persistant : assemblage, magasin sur disque, décodage, fichier final, collecteur multi-sources |
| `crates/softfec`, `crates/fast` | blocs LDPC à décision souple ; profil rapide expérimental FF1 / FF1-H (réception) |
| `crates/vq-ff1` | format FF1 et rendu, déplacés à l'identique hors de `crates/fast` ; interne |
| `crates/ffi` | pont JNI du récepteur Android : liaison JNI et table des poignées seulement, au-dessus du runtime de réception de `crates/vorqalux-rx` |
| `crates/ffi-tx` | pont JNI expérimental de l'émission sur Android (bibliothèque native distincte), au-dessus de la seule façade d'émission `crates/vorqalux-tx` : cœur sans JNI, testé sur PC, et liaison JNI mince ; employé par l'écran Envoyer de l'application Android, exécuté pour la première fois sur un appareil le 2026-12-13 |
| `crates/vq-replay` | crate d'outil : lecteur unique des jeux de capture enregistrés, partagé par l'outil en ligne de commande et les bancs de recherche |
| `crates/vorqalux-tx`, `crates/vorqalux-rx` | façades d'émission et de réception : réexports du moteur existant ; `vorqalux-rx` porte aussi le runtime de réception (sessions, fils, consentement, instantanés et traces JSON, magasin persistant), déplacé à l'identique hors de `crates/ffi` ; `vorqalux-tx` porte aussi le runtime d'émission (cadence, producteur d'états FF1, journaux, chemins hors écran), déplacé à l'identique hors de `apps/desktop` ; expérimentales, API 0.x instable, non publiées comme paquets |
| `apps/cli` | outil de recherche en ligne de commande `vorqalux-lab` (`vorqalux-lab.exe` ; inspection, simulation, décodage hors ligne, bancs) ; il emploie directement des crates internes et n'est pas un exemple des SDK |
| `apps/desktop` | application Windows, paquet `vorqalux-desktop`, binaire `vorqalux` (`vorqalux.exe` ; wgpu, egui) : émetteur plein écran et ligne de commande au-dessus du runtime d'émission de `crates/vorqalux-tx` ; accueil expérimental Envoyer / Recevoir / Mode avancé, émission dans une fenêtre redimensionnable (la trame est réajustée à la fenêtre, le même fichier se poursuit) et réception par webcam par la bibliothèque de `apps/webcam-rx`, avec un aperçu de la caméra en miroir gardé en mémoire et une question d'accord pour chaque fichier annoncé ; les deux écrans ont servi sur du matériel réel le 2026-12-13 (voir plus haut) |
| `apps/android` | application Android `com.vorqalux.app` (paquets Kotlin `com.vorqalux.receiver` ; Kotlin, Compose, Camera2) : récepteur, avec un mode multicapteur expérimental de débogage, et premier écran Envoyer expérimental (accueil Envoyer / Recevoir / Mode avancé ; première émission sur un appareil le 2026-12-13) ; accord demandé pour chaque fichier annoncé |
| `apps/webcam-rx` | récepteur expérimental par webcam pour Windows, binaire `vq-webcam-rx` (capture Media Foundation vers la même session native de réception que le téléphone, reprise persistante) ; ne dépend que de la façade de réception ; a reconstruit le fichier de la séance G par le rejeu d'une capture enregistrée ; a reconstruit le 2026-12-13 un fichier de 1 Mio depuis une émission réelle du téléphone (voir [le rapport](docs/reports/SEANCE_webcam_2026-12-13.md)) ; aussi une bibliothèque employée par l'écran Recevoir de l'application Windows |
| `lab/` | Optical Lab : workspace séparé de caractérisation du canal écran → caméra |
| `tools/` | scripts et oracle Python indépendant (`tools/sim`) |
| `docs/` | architecture, décisions (`docs/adr`), rapports et leurs pièces (`docs/reports`), SBOM |
| `assets/` | identité visuelle, version 1 (une proposition) : logos, bannières, schémas, palette ; voir [assets/LISEZMOI.md](assets/LISEZMOI.md) |
| racine | kit de conception d'origine : `DOSSIER.md` (spécification d'origine), `RECHERCHE_V2.md`, `RECHERCHE_V3.md`, `QUALIFICATION_V3.md`, `BENCHMARK.md`, vecteurs de référence (`*_vectors.py`, `fixtures/`), `backlog.csv` (liste de tâches initiale, non tenue à jour) |

Point d'entrée : [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) ; [DOSSIER.md](DOSSIER.md) est la
spécification d'origine à laquelle il renvoie.

## À propos de cet instantané

- Ce dépôt est un instantané sans historique. Les identifiants de commit cités dans les rapports
  renvoient à l'historique de développement privé.
- Certains fichiers de développement ne sont pas publiés (notes de travail internes, binaires,
  quelques images) : les liens qui y mènent dans les rapports sont donc cassés. Les binaires
  pourront être publiés plus tard comme « Releases » GitHub, avec leurs notices.
- Quelques fichiers ont été retouchés pour cet instantané : le numéro de série adb du téléphone
  de test est remplacé par le libellé `S24PLUS-A`, un nom de compte local par `utilisateur`, et une
  phrase de `RECHERCHE_V3.md` a été raccourcie. Les `Cargo.toml` de paquet sont publiés tels quels.
- `SHA256SUMS.txt`, à la racine, liste le kit de conception d'origine. Dans cet instantané, les
  lignes des fichiers non publiés ont été retirées et la ligne de `RECHERCHE_V3.md` (retouché)
  correspond au fichier publié : `sha256sum -c SHA256SUMS.txt` passe ; les rapports qui citent
  « 15/15 » se rapportent à l'arbre privé.
- Les empreintes de sources citées dans les rapports du banc S24 (`docs/reports/FF1_L8_banc_S24.md`
  et ses pièces), dans le registre gelé de la séance G (`docs/reports/data/g_seance/registre_G.json`)
  et dans d'autres rapports ont été calculées sur des révisions privées antérieures : les sources
  ont changé depuis (champ `license` des manifestes de paquet, typographie des commentaires et des
  chaînes affichées) ; ces empreintes ne se retrouvent donc pas à partir de cet instantané.

## Sécurité

Vulnérabilités de sécurité : signalez-les en privé, voir [SECURITY.md](SECURITY.md). Anomalies et
questions : ouvrez une « issue » sur ce dépôt.

## Licence

Licence Apache 2.0 : voir [LICENSE](LICENSE) et [NOTICE](NOTICE). Les composants tiers gardent
leur propre licence (voir [docs/SBOM.md](docs/SBOM.md)). La licence n'accorde aucun droit sur le
nom « VORQALUX ».
