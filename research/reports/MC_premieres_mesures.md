# Récepteur multicapteur : premières mesures sur l'appareil (2026-12-09)

Essais EXPLORATOIRES du 2026-12-09, de 14 h 53 à 15 h 46, NON préenregistrés : premier contact de
l'acquisition multicapteur (Camera2) et du décodage temps réel sur le téléphone d'essai `S24PLUS-A`
(Samsung Galaxy S24+), **tenu à la main**. Une prise par configuration, dans un ordre fixe. Aucun
critère n'avait été écrit avant les essais : ce rapport décrit ce qui a été vu, il ne juge rien.

Étiquettes : **MESURE** (sortie de l'application sur l'appareil, écran réel filmé quand il y a
décodage), **DIAGNOSTIC** (analyse des traces ou des journaux après coup), **HYPOTHÈSE**, **NOT RUN**.
Kio = 1 024 octets, Mio = 1 048 576 octets. Pièces : `research/reports/data/mc_20261209/` (§ 6) ; chaque
nombre se lit dans `essais/`, réimprimé par `tableau.py` (`tableau_sortie.txt`), ou dans `analyse/`.

Capteurs : s0 = ultra grand-angle (2,2 mm), s1 = principal (5,4 mm), s2 = téléobjectif (7,0 mm), flux
YUV par `ImageReader` ; « natif » = un seul flux de la caméra logique. Émission des essais de décodage :
profil FF1-H, programme à quatre types `c2:3x4,c2:2x3,c4:3x4,c8:0x5`, tenue 6 (20 états/s nominaux),
écran du portable 3200 × 2000 à 120 Hz, HDR inactif, binaire émetteur gelé de la séance G
(`emissions.txt`). Réglages : automatiques pour la capture seule, pose 8 ms et ISO 110 pour `trio1080m`
et tous les essais de décodage (`reglages.tsv`).

## 1. Capture seule, sans décodage (MESURE)

| Flux | Essais | Cadence par flux |
|---|---|---|
| 960 × 720, 1, 2 ou 3 capteurs, et natif | 9 | 28,28 à 29,67 i/s (16 flux) |
| 3 × 1920 × 1080, réglages automatiques / pose 8 ms, ISO 110 | 2 | 29,10 / 27,55 i/s |
| 1920 × 1440 + 2 × 960 × 720 | 1 | 28,67 à 28,71 i/s |
| 3 × 2560 × 1440 | 1 | 27,55 à 27,59 i/s |
| natif 3840 × 2160 | 1 | 28,86 i/s |

Ces 14 essais (21 à 62 s chacun) : 0 image abandonnée, 0 tampon perdu, 0 redémarrage de caméra. Le 15e
(`trio-uc`, use cases imposés) est dégradé : téléobjectif muet, 4 redémarrages, 1 repli à deux capteurs.

**Synchronisation (MESURE).** Annoncée `APPROXIMATE`. Horodatages d'images identiques entre capteurs
(0,0 µs : celui de la caméra logique). Horodatages physiques décalés ; en capture seule, s0 − s1 de
−20,5 à −44,3 ms et s2 − s1 de −7,7 à −28,1 ms selon la session, dispersion des moyennes à la seconde
de 0,18 à 3,5 ms (jusqu'à 15,4 ms pendant le décodage). **DIAGNOSTIC** (H5 de la note) : s0 et s2
portent un horodatage faux d'environ une image, sans effet sur la fusion. Non mesuré : l'exposition.

## 2. Incident : redémarrage du téléphone (MESURE, DIAGNOSTIC)

L'essai `mixte` (trois capteurs en 960 × 720, flux PRIVATE, YUV, PRIVATE) a fait redémarrer le
téléphone : la dernière ligne écrite par l'application (2,0 s, 0,2 s après la fin de la configuration)
ne compte aucune image reçue ; `isSessionConfigurationSupported` répondait vrai. Le journal noyau lu au
redémarrage indique `RESET CAUSE - WATCHDOG RESET`, appelant `is_debug_s2d [pablo_libs]`, et une
erreur `NDONE` du capteur principal (`incident_extrait.txt`). HYPOTHÈSE : défaut du pilote caméra du
fabricant sur ce mélange de formats ; cause exacte non établie. Conséquence : flux PRIVATE mêlés au YUV
et use cases imposés sont refusés sans option explicite (`apps/android/README.md`). Le propriétaire a
accepté de poursuivre les essais après l'incident.

## 3. Décodage temps réel sur le téléphone (MESURE)

Première fois que le décodage FF1 tourne sur le téléphone pendant la capture, devant l'écran. « Temps
utile » : horloge capteur, de la première image portant le bandeau du fichier à l'image qui clôt le
dernier état ingéré avant la complétion (définition de `fast-decode`), ouverture de la caméra à part.
« Débit utile de fichier » = taille ÷ temps utile. Reconstruit = SHA-256 relu identique. 1920 × 1080
pour tous les essais sauf `dec-natif4k-12m`.

| Essai (ordre chronologique) | Capteurs ouverts | Fichier | Résultat | Temps utile | Débit utile de fichier |
|---|---|---|---|---|---|
| `dec-s1-a` | principal | 512 Kio | non reconstruit en 60 s (écran non visé, § 4) | | |
| `dec-s1-b` | principal | 512 Kio | reconstruit | 2,77 s | 185,1 Kio/s |
| `dec-trio-a` | s0, s1, s2 | 512 Kio | reconstruit | 3,93 s | 130,2 Kio/s |
| `dec-s2-a` | téléobjectif | 512 Kio | reconstruit | 3,07 s | 167,0 Kio/s |
| `dec-s0-a` | ultra grand-angle | 512 Kio | reconstruit | 21,93 s | 23,3 Kio/s |
| `dec-s1-12m` | principal | 12 Mio | reconstruit | 31,60 s | 388,9 Kio/s |
| `dec-trio-12m` | s0, s1, s2 | 12 Mio | non reconstruit en 75 s, 0 octet prouvé | | |
| `dec-natif4k-12m` | natif 3840 × 2160 | 12 Mio | reconstruit | 20,47 s | 600,4 Kio/s |
| `dec-s0s1-12m` | s0, s1 | 12 Mio | non reconstruit en 75 s, 10,50 Mio prouvés | | |

- `dec-trio-a` est le premier fichier reconstruit à partir de plusieurs capteurs ouverts ensemble,
  émetteur inchangé : deux y ont contribué (s0 : 756 symboles arrivés en premier, s1 : 1 272), le
  téléobjectif n'a vu aucun état. Ce n'est pas un gain : le principal seul, dans une autre prise, a
  reconstruit le même fichier plus vite (2,77 s contre 3,93 s).
- Moyenne native (octets prouvés ÷ temps actif depuis le rattachement du manifeste) : 603,6 Kio/s
  (`dec-natif4k-12m`), 389,1 Kio/s (`dec-s1-12m`).
- Le temps réel n'est tenu dans aucun essai : des états sont perdus (32 sur `dec-natif4k-12m`, dont 4
  abandonnés et 28 jamais vus ; 36 sur `dec-s1-12m`) ; le code fontaine a compensé quand le fichier
  est reconstruit.
- **Aucun avantage multicapteur montré** : les deux essais à plusieurs capteurs sur 12 Mio ne
  reconstruisent pas le fichier en 75 s, le principal seul le reconstruit en 31,60 s dans une autre
  prise ; rien ne montre non plus un désavantage propre au multicapteur (§ 4).

## 4. Ce qui explique les échecs, et ce qui reste ouvert (DIAGNOSTIC, HYPOTHÈSE)

D'après `analyse/NOTE_analyse.md` (traces par seconde, non versées) :

- **Visée (DIAGNOSTIC).** `dec-trio-12m` : aucune image avec bandeau, sur aucun capteur, de 4 à 29 s ;
  `dec-s0s1-12m` : aucun bandeau sur le principal de 2 à 47 s puis de 53 à 56 s. L'activité utile n'a
  duré qu'environ 48 s (trois capteurs) et 17 s (deux) sur 75 s. `dec-s1-a` n'a presque jamais vu
  l'écran (0,6 % des images avec bandeau). Ces essais mesurent surtout la visée à la main.
- **Fenêtres visées seules (MESURE, une prise chacune).** Principal à deux capteurs : 19,1 états/s et
  526 blocs décodés/s, contre 18,2 et 310 seul ; à trois : 14,3 à 15,4 états/s, 99 à 250 blocs/s, 4,0
  à 5,3 états/s jamais vus.
- **Charge (MESURE).** À trois capteurs, 5,0 à 5,6 cœurs occupés (2,4 seul, 4,0 à deux). Les pertes
  comptées par le pipeline (images évincées, états abandonnés) n'expliquent pas l'écart ; un coût non
  chronométré (gels du front de 1 à 4 s) reste possible.
- **Chauffe.** Exclue comme cause principale ici : les meilleurs essais ont tourné en thermique 2.
- **HYPOTHÈSES non départagées** : charge, phase entre caméra et écran, mode du capteur à trois flux,
  cadrage. Une prise par configuration ne permet pas de les séparer.

## 5. Limites et NOT RUN

- Une prise par configuration, téléphone tenu à la main, ordre fixe, aucune répétition, aucune barre
  d'erreur : les débits cités sont ceux d'une prise. Rien n'est préenregistré ni répliqué ; un seul
  téléphone, un seul écran.
- Les essais à plusieurs capteurs sont faussés par des dizaines de secondes sans l'écran dans le champ.
- Les comparaisons croisent résolution et nombre de capteurs (3840 × 2160 pour le natif, 1920 × 1080
  ailleurs) : aucune n'est faite à configuration égale.
- NOT RUN : comparaison préenregistrée monocaméra contre multicapteur (essais alternés, répétés, attente
  thermique) ; rejeu hors ligne des images du principal à trois flux (test qui sépare charge et contenu
  des images) ; téléphone posé ; phase caméra / écran ; endurance ; deux récepteurs physiques.

## 6. Pièces (`research/reports/data/mc_20261209/`)

`essais/` : résumés texte de l'application (24 essais, `<campagne>_<essai>.txt`) ; `analyse/` : note
d'analyse des traces, `resume_analyse.txt` (fins de ligne converties en LF), `resume_essais.csv`,
`fenetres.csv`, `fenetres_choisies.csv` ; `emissions.txt`, `incident_extrait.txt`, `reglages.tsv`
(extraits recopiés, sans chemin de machine ni identifiant d'appareil) ; `tableau.py`
(`python -I -X utf8 tableau.py`) et sa sortie ; `SHA256SUMS.txt`. Non versés : traces JSONL, CSV par
seconde (environ 350 Kio), scripts d'analyse qui les lisent, journal noyau complet, rapports JSON.
