# Pièces du diagnostic référencé FF1 (`ff1-labreplay ff1-run`)

Rapport : `docs/reports/FF1_diagnostic_reference.md`. Tout est SIMULATION (émetteur réel hors
écran, caméra identité ou caméra synthétique `vorqalux fast-synth`) ou TEST ; aucune trame FF1
n'a été filmée par un téléphone. Sorties brutes hors dépôt : `D:/dev/VORQALUX/work/ff1/prepB/diag/`
(jeux filmés supprimés).

| Fichier | Contenu |
|---|---|
| `cas.sh` | une rafale de validation : `vorqalux-tx send --offscreen --store raw` → `fast-synth --emitted` → `fast-decode` (petit format 1280 × 800 / M = 8 / capteur 1408 × 880, ou `MODE=pleine` 3200 × 2000 → 3840 × 2160) |
| `matrice.sh`, `matrice.py`, `matrice_petit_format.csv` | validation (iv) : pertes de chaque code FF1 prédites par le rejeu coset de chaque rafale, contre les pertes mesurées par `fast-decode` sur la rafale émise à ce code, même canal (flou 1,0, 1,15, 1,3 px ; graine 1) |
| `pleine_c3_*` | rafale pleine résolution, code 3, flou 1,0, 60 états : `summary.txt`, `verdict.json`, `blocks.csv`, `ff1_blocks.csv`, `gmi.csv`, `states.csv`, `state_obs.csv`, `zones.csv`, `produit_rejeu.csv` de `ff1-run` ; `net_rates_table.csv` = `net_rates.py table` appliqué tel quel ; `neg_compteur_summary.txt` = même jeu, compteur initial faux |
| `petit_flou1.3_c1_*` | petit format, code 1, flou 1,3 px : pertes au code affiché (29 / 600, dont 1 CRC faux = 1 mot faux du coset), concordance bloc à bloc, `--chain-coset` |
| `petit_neg_*_summary.txt` | contrôles négatifs (petit format, flou 1,0) : compteur initial faux, fichier faux, fichier faux forcé |

Binaires : `ff1-labreplay` construit depuis l'arbre de ce lot ; les pièces `pleine_c3_*` (jeu
supprimé aussitôt après) viennent d'un binaire intermédiaire qui ne différait que par
l'affichage de la plage d'images, les lignes « bits affichés » et « états incohérents » du
résumé et la restriction de l'information mutuelle aux états cohérents (aucun état incohérent
dans la rafale cohérente : chiffres identiques ; pour `neg_compteur`, l'erreur dure par état est
lue dans son `states.csv`, non versé).
