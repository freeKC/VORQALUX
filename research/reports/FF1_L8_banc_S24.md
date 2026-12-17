# Profil rapide FF1 : budget de calcul réel sur le Galaxy S24+ (2026-12-05)

Première exécution du récepteur FF1 sur le téléphone. Répond au point F de la directive du
2026-12-05 (`docs/DIRECTIVE_2026-12-05.md`) : « établis dès maintenant un budget de calcul réel
sur Android ». Mesures faites par l'orchestrateur, téléphone branché par USB.

**Nature des chiffres : TEST sur l'appareil.** Le binaire `vq_fast_bench` (crate
`crates/fast/devbench`, même code de réception que le produit, sources 7bfbb00badd47f74, arbre du
commit `ac188e0`) rejoue en boucle, à cadence fixée, un extrait RÉEL de 26 images 4K de la rafale
F-r3 de la séance B (code 3, rendement 2/3, tenue 6 : 30 images/s, 20 états/s, soit le réglage
mesuré à 1 745 Kio/s utiles). Ce n'est pas une réception : la caméra est arrêtée, l'application
n'intervient pas, le binaire tourne par `adb shell`. Aucun réglage du téléphone n'a été modifié,
rien n'a été installé, tout ce qui a été poussé a été supprimé.

Pièces : `research/reports/data/ff1_L8_banc_S24/` (`run1/` : banc `research/tools/ff1_bench_phone.sh run` ;
`soutenu/`, `soutenu2/` : scripts `soutenu.sh` et `soutenu2.sh`, consoles, rapports JSON par
passe, `releves.txt` ; `tableau.py` régénère `tableau.md`).

## 0. Résumé

- **Le pipeline temps réel FF1 tient la cadence nominale sur le S24+** (30 images/s 4K,
  20 états/s, code 3) : à froid avec 2 fils de front (0 état perdu, 15 340 blocs sur 15 340,
  3 réglages, 15 s chacun) ; **dans la durée avec 4 fils de front** (4 passes de 60 s sur 4,
  0 état perdu, 61 301 blocs sur 61 301 à chaque passe, après 14 minutes de charge).
- **Le téléphone se bride en 2 à 3 minutes** : la fréquence maximale permise de tous les cœurs
  descend de 1 959 / 2 592 / 2 900 / 3 207 MHz (quatre classes) à 1 536 / 1 632 / 1 632 /
  1 632 MHz, puis reste stable ; l'état thermique d'Android passe de 0 à 1 (« léger »), la
  température de surface de 38,2 à 40,7 °C, celle de la batterie de 36,9 à 40,5 °C. **Le coût
  d'une image dans le front double** (p50 32,6 → 67 ms, p95 65 → 125 ms). Le téléphone était en
  charge par USB (64 → 67 %), ce qui chauffe aussi : la part de la charge dans le bridage n'est
  pas séparée (NOT RUN sur batterie seule).
- **Bridé, 2 fils de front ne suffisent plus** à la cadence nominale (1 à 21 états perdus par
  minute sur environ 1 040) ; **3 fils** tiennent 4 passes sur 5 (une passe à 9 états perdus) ;
  **4 fils** tiennent 4 sur 4.
- **Marge du téléphone bridé** (passes de 20 s) : ×1,25 tenu avec 3 et 4 fils de front ; ×1,5
  non tenu (24 et 2 états perdus) ; ×2 non tenu. **La marge est donc entre 1,25 et 1,5**, loin
  de 2.
- **Mémoire** : 315 à 386 Mio de pic pour le processus (11,2 Gio sur l'appareil).
- **Décodage identique au PC** sur les quatre classes de cœurs (mêmes empreintes de décodage ;
  empreintes LDPC identiques sur les 4 codes).
- **Reste à mesurer** : tout avec la caméra 4K en marche et l'application (lot L8 en cours),
  l'énergie (impossible en charge), le téléphone sur batterie, les rafales en tenue 8, les codes
  4 à 6, la durée au-delà de 20 minutes.

## 1. Le processeur vu par le banc

| Classe | Cœurs | Fréquence max nominale | Front par image, suivi des marqueurs (un fil épinglé, à froid) | LDPC par état p50 | Étalonnage p50 |
|---|---|---|---|---|---|
| c0 (petits) | 0 à 3 | 1 959 MHz | 314,0 ms (p95 499) | 81,4 ms | 62,3 ms |
| c1 (moyens) | 4 à 6 | 2 592 MHz | 49,3 ms (p95 76,6) | 25,2 ms | 8,6 ms |
| c2 (moyens) | 7 et 8 | 2 900 MHz | 44,0 ms (p95 68,5) | 22,2 ms | 7,7 ms |
| c3 (grand) | 9 | 3 207 MHz | 29,4 ms (p95 46,6) | 12,7 ms | 5,2 ms |

TEST, `run1/resume.txt` (étape `stages`, réglage `suivi_n2` : suivi des marqueurs et recalage une
image sur 2, celui du temps réel). Les petits cœurs sont 6 à 7 fois plus lents que les moyens
pour le front (11 fois plus que le grand) : ils sont inutilisables pour cet étage. Débit LDPC d'un fil au seuil du code 3 :
2,7 Mbit/s (c0), 8,9 (c1), 9,8 (c2), 17,3 (c3) ; à +1 dB : 9,4 / 23,4 / 34,9 / 43,5 Mbit/s
(`run1/resume.txt`). Ingestion RaptorQ : 46 831 symboles/s sur un petit cœur, 126 586 sur le
grand, pour un besoin de 5 295 à 15 états/s : cet étage n'est pas limitant.

## 2. Temps réel à froid (banc standard, 9 h 45)

| Réglage | Résultat | Front p50 / p95 | Étalonnage p50 | LDPC p50 | État p95 | Fils occupés |
|---|---|---|---|---|---|---|
| 2 fronts, sans épinglage | TENU, 0 état perdu, 15 340 / 15 340 blocs | 32,6 / 64,7 ms | 20,9 ms | 31,3 ms | 108 ms | 2,06 |
| allocation de l'ADR (D6), épinglée | TENU, 0 perdu, 15 340 / 15 340 | 37,7 / 71,5 ms | 19,8 ms | 36,2 ms | 121 ms | 2,32 |
| 3 fronts, sans épinglage | TENU, 0 perdu, 15 340 / 15 340 | 41,9 / 75,5 ms | 20,5 ms | 29,2 ms | 115 ms | 2,17 |

Passes de 15 s (450 images, 260 états). Copie d'une image 4K dans le pipeline : 3,2 ms.
Fréquences maximales permises : nominales avant et après chaque passe. Sans épinglage,
l'ordonnanceur d'Android place de lui-même les fils sur les cœurs rapides (front p50 proche de
celui du grand cœur) ; l'allocation épinglée de D6 n'apporte rien ici.

## 3. Tenue dans la durée (9 h 49 à 10 h 07)

Passes de 60 s à cadence nominale, sans épinglage, enchaînées sans pause (1 800 images et
environ 1 040 états par passe). Tableau complet : `tableau.md`.

| Passe (heure) | Fronts | Résultat | États perdus | Blocs décodés / affichés | Images retirées | Front p50 / p95 | Fils occupés | Fréquence max permise après (MHz) |
|---|---|---|---|---|---|---|---|---|
| 1 (9 h 49) | 2 | TENU | 0 | 61 301 / 61 301 | 1 | 59,8 / 111,7 ms | 2,78 | 1 632 / 1 824 / 1 824 / 1 824 |
| 2 | 2 | non tenu | 1 | 61 242 / 61 242 | 13 | 59,8 / 123,0 ms | 2,94 | 1 536 / 1 632 / 1 632 / 1 632 |
| 3 | 2 | non tenu | 21 | 59 531 / 60 062 | 80 | 66,9 / 125,2 ms | 3,19 | idem |
| 4 | 2 | non tenu | 1 | 61 124 / 61 242 | 23 | 66,5 / 124,7 ms | 3,13 | idem |
| 5 | 2 | non tenu | 6 | 60 888 / 60 947 | 16 | 66,9 / 124,8 ms | 3,16 | idem |
| 6 (9 h 58) | 3 | TENU | 0 | 61 301 / 61 301 | 0 | 65,1 / 124,8 ms | 3,08 | idem |
| 7 | 3 | TENU | 0 | 61 301 / 61 301 | 0 | 67,2 / 125,4 ms | 3,30 | idem |
| 8 | 3 | TENU | 0 | 61 301 / 61 301 | 0 | 67,2 / 125,4 ms | 3,30 | idem |
| 9 | 3 | non tenu | 9 | 60 652 / 60 770 | 9 | 67,4 / 125,7 ms (max 387) | 3,37 | idem |
| 10 | 3 | TENU | 0 | 61 301 / 61 301 | 0 | 67,3 / 125,4 ms | 3,30 | idem |
| 11 (10 h 03) | 4 | TENU | 0 | 61 301 / 61 301 | 0 | 67,3 / 125,7 ms | 3,34 | idem |
| 12 | 4 | TENU | 0 | 61 301 / 61 301 | 0 | 67,3 / 126,0 ms | 3,35 | idem |
| 13 | 4 | TENU | 0 | 61 301 / 61 301 | 0 | 67,4 / 126,1 ms | 3,36 | idem |
| 14 | 4 | TENU | 0 | 61 301 / 61 301 | 0 | 67,2 / 126,3 ms | 3,35 | idem |

Entre les passes 5 et 6 : le balayage du § 4 (3 minutes de charge). Relevés (`releves.txt`,
`dumpsys thermalservice` et `dumpsys battery` en lecture) :

| Heure | État thermique | Surface (SKIN) | Batterie | Processeur (AP) |
|---|---|---|---|---|
| 9 h 48 (avant) | 0 | 38,2 °C | 36,9 °C | 47,3 °C |
| 9 h 50 (2 min) | 0 puis 1 | 40,3 °C | 38,9 °C | 50,9 °C |
| 9 h 54 (5 min) | 1 | 40,2 °C | 39,5 °C | 48,4 °C |
| 9 h 57 (après le balayage) | 1 | 41,4 °C | 40,5 °C | 53,4 °C |
| 10 h 07 (18 min) | 1 | 40,7 °C | 40,5 °C | 49,1 °C |

Lecture :

- Le bridage est installé en moins de 3 minutes et ne s'aggrave plus ensuite sur 18 minutes : les
  températures se stabilisent vers 40,7 °C en surface. C'est donc l'état bridé qui doit servir à
  dimensionner le récepteur, pas les 15 premières secondes.
- Dans l'état bridé tous les cœurs moyens et le grand cœur ont le même plafond (1 632 MHz) : le
  front coûte 67 ms par image quel que soit le cœur, et il faut 30 × 0,067 ≈ 2,0 fils de front
  en moyenne, 3 à 4 pour absorber les ancres (p95 125 ms). CALCUL sur les mesures ci-dessus.
- Une perte d'état n'est pas une perte de fichier : le code fontaine la couvre (ε = 10 % ; pire
  passe : 2,9 % de blocs perdus). Mais « temps réel tenu » au sens strict demande 4 fronts.
- La passe 9 (3 fronts, 9 états perdus) contient une image restée 387 ms dans le front : cause
  non établie (autre activité du téléphone).

## 4. Marge du téléphone bridé (9 h 54 à 9 h 57, passes de 20 s)

| Fronts | ×1,25 | ×1,5 | ×2 |
|---|---|---|---|
| 2 | 64 états perdus sur 374 | 133 sur 414 | 284 sur 473 |
| 3 | **tenu** (0 sur 435) | 24 sur 501 | 225 sur 594 |
| 4 | **tenu** (0 sur 435) | 2 sur 520 | 198 sur 608 |

À ×1,5 avec 4 fronts, les fils occupent 4,9 cœurs équivalents ; à ×2, 6,35, et le front
lui-même ralentit (p50 83,8 ms) : les six cœurs moyens et grand sont saturés. **Conséquence pour
la suite** : sur cet appareil, un profil qui demanderait 30 états/s au lieu de 20, ou un
égaliseur à voisinage en plus, ne tient pas en temps réel sans réduire le coût du front
(échantillonnage et recalage) ou sans passer une partie du calcul sur GPU. C'est une contrainte à
porter dans la comparaison des architectures (point D de la directive : complexité de décodage).

## 5. Limites et NOT RUN

- Caméra arrêtée : le coût de la capture 4K à 30 i/s (pilote, copie des images, chauffe du
  capteur) s'ajoute. NOT RUN ; prévu par le banc embarqué du lot L8 (avec et sans caméra).
- Téléphone en charge par USB pendant toutes les mesures : chauffe supplémentaire, et énergie
  consommée non mesurable. Sur batterie : NOT RUN.
- Un seul extrait (26 images de F-r3, code 3, tenue 6) rejoué en boucle : les jointures de
  boucle créent des états « d'époque » abandonnés (comptés à part, pas comme perdus). Tenue 8,
  codes 0 à 2 et 4 à 6, autres cadrages : NOT RUN.
- Processus lancé par `adb shell`, pas par une application : priorités et groupes de contrôle
  différents de ceux d'une application au premier plan. NOT RUN dans l'application.
- 18 minutes de charge au plus ; écran du téléphone allumé. Au-delà : NOT RUN.
- Usage du GPU : aucun (tout le décodage est sur CPU).
- Défaut des scripts `soutenu.sh` et `soutenu2.sh` tels qu'ils ont tourné : la commande finale
  `pkill -f` tuait son propre shell distant avant la suppression, si bien que le dossier du banc
  (216 Mo) est resté sur le téléphone jusqu'à 10 h 12, où il a été supprimé à la main et la
  suppression vérifiée. Scripts corrigés dans les pièces ; les mesures ne sont pas touchées.
