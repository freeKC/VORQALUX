# Pièces du lot L6 (ADR 0012) — récepteur hors ligne `fast-decode`

Rapport : `docs/reports/FF1_L6_recepteur.md`. **Aucune pièce n'est une mesure physique** : aucune
trame FF1 n'a encore été filmée par un téléphone. Les jeux décodés ici ont été écrits par la caméra
SYNTHÉTIQUE `vorqalux fast-synth` (canal `vq-sim` non calibré sur le matériel) : SIMULATION. Les
durées de calcul sont des durées murales d'un PC partagé de 32 fils (charge relevée de 0 à 70 %
pendant la campagne, `journal_campagne.txt`) : **machine chargée**. Les jeux (3,1 à 3,6 Go
chacun) ont été supprimés aussitôt décodés ; seules les pièces ci-dessous sont gardées.

| Pièce | Contenu | Étiquette |
|---|---|---|
| `campagne.csv` | une ligne par réglage : statut, SHA-256, blocs, débit UTILE de fichier, prévision du transport, écarts, coûts de calcul (32 fils et 2 fils) ; produit par `agrege.py` | SIMULATION, CALCUL |
| `prevision_fast_logical.csv` | `vorqalux fast-logical --receiver vq-rx` sans perte pour les mêmes tailles, codes, ε et W : états jusqu'au fichier complet (prévision) | SIMULATION (transport seul) |
| `S/`, `R/`, `T/`, `R6/`, `Tdrop/` | sorties de `fast-decode` (`summary.txt`, `summary.json`, `codes.csv`, `etats.csv`, `images.csv`, `progression.csv`), bilan et canal de `fast-synth` (`synth.json`), journal des états émis par l'émetteur simulé (`txlog.csv`), et pour S, R, T, R6 le décodage des images 0 à 119 sur 2 fils (`summary_2fils.*`) | SIMULATION ; durées : TEST, machine chargée |
| `reel_soir_A-r1_lecture.txt` | `fast-decode` sur le jeu RÉEL A-r1 du soir (7,2 Go, 932 images, trame lab-frame v2 du labo, pas de FF1) : lecture en flux complète, « rien reçu » attendu, pic de mémoire | REJEU (lecture seule) |
| `campagne.sh`, `campagne2.sh` | commandes exactes de la campagne | — |
| `agrege.py` | agrégation (`PYTHONIOENCODING=utf-8 python -I -X utf8 agrege.py campagne.csv`, chemins de travail hors dépôt) | — |
| `journal_campagne.txt` | horaires, espace libre, charge de la machine | — |

Réglages : écran 3200 × 2000, M = 20, c = 2 px, capteur 3840 × 2160, 1,047 px capteur par px
écran (vue de face), lacet 3°, tangage −2°, roulis 0,4°, PSF σ = 1 px, pose 8 ms, obturateur
déroulant 6,54 ms, 30 i/s, phase 0 (une image sur deux commence sur un changement d'état),
dérive 0,5 px/s, écran 120 Hz. S : code 0, tenue 8, 8 Mio ; R : code 1, tenue 8, 11 Mio ; T :
code 3, tenue 8, 15 Mio ; R6 : code 1, tenue 6, 15 Mio ; Tdrop : comme T avec 10 % d'images
perdues. ε = 10 %, W = 64 (une seule fenêtre pour ces tailles), ρ = 0. T, R6 et Tdrop émettent le
même fichier généré (même étiquette).

Colonnes des CSV de `fast-decode` : en-têtes en clair ; `images.csv` : une ligne par image
(`bandeau_haut` / `bandeau_bas` = compteur lu, ou motif du refus, ou `-`) ; `etats.csv` : une
ligne par état décodé (`images` = observations, `cellules_observees / cellules` = couverture) ;
`progression.csv` : une ligne par image (symboles neufs livrés à la fontaine, chunks vérifiés).
