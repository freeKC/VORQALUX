# docs/reports/data/confort_visuel : pièces de l'étude de confort visuel (ETU-1)

Rapport : `docs/reports/CONFORT_VISUEL_analyse.md` (lignes REC-CONF-01 et REC-CONF-02, arbitrage
du 2026-12-06, § 5). Outil : `tools/confort_visuel/` (version 1.1.0).

## Contenu

| Pièce | Contenu | Étiquette |
|---|---|---|
| `notes/01` à `notes/12` | Une note de lecture par source (adresse, date de lecture 2026-12-06, citations, ce que l'équipe en retient) ; ce qui n'a pas pu être lu est marqué NON VÉRIFIÉ | lecture |
| `essais.txt` | Journal des 28 essais automatiques (unittest, mode verbeux) | TEST |
| `sensibilite.txt` | Journal du contrôle de sensibilité : chaque constante de seuil faussée fait échouer au moins un essai | TEST |
| `sorties/t01` à `sorties/t12` (`.json`, `.txt`) | Outil exécuté sur les séquences d'essai à résultat connu | TEST |
| `sorties/s01` à `sorties/s09` (`.json`, `.txt`) | Outil exécuté sur des séquences binaires denses « représentatives par construction, pas un rendu du profil réel » ; géométries d'écran et distances HYPOTHÉTIQUES | SIMULATION |
| `sorties/commandes.txt` | Commande exacte de chaque cas, forme et SHA-256 de la séquence d'entrée | provenance |
| `sorties/resume.txt` | Tableau des verdicts et grandeurs principales des 21 cas | TEST, SIMULATION |
| `outil_1_0_0/caracteriser_1_0_0.py` | Version 1.0.0 de l'outil, remplacée, gardée pour rejouer ses faux négatifs | archive |
| `outil_1_0_0/faux_negatifs.txt` | Verdicts de la version 1.0.0 sur t09 à t12 et s09 (résultat négatif conservé) | TEST, SIMULATION |

## Commandes (depuis la racine du dépôt)

```
python -E -P -B -X utf8 -m unittest discover -s tools/confort_visuel -p "test_*.py" -v > docs/reports/data/confort_visuel/essais.txt 2>&1
python -E -P -B -X utf8 tools/confort_visuel/controle_sensibilite.py > docs/reports/data/confort_visuel/sensibilite.txt
python -E -P -B -X utf8 tools/confort_visuel/generer_archives.py --sortie docs/reports/data/confort_visuel/sorties
python -E -P -B -X utf8 tools/confort_visuel/rejouer_1_0_0.py > docs/reports/data/confort_visuel/outil_1_0_0/faux_negatifs.txt
```

Le code de sortie est ajouté à la fin de `essais.txt` et de `sensibilite.txt` (`code de sortie : 0`).
Le journal de `essais.txt` contient une durée d'exécution, qui varie d'une exécution à l'autre.

La troisième commande a été exécutée deux fois le 2026-12-06 avec la version 1.1.0, la seconde
fois vers un dossier temporaire : les 44 fichiers sont identiques octet pour octet (`diff -r`
vide ; dans chacun des deux dossiers, `sha256sum * | sha256sum` donne
`f4e61c8867d266375b6206bd00cfd34f31b90f8972ccd552c305c1f6dd5cbba8`). Les séquences d'entrée ne
sont pas archivées (jusqu'à 55 Mo chacune) : `synthese.py` les régénère à l'identique (graines
fixes) et `commandes.txt` donne leur empreinte.

Rien ici ne vient d'un écran physique ni d'un rendu de l'émetteur du dépôt : l'application aux
images réellement émises et la mesure sur écran sont NOT RUN (rapport, § 9).

Note sur l'interpréteur : `-E -P -B` remplacent `-I`, qui masque sur ce poste le dossier des paquets
de l'utilisateur où NumPy et OpenCV sont installés (voir `tools/confort_visuel/README.md`).
