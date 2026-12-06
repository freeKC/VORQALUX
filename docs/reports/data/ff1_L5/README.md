# Pièces du lot L5 (ADR 0012) — émetteur du profil rapide FF1

Rapport : `docs/reports/FF1_L5_emetteur.md`. Toutes les pièces sont des sorties du chemin HORS
ÉCRAN (`vorqalux-tx send --profile fast --offscreen DOSSIER`) : aucune fenêtre, aucun GPU, aucun
écran. Aucune trame FF1 n'a été affichée sur un écran ni filmée par un téléphone. Machine
partagée de 32 fils, chargée par d'autres travaux pendant toute la campagne (charge relevée de
15 à 80 % selon le moment) : toute durée est « machine chargée ».

| Fichier | Contenu | Nature |
|---|---|---|
| `campagne.sh` | premières commandes de la campagne (variables `BIN`, `W`) ; les essais complémentaires (`*_t4`, `*_t8`, `*_t1b`, `verify_t8_*`) ont été lancés à la main avec les mêmes options plus `--render-threads N` (rapport §4) | commandes |
| `synthese.py` | `summary.json` de chaque essai → `essais_hors_ecran.csv` | outil |
| `essais_hors_ecran.csv` | une ligne par essai : réglages, états, prolongations, quantiles de la préparation, vérification | TEST (préparation, vérification) ; SIMULATION d'horloge (présentations) |
| `txlog_extrait_paced_c3_t8.jsonl` | extrait du journal `vorqalux-ff1-txlog-1` de l'essai `paced_c3_t8` : `start`, `first_present`, 5 premières lignes `state`, dernière ligne `state`, `end` | sortie hors écran, horloge cadencée |
| `states_index_extrait.jsonl` | 5 premières lignes de l'index `states.jsonl` de `paced_c3_t8` | sortie hors écran |
| `ff1_bench_render_meme_charge.csv` | `ff1_bench render --states 40` du lot L3 relancé pendant la campagne (même machine, même charge) | TEST, machine chargée |

Entrées : `f30m.bin` = 31 457 280 octets `random.Random(5).randbytes(30 << 20)` ; `f100m.bin` =
104 857 600 octets, 100 blocs `random.Random(7).randbytes(1 << 20)` (Python 3, `-I -X utf8`).

Colonnes de `essais_hors_ecran.csv` :
- `essai` : nom du dossier ; `code`, `fils_rendu` (`--render-threads`), `tenue`, `hz` (simulé,
  120) ; `cadence` : « non cadencé » (horloge simulée, chaque état attendu : aucune prolongation
  possible) ou « temps réel » (`--paced` : chaque présentation attend son instant réel, un état
  non prêt à temps est re-présenté, comme à l'écran) ;
- `fichier_octets`, `chunks`, `fenetres`, `W`, `blocs_par_etat`, `symboles_par_etat` ;
- `fin` : `SinglePassDone` (un tour complet, défaut sans `--loop`) ou `StateLimit` (`--states`) ;
- `etats`, `presentations`, `presentations_faute_etat_pret`, `etats_prolonges`, `part_prolonges` ;
- `prep_*_ms` : préparation d'un état sur le fil de pré-calcul (symboles RaptorQ et charges +
  rendu LDPC/permutation/peinture + copie de l'image), quantiles par rang le plus proche ;
  `symboles_*`, `rendu_*` : les deux parts ;
- `verif_*` (`--verify`) : états recalculés par le rendu de référence direct, octets comparés un
  à un avec `states.raw`, octets d'écart, empreintes SHA-256 différentes, états aussi rendus par
  la fonction unique `vq_fast::ff1::render_state` et leurs écarts ;
- `empreinte_flux` : SHA-256 de la concaténation des empreintes des états (identique pour un
  même fichier, un même code et un même compteur initial, quel que soit le nombre de fils).

Les images brutes (`states.raw`, 640 Mo par essai de vérification) ont été supprimées après
usage ; les dossiers de travail restent hors du dépôt.

## Ajouts de la relecture adverse (2026-12-04)

- `ff1_bench_render_relecture.csv` : banc `ff1_bench render --states 20` du lot L3 rejoué le
  2026-12-04 (binaire `release` de l'arbre courant, code de rendu inchangé depuis le lot L3),
  charge relevée par le banc 13 % avant, 27 % pendant, 22 à 26 % après (TEST, machine chargée) :
  3200 × 2000, M = 20, c = 2, fil unique p50 118,7 ms (code 0) et 122,7 ms (code 1), contre 10,7 et
  12,4 ms au lot L3 (`../ff1_L3/render.csv`) : l'écart ne vient pas de la charge ; cause non
  établie.
- `controle_seanceB_essai1_summary.json`, `controle_seanceB_essai2_summary.json` : bilans du
  contrôle bloquant de la procédure de la séance B (§0 : `send f30m.bin --profile fast --code 3
  --states 400 --offscreen … --paced`, carrousel continu par défaut, 8 fils), lancé deux fois
  pendant que la suite de tests du workspace tournait (machine chargée ; horloge SIMULÉE, pas
  d'écran) : 1 état prolongé sur 400 (premiers états préparés en 520 et 647 ms), p99 41,3 ms ;
  puis 0 sur 400, p99 36,1 ms.
