# Pièces du rapport `docs/reports/LAB_seanceA.md` (séance A du 2026-12-03)

Copies fidèles (octet pour octet, `cp -p` ; voir toutefois la note du 2026-12-07 en fin de fichier) de fichiers produits pendant et après la séance, plus
six fichiers écrits pour le rapport (`tableaux.py`, `tableaux_sortie.txt`, `extrait_echecs.py`,
`echecs_par_etat.csv`, `extrait_tx.py`, `tx_etats.csv`) et les sorties de `net_rates.py`. Aucune
capture brute (`luma.raw`), aucune image. Taille totale ≈ 1,26 Mo (116 fichiers ; somme des tailles,
`du -sb`).

## Provenance

| Dossier ou fichier | Source (hors dépôt, lecture seule) | Contenu |
|---|---|---|
| `etapes/<étape>/check.txt`, `check.json`, `tx_check.json`, `tx_bilan.json`, `displays.json`, `offload_manuel.json` | `D:/dev/VORQALUX/work/lab/seanceA-20261203/<étape>/` | contrôle de l'étape par `lab-run.sh` / `vqlab`, bilan et couverture de l'émetteur `lab-tx`, état HDR des écrans, copie vérifiée (SHA-256) des bruts sur la machine de calcul |
| `etapes/<étape>/stats.json`, `meta.json` | `…/<étape>/capture/<jeu>/` | bilan de l'application de capture du téléphone (images écrites et perdues, écriture, température) |
| `etapes/<étape>/analyse/` | `…/<étape>/analyse/` | sorties de `vqlab analyze` : `summary.txt`, `conditions.csv`, `frames.csv`, `transfer.csv` |
| `etapes/A-r2/codes/`, `etapes/A-r1-main2/codes/` | `…/<étape>/codes/` | sorties de `vqlab codes` restreint : `codes.csv`, `gmi.csv`, `best.csv`, `summary_codes.txt` |
| `etapes/phone_reserve.jsonl` | `…/seanceA-20261203/phone_reserve.jsonl` | occupation du stockage du téléphone avant chaque rafale |
| `rejeu/A-r2/` | `D:/dev/VORQALUX/work/ff1/replay_seanceA_r2/` | rejeu aveugle `ff1-labreplay` de A-r2 (condition 1) : `blocks.csv`, `ff1_blocks.csv`, `states.csv`, `summary.txt`, `timings.csv`, `gmi.csv`, `run.log` |
| `rejeu/A-r1-main2/` | `D:/dev/VORQALUX/work/ff1/replay_seanceA_main2/` | idem pour A-r1-main2 (conditions 1, 2, 3) ; pas de `run.log` dans la source |
| `net_rates.py` | `D:/dev/VORQALUX/work/wf/net_rates.py` | conversion d'un `blocks.csv` en débit NET (métrique de l'ADR 0012) ; copie non modifiée, limites ci-dessous |
| `net_rates_A-r2.txt`, `net_rates_A-r1-main2.txt`, `net_rates_midi_A-d1-r2.txt` | produits ici | sorties de `net_rates.py` (variante gelée par défaut) ; le rejeu de midi est lu dans `../lab_seance1_20261203/midi/A-d1-r2/rejeu_produit/blocks.csv` (identique octet pour octet à `work/ff1/replay_A-d1-r2/blocks.csv`) |
| `extrait_echecs.py`, `echecs_par_etat.csv` | produits ici depuis `block_pattern.csv` des deux rejeux (5,6 et 11,1 Mo, non versionnés) | blocs en échec par état, variante gelée |
| `extrait_tx.py`, `tx_etats.csv` | produits ici depuis `…/A-r2/tx_log.jsonl` et `…/A-r1-main2/tx_log.jsonl` (non versionnés) | durée réelle de chaque état affiché (rafraîchissements estimés, prolongation) : 7 colonnes, aucune autre donnée |
| `tableaux.py`, `tableaux_sortie.txt` | produits ici | réimpression de tous les nombres des tableaux du rapport, à partir des seules pièces |

Étapes : `A-reglage`, `A-r0a`, `A-r0b`, `A-r1`, `A-r2`, `A-r1-main`, `A-r1-main2`. Les dossiers
`A-r1-main` et `A-r1-main2` ont été lancés sous le nom d'étape `A-r1` (en-tête de leur `check.txt`)
puis rangés sous ces noms.

## Fichiers volontairement NON copiés (confidentialité ou taille)

- `run.json`, `finish.json`, `commands.log`, `capture/*/pull.json` : contiennent le numéro de série du
  téléphone ou des chemins de compte. `session.env` de la séance contient aussi le numéro de série :
  ses autres réglages sont repris ici (expurgé) : `EXPOSURE_US=8000`, `DISPLAY_A=1`, `ISO=105`.
- `luma.raw` (0,12 à 7,2 Gio par rafale) : bruts encore locaux dans le dossier de séance pour
  A-reglage (0,12 Gio), A-r0a (0,25), A-r0b (0,37), A-r2 (3,49) et A-r1-main2 (3,48) ; ceux de A-r1
  (7,2 Gio) et A-r1-main ont été supprimés en local ; tous copiés et vérifiés sur la machine de
  calcul (`offload_manuel.json`).
- `analyse/report.json`, `analyse/error_map.csv`, `codes/codes.json`, `codes/codes_states.csv`
  (jusqu'à 0,9 Mo), `block_pattern.csv`, `frames.csv`, `drift.csv`, `port_cells.csv` des rejeux,
  `tx_log.jsonl` (≈ 1,3 Mo par étape ; extrait utile dans `tx_etats.csv`), `tx_cadrage.jsonl` :
  restent dans les dossiers sources.

## Régénération

```bash
cd docs/reports/data/lab_seanceA_20261203
python -X utf8 tableaux.py > tableaux_sortie.txt          # ne lit que les pièces (et ../lab_seance1_20261203)
python -X utf8 net_rates.py rejeu/A-r2/blocks.csv > net_rates_A-r2.txt
python -X utf8 net_rates.py rejeu/A-r1-main2/blocks.csv > net_rates_A-r1-main2.txt
python -X utf8 net_rates.py ../lab_seance1_20261203/midi/A-d1-r2/rejeu_produit/blocks.csv > net_rates_midi_A-d1-r2.txt
# seulement avec les dossiers de rejeu complets (hors dépôt) :
python -X utf8 extrait_echecs.py D:/dev/VORQALUX/work/ff1/replay_seanceA_r2 D:/dev/VORQALUX/work/ff1/replay_seanceA_main2 > echecs_par_etat.csv
python -X utf8 extrait_tx.py D:/dev/VORQALUX/work/lab/seanceA-20261203 > tx_etats.csv
```

Sous Windows, la sortie standard de Python écrit des fins de ligne CRLF ; les fichiers versionnés ont
été passés par `tr -d '\r'` (LF).

Commandes d'origine (d'après `STATUS.md`) : `vqlab analyze` par `lab-run.sh` à chaque étape ; `vqlab
codes <jeu> --campaign … --interleave etat --lengths 16128 --rates 1/3,1/2,4/7,2/3,3/4 --batch 3`
restreint aux conditions rejouées ; `ff1-labreplay run --capture <jeu> --campaign … --lab <étape>
--out … --conds 1` (A-r2) et `--conds 1,2,3` (A-r1-main2).

## Limites connues de `net_rates.py` (relu pour ce rapport, copie non modifiée)

1. États non vus (A-r1-main2) : le débit est calculé avec les états VUS divisés par la durée
   d'affichage de TOUS les états (`duration_tx_s`) ; le taux de pertes `p` et la colonne `valide` ne
   portent que sur les blocs ÉVALUÉS. Les états jamais vus ne sont donc pas comptés comme des
   effacements que ε devrait couvrir : « valide = oui » à ε = 10 % est faux pour un transfert réel
   de cette rafale (`tableaux.py`, T6 b, donne la comptabilité côté émetteur). Sans effet sur A-r2
   (149 états vus sur 149).
2. La borne basse n'est imprimée que pour la métrique du labo et pour `net_max` ; celle du net à ε
   fixé (convention du rapport : net × utile_lo / utile) est calculée par `tableaux.py`.
3. Codes non alignés (k ≠ 96 + 2 048 m) : `m = (k/8 − 12) // 256` garde les 12 octets de la
   structure de bloc du produit (en-tête FF1 de 8 octets et CRC32C de 4 octets, ADR D4 et D5) et
   perd le reste du bloc (LDPC(16128, 10752) : 1 344 − 12 − 5 × 256 = 52 octets). Ces codes ne sont
   pas dans la table FF1 du produit : leurs débits nets sont indicatifs.
4. Un manifeste par état (`symboles = blocs × m − 1`) et le facteur 0,998 reprennent l'ADR 0012
   (D5, « Débits visés ») sans les vérifier.
5. `duration_tx_s` (lu tel quel) applique le rapport moyen de prolongation de la condition entière
   aux états filmés ; la durée état par état est dans `tx_etats.csv` (T4b de `tableaux_sortie.txt`).

## Note du 2026-12-07 : retrait du tiret cadratin

Le 2026-12-07, par délégation du propriétaire, le caractère U+2014 (tiret cadratin) a été remplacé par
un trait d'union dans 30 copies de `etapes/` (`check.txt`, `check.json`, `tx_bilan.json`,
`analyse/summary.txt`, `codes/summary_codes.txt`) ainsi que dans `tableaux.py` et `tableaux_sortie.txt` : tiret entouré d'espaces remplacé par un trait d'union entouré d'espaces, tiret isolé par un trait
d'union, aucun autre changement.
Ces copies ne sont donc plus identiques octet pour octet aux fichiers de la séance : elles n'en
diffèrent que par ce caractère. Dans les `check.json`, les champs qui valaient ce tiret pour « sans
valeur » (`corrige_kio_s`, `utile_final_kio_s`, `brut_recu_correct_kio_s`, `information_kio_s`)
valent désormais « - » ; aucun code du dépôt ne compare ces champs à ce texte. Les fichiers d'origine
restent dans le dossier de séance (hors dépôt) et dans l'historique du dépôt (commit `c694979` et
antérieurs). Les bruts ne sont pas concernés.
